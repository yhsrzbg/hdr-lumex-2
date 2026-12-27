//! PQ and gamut analysis. Input is full-range planar GBR after conversion.
use crate::Sample;
use anyhow::{ensure, Result};
use ffmpeg_next::{format::Pixel, frame::Video};
use rayon::prelude::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    OnceLock,
};

const M1: f64 = 2610.0 / 16384.0;
const M2: f64 = 2523.0 / 32.0;
const C1: f64 = 3424.0 / 4096.0;
const C2: f64 = 2413.0 / 128.0;
const C3: f64 = 2392.0 / 128.0;

pub(crate) fn eotf(signal: f64) -> f64 {
    let p = signal.powf(1.0 / M2);
    ((p - C1).max(0.0) / (C2 - C3 * p)).powf(1.0 / M1)
}

fn pq_lut() -> &'static [f64; 1024] {
    static LUT: OnceLock<[f64; 1024]> = OnceLock::new();
    LUT.get_or_init(|| std::array::from_fn(|i| eotf(i as f64 / 1023.0)))
}

pub(crate) fn apl_percent(nits: f64) -> f64 {
    if nits <= 0.0 || !nits.is_finite() {
        return 0.0;
    }
    let v = (nits / 10000.0).min(1.0).powf(M1);
    ((C1 + C2 * v) / (1.0 + C3 * v)).powf(M2) * 100.0
}

type Matrix = [[f64; 3]; 3];
// BT.2020-2, Table 3, normalized to Y(D65) = 1. See docs/color.md.
const BT2020: Matrix = [
    [0.6369580483012913, 0.14461690358620838, 0.16888097516417205],
    [0.26270021201126703, 0.677998071518871, 0.059301716469861945],
    [0.0, 0.028072693049087508, 1.0609850577107909],
];
const LEGACY: Matrix = [
    [0.636958, 0.144617, 0.168881],
    [0.262700, 0.677998, 0.059302],
    [0.049461, 0.028665, 1.092973],
];

type Triangle = [[f64; 2]; 3];
const REC709: Triangle = [[0.64, 0.33], [0.30, 0.60], [0.15, 0.06]];
const P3: Triangle = [[0.68, 0.32], [0.265, 0.69], [0.15, 0.06]];

// Preserve v3.2.0's barycentric test, including points on an edge.
#[inline(always)]
fn inside(x: f64, y: f64, [a, b, c]: Triangle) -> bool {
    let (cx, cy) = (c[0] - a[0], c[1] - a[1]);
    let (bx, by) = (b[0] - a[0], b[1] - a[1]);
    let (dx, dy) = (x - a[0], y - a[1]);
    let cc = cx * cx + cy * cy;
    let cb = cx * bx + cy * by;
    let bb = bx * bx + by * by;
    let dc = dx * cx + dy * cy;
    let db = dx * bx + dy * by;
    let inv = 1.0 / (cc * bb - cb * cb);
    let u = (bb * dc - cb * db) * inv;
    let v = (cc * db - cb * dc) * inv;
    (u >= 0.0) & (v >= 0.0) & (u + v <= 1.0)
}

#[derive(Default, Debug, PartialEq)]
struct Totals {
    peak: f64,
    sum: f64,
    outside_709: usize,
    outside_p3: usize,
}

impl Totals {
    fn add_row(&mut self, row: Self) {
        self.peak = self.peak.max(row.peak);
        self.sum += row.sum;
        self.outside_709 += row.outside_709;
        self.outside_p3 += row.outside_p3;
    }

    // Fixed-size independent lanes allow SIMD without reassociating the sum.
    #[inline(always)]
    fn accumulate<const N: usize>(&mut self, pixels: [[f64; 3]; N], matrix: &Matrix) {
        let values = pixels.map(|[r, g, b]| {
            let [x, y, z] = matrix.map(|[kr, kg, kb]| kr * r + kg * g + kb * b);
            let nits = y * 10000.0;
            let sum = x + y + z;
            // All-zero pixels are dark and cannot be outside Rec.709.
            let norm = if sum > 0.0 { sum } else { 1.0 };
            let (cx, cy) = (x / norm, y / norm);
            let wide = (nits >= 1.0) & !inside(cx, cy, REC709);
            (nits, wide, wide & !inside(cx, cy, P3))
        });
        for (nits, wide, extended) in values {
            self.peak = self.peak.max(nits);
            self.sum += nits;
            self.outside_709 += usize::from(wide);
            self.outside_p3 += usize::from(extended);
        }
    }
}

fn row_totals(
    planes: [&[u8]; 3],
    step: usize,
    matrix: &Matrix,
    lut: &[f64; 1024],
) -> Result<Totals> {
    let mut total = Totals::default();
    let mut block = [[0.0; 3]; 4];
    let mut used = 0;
    for i in (0..planes[0].len()).step_by(step * 2) {
        let [g, b, r] = planes.map(|p| u16::from_le_bytes([p[i], p[i + 1]]) as usize);
        ensure!((r | g | b) < 1024, "invalid GBRP10LE code value");
        block[used] = [lut[r], lut[g], lut[b]];
        used += 1;
        if used == block.len() {
            total.accumulate(block, matrix);
            used = 0;
        }
    }
    for &pixel in &block[..used] {
        total.accumulate([pixel], matrix);
    }
    Ok(total)
}

pub fn measure(
    frame: &Video,
    time: f64,
    subsample: bool,
    legacy: bool,
    cancel: &AtomicBool,
) -> Result<Sample> {
    ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
    ensure!(
        frame.format() == Pixel::GBRP10LE && frame.planes() >= 3,
        "expected planar GBRP10LE"
    );
    let (w, h) = (frame.width() as usize, frame.height() as usize);
    ensure!(w > 0 && h > 0, "empty frame");
    let step = if subsample { 2 } else { 1 };
    let (matrix, width, height) = if legacy {
        ensure!(w <= 3840 && h <= 2160, "legacy canvas limited to 3840x2160");
        (&LEGACY, 3840, 2160)
    } else {
        (&BT2020, w, h)
    };
    // For 4:2:0, pad rounds left/top down to even. Thus either sampling
    // grid starts at local (0,0). Only the denominator needs virtual black.
    let count = width.div_ceil(step) * height.div_ceil(step);
    let strides = [0, 1, 2].map(|i| frame.stride(i));
    // ffmpeg-next casts signed linesizes to usize in stride(). Check them
    // before requesting any slice, and never include padding bytes in a row.
    ensure!(
        strides
            .iter()
            .all(|&s| s >= w * 2 && s <= i32::MAX as usize),
        "invalid GBRP10LE stride"
    );
    let data = [0, 1, 2].map(|i| frame.data(i));
    let lut = pq_lut();
    let rows: Vec<_> = (0..h.div_ceil(step))
        .into_par_iter()
        .map(|sy| {
            ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
            let planes = [0, 1, 2].map(|i| {
                let start = sy * step * strides[i];
                &data[i][start..start + w * 2]
            });
            row_totals(planes, step, matrix, lut)
        })
        .collect();
    // Indexed collect preserves row order across different Rayon pool sizes.
    let mut total = Totals::default();
    for row in rows {
        total.add_row(row?);
    }
    ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
    let n = count as f64;
    Ok(Sample {
        time,
        peak: total.peak,
        avg: total.sum / n,
        r709: (count - total.outside_709) as f64 / n,
        rp3: (total.outside_709 - total.outside_p3) as f64 / n,
        r2020: total.outside_p3 as f64 / n,
    })
}

#[derive(serde::Serialize, Debug, Clone, Default)]
pub struct Stats {
    pub max_cll: f64,
    pub ave_cll: f64,
    pub max_fall: f64,
    pub ave_fall: f64,
    pub mean_apl: f64,
    pub median_apl: f64,
    pub histogram: Vec<usize>,
}

pub fn summarize(samples: &[Sample]) -> Stats {
    let mut stats = Stats {
        histogram: vec![0; 100],
        ..Stats::default()
    };
    if samples.is_empty() {
        return stats;
    }
    let mut apl = Vec::with_capacity(samples.len());
    for s in samples {
        stats.max_cll = stats.max_cll.max(s.peak);
        stats.ave_cll += s.peak;
        stats.max_fall = stats.max_fall.max(s.avg);
        stats.ave_fall += s.avg;
        let percent = apl_percent(s.avg);
        stats.histogram[(percent as usize).min(99)] += 1;
        apl.push(percent);
    }
    let n = samples.len() as f64;
    stats.ave_cll /= n;
    stats.ave_fall /= n;
    apl.sort_unstable_by(f64::total_cmp);
    stats.mean_apl = apl.iter().sum::<f64>() / n;
    stats.median_apl = (apl[(apl.len() - 1) / 2] + apl[apl.len() / 2]) / 2.0;
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
    }

    fn rgb_frame(width: u32, pixels: &[[u16; 3]]) -> Video {
        let height = pixels.len() as u32 / width;
        let mut frame = Video::new(Pixel::GBRP10LE, width, height);
        for (i, channel) in [1, 2, 0].into_iter().enumerate() {
            let stride = frame.stride(i);
            let data = frame.data_mut(i);
            data.fill(0xff); // Poison stride padding, which must never be read.
            for (j, rgb) in pixels.iter().enumerate() {
                let pos = (j / width as usize) * stride + (j % width as usize) * 2;
                data[pos..pos + 2].copy_from_slice(&rgb[channel].to_le_bytes());
            }
        }
        frame
    }

    #[test]
    fn all_pq_codes_and_inverse() {
        for (i, &light) in pq_lut().iter().enumerate() {
            let signal = i as f64 / 1023.0;
            assert_eq!(light, eotf(signal));
            near(apl_percent(light * 10000.0), signal * 100.0);
        }
        near(eotf(0.5) * 10000.0, 92.24570899406527);
        near(apl_percent(100.0), 50.8078421517399);
    }

    #[test]
    fn primaries_and_d65() {
        for (rgb, expected) in [
            ([1., 0., 0.], [0.708, 0.292]),
            ([0., 1., 0.], [0.170, 0.797]),
            ([0., 0., 1.], [0.131, 0.046]),
            ([1., 1., 1.], [0.3127, 0.3290]),
        ] {
            let [x, y, z] = BT2020.map(|[a, b, c]| a * rgb[0] + b * rgb[1] + c * rgb[2]);
            near(x / (x + y + z), expected[0]);
            near(y / (x + y + z), expected[1]);
        }
    }

    #[test]
    fn blocks_and_tail_match_direct_scalar_pq() {
        let mut seed = 42_u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 54) as u16
        };
        let pixels: Vec<_> = (0..4099).map(|_| [next(), next(), next()]).collect();
        let frame = rgb_frame(pixels.len() as u32, &pixels);
        let planes = [0, 1, 2].map(|i| &frame.data(i)[..pixels.len() * 2]);
        for matrix in [&BT2020, &LEGACY] {
            for step in [1, 2] {
                let mut scalar = Totals::default();
                for pixel in pixels.iter().step_by(step) {
                    let linear = pixel.map(|c| eotf(c as f64 / 1023.0));
                    scalar.accumulate([linear], matrix);
                }
                assert_eq!(row_totals(planes, step, matrix, pq_lut()).unwrap(), scalar);
            }
        }
    }

    #[test]
    fn v320_golden_and_virtual_padding() {
        // src/color-science.js processFrame(raw, 8, 1, false), then pad with black.
        let frame = rgb_frame(
            8,
            &[
                [0; 3],
                [1023; 3],
                [1023, 0, 0],
                [0, 1023, 0],
                [0, 0, 1023],
                [300, 150, 100],
                [740, 560, 500],
                [710, 515, 400],
            ],
        );
        let s = measure(&frame, 2.5, false, true, &AtomicBool::new(false)).unwrap();
        let n = 3840.0 * 2160.0;
        near(s.time, 2.5);
        near(s.peak, 10000.0);
        near(s.avg * n / 8.0, 2566.3630457419645);
        near(s.r709, (n - 4.0) / n);
        near(s.rp3 * n, 1.0);
        near(s.r2020 * n, 3.0);
    }

    #[test]
    fn odd_dimensions_stride_black_and_subsample() {
        let mut pixels = [[0; 3]; 9];
        pixels[4] = [1023; 3];
        pixels[8] = [1023, 0, 0];
        pixels[0] = [5, 0, 0]; // Saturated, but below 1 nit.
        let frame = rgb_frame(3, &pixels);
        let flag = AtomicBool::new(false);
        let s = measure(&frame, 0., true, false, &flag).unwrap();
        near(s.peak, 2_627.002_120_112_67);
        near(s.avg, s.peak * (1.0 + pq_lut()[5]) / 4.0);
        near(s.r709, 0.75);
        near(s.r2020, 0.25);
        let full = measure(&frame, 0., false, false, &flag).unwrap();
        near(full.peak, 10000.0);
        near(full.avg, (s.avg * 4.0 + 10000.0) / 9.0);
        let old = measure(&frame, 0., true, true, &flag).unwrap();
        near(old.r2020, 1.0 / (1920.0 * 1080.0));
        flag.store(true, Ordering::Relaxed);
        assert!(measure(&frame, 0., false, false, &flag).is_err());
    }

    #[test]
    fn reproducible_across_worker_counts() {
        let pixels: Vec<_> = (0..31 * 37)
            .map(|n| [n % 1024, (n * 17) % 1024, (n * 31) % 1024])
            .collect();
        let frame = rgb_frame(31, &pixels);
        let analyze = |workers| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(workers)
                .build()
                .unwrap()
                .install(|| measure(&frame, 0., false, false, &AtomicBool::new(false)).unwrap())
        };
        let a = analyze(1);
        let b = analyze(3);
        assert_eq!(
            (a.peak, a.avg, a.r709, a.rp3, a.r2020),
            (b.peak, b.avg, b.r709, b.rp3, b.r2020)
        );
    }

    #[test]
    fn invalid_input_fails() {
        let flag = AtomicBool::new(false);
        for frame in [Video::empty(), rgb_frame(1, &[[1024, 0, 0]])] {
            assert!(measure(&frame, 0., false, false, &flag).is_err());
        }
        let large = rgb_frame(3841, &[[0; 3]; 3841]);
        assert!(measure(&large, 0., false, true, &flag).is_err());
    }

    #[test]
    fn stats_and_histogram_edges() {
        let samples = [0., 100., 10000.].map(|avg| Sample {
            avg,
            peak: (avg * 2.0_f64).min(10000.0),
            time: 0.,
            r709: 1.,
            rp3: 0.,
            r2020: 0.,
        });
        let stats = summarize(&samples);
        near(stats.max_cll, 10000.);
        near(stats.ave_cll, 3400.);
        near(stats.max_fall, 10000.);
        near(stats.ave_fall, 10100. / 3.);
        near(stats.mean_apl, (100. + 50.8078421517399) / 3.);
        near(stats.median_apl, 50.8078421517399);
        assert_eq!(stats.histogram.iter().sum::<usize>(), 3);
        for i in [0, 50, 99] {
            assert_eq!(stats.histogram[i], 1);
        }
        near(summarize(&samples[..2]).median_apl, 50.8078421517399 / 2.);
        let empty = summarize(&[]);
        assert_eq!(empty.histogram, vec![0; 100]);
        near(empty.mean_apl, 0.);
    }
}
