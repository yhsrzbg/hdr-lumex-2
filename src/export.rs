use crate::{create, Report, Sample};
use anyhow::Result;
use font8x8::{UnicodeFonts, BASIC_FONTS};
use std::{
    io::{BufWriter, Write},
    path::Path,
};

fn safe_script(source: &str) -> String {
    let mut out = String::new();
    let mut start = 0;
    for (i, _) in source.match_indices("</") {
        if source.as_bytes()[i + 2..]
            .get(..6)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"script"))
        {
            out.push_str(&source[start..=i]);
            out.push('\\');
            start = i + 1;
        }
    }
    out.push_str(&source[start..]);
    out
}

fn document(report: &Report) -> Result<String> {
    let data = serde_json::to_string(report)?
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    let licenses = safe_script(concat!(
        include_str!("../assets/echarts.NOTICE.txt"),
        "\n",
        include_str!("../assets/echarts.LICENSE.txt")
    ));
    // Substitute user data last so template tokens in a filename stay literal.
    Ok(include_str!("../assets/report-template.html")
        .replacen(
            "</body>",
            &format!(
                "<script type=\"text/plain\" id=\"echarts-license\">{licenses}</script>\n</body>"
            ),
            1,
        )
        .replacen(
            "__ECHARTS__",
            &safe_script(include_str!("../assets/echarts.min.js")),
            1,
        )
        .replacen(
            "__CHART_RENDERER__",
            &safe_script(include_str!("../assets/chart-renderer.js")),
            1,
        )
        .replacen("__ANALYSIS_DATA__", &data, 1))
}

pub fn html(path: &Path, report: &Report) -> Result<()> {
    let contents = document(report)?;
    create(path)?.write_all(contents.as_bytes())?;
    Ok(())
}

type Color = [u8; 3];
const W: usize = 1920;
const H: usize = 1280;
const LEFT: usize = 176;
const SPAN: usize = 1640;
const HEIGHT: usize = 200;
const BG: Color = [13, 18, 27];
const PANEL: Color = [22, 30, 43];
const GRID: Color = [48, 63, 83];
const TEXT: Color = [225, 233, 244];
const MUTED: Color = [159, 178, 201];
const MINT: Color = [88, 229, 197];
const AMBER: Color = [255, 193, 103];
const BLUE: Color = [110, 172, 255];
const LILAC: Color = [201, 153, 255];

struct Canvas(Vec<u8>);

impl Canvas {
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: Color) {
        for row in y..(y + h).min(H) {
            for col in x..(x + w).min(W) {
                let index = (row * W + col) * 3;
                self.0[index..index + 3].copy_from_slice(&color);
            }
        }
    }

    fn label(&mut self, x: usize, y: usize, scale: usize, text: &str, color: Color) {
        for (i, ch) in text.chars().enumerate() {
            let glyph = BASIC_FONTS
                .get(ch)
                .unwrap_or_else(|| BASIC_FONTS.get('?').unwrap());
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..8 {
                    if bits & (1 << col) != 0 {
                        self.rect(
                            x + (i * 8 + col) * scale,
                            y + row * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
        }
    }

    fn axes(&mut self, y: usize, title: &str, max: f64, duration: Option<f64>) {
        self.rect(40, y - 64, 1840, 320, PANEL);
        self.label(70, y - 44, 3, title, TEXT);
        for i in 0..=4 {
            let pos = y + HEIGHT - i * HEIGHT / 4;
            self.rect(LEFT, pos, SPAN + 1, 1, GRID);
            let value = max * i as f64 / 4.;
            let tick = if max < 10. {
                format!("{value:.2}")
            } else {
                format!("{value:.0}")
            };
            self.label(LEFT - 16 - tick.len() * 16, pos - 7, 2, &tick, MUTED);
        }
        for i in 0..=10 {
            let x = LEFT + i * SPAN / 10;
            self.rect(x, y, 1, HEIGHT, GRID);
            let tick = match duration {
                None => format!("{}%", i * 10),
                Some(t) if t < 10. => format!("{:.2}s", t * i as f64 / 10.),
                Some(t) if t < 100. => format!("{:.1}s", t * i as f64 / 10.),
                Some(t) => format!("{:.0}s", t * i as f64 / 10.),
            };
            self.label(x - tick.len() * 8, y + 218, 2, &tick, MUTED);
        }
    }

    fn key(&mut self, x: usize, y: usize, name: &str, color: Color) {
        self.rect(x, y - 38, 26, 6, color);
        self.label(x + 38, y - 43, 2, name, color);
    }

    fn series(
        &mut self,
        y: usize,
        samples: &[Sample],
        duration: f64,
        max: f64,
        value: fn(&Sample) -> f64,
        color: Color,
    ) {
        // Preserve each column's extrema, including subpixel flashes in long videos.
        let mut columns = vec![None::<(usize, usize, usize, usize)>; SPAN + 1];
        for sample in samples {
            let x = ((sample.time / duration).clamp(0., 1.) * SPAN as f64).round() as usize;
            let v =
                y + HEIGHT - ((value(sample) / max).clamp(0., 1.) * HEIGHT as f64).round() as usize;
            let entry = columns[x].get_or_insert((v, v, v, v));
            entry.1 = v;
            entry.2 = entry.2.min(v);
            entry.3 = entry.3.max(v);
        }
        let mut last: Option<(usize, usize)> = None;
        for (i, column) in columns.into_iter().enumerate() {
            let Some((first, end, lo, hi)) = column else {
                continue;
            };
            let x = LEFT + i;
            if let Some((px, py)) = last {
                let count = (x - px).max(first.abs_diff(py));
                for step in 0..count {
                    let pos =
                        |a: usize, b: usize| (a * (count - step) + b * step + count / 2) / count;
                    self.rect(pos(px, x) - 1, pos(py, first) - 1, 3, 3, color);
                }
            }
            self.rect(x - 1, lo - 1, 3, hi - lo + 3, color);
            if samples.len() == 1 {
                self.rect(x - 4, end - 4, 9, 9, color);
            }
            last = Some((x, end));
        }
    }
}

fn render(report: &Report) -> Canvas {
    let mut c = Canvas(BG.repeat(W * H));
    let s = &report.stats;
    let samples = &report.results;
    c.label(48, 36, 4, "HDR Lumex 2", MINT);
    let filename: String = report.filename.chars().take(86).collect();
    c.label(460, 45, 2, &filename, TEXT);
    c.label(
        48,
        90,
        2,
        &format!(
            "{} x {}   /   {} samples   /   PQ   /   BT.2020   /   {:.3} seconds   /   {}",
            report.dimensions[0],
            report.dimensions[1],
            samples.len(),
            report.total_duration,
            report.decoder
        ),
        MUTED,
    );
    for (i, (title, value, unit, color)) in [
        ("MaxCLL", s.max_cll, "nit", AMBER),
        ("MaxFALL", s.max_fall, "nit", MINT),
        ("Mean peak", s.ave_cll, "nit", AMBER),
        ("Mean FALL", s.ave_fall, "nit", MINT),
        ("Mean APL", s.mean_apl, "%", BLUE),
        ("Median APL", s.median_apl, "%", BLUE),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 40 + 308 * i;
        c.rect(x, 134, 300, 90, PANEL);
        c.label(x + 16, 150, 2, title, MUTED);
        c.label(x + 16, 184, 3, &format!("{value:.2} {unit}"), color);
    }
    let duration = report
        .total_duration
        .max(samples.last().map_or(0., |s| s.time))
        .max(0.01);
    let peak = (s.max_cll / 4.).ceil().max(1.) * 4.;
    c.axes(310, "Luminance (nit)", peak, Some(duration));
    c.key(1470, 310, "Peak", AMBER);
    c.key(1640, 310, "Average", MINT);
    c.series(310, samples, duration, peak, |s| s.peak, AMBER);
    c.series(310, samples, duration, peak, |s| s.avg, MINT);
    c.axes(646, "Gamut coverage (%)", 100., Some(duration));
    c.key(1050, 646, "Rec.709", BLUE);
    c.key(1250, 646, "P3 outside 709", LILAC);
    c.key(1560, 646, "2020 outside P3", AMBER);
    c.series(646, samples, duration, 1., |s| s.r709, BLUE);
    c.series(646, samples, duration, 1., |s| s.rp3, LILAC);
    c.series(646, samples, duration, 1., |s| s.r2020, AMBER);
    let count = s
        .histogram
        .iter()
        .copied()
        .max()
        .unwrap_or(0)
        .max(1)
        .div_ceil(4)
        * 4;
    c.axes(982, "APL distribution", count as f64, None);
    c.key(1440, 982, "Samples per 1% bin", BLUE);
    for (i, &bin) in s.histogram.iter().enumerate().take(100) {
        let h = (bin * HEIGHT).div_ceil(count);
        c.rect(
            LEFT + i * SPAN / 100 + 1,
            982 + HEIGHT - h,
            SPAN / 100 - 2,
            h,
            BLUE,
        );
    }
    c.label(
        48,
        1252,
        2,
        "Estimates from sampled pixels and frames. Source metadata may differ.",
        MUTED,
    );
    c
}

fn encode(out: impl Write, report: &Report) -> Result<()> {
    let mut encoder = png::Encoder::new(out, W as u32, H as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.add_itxt_chunk("Title".into(), report.filename.clone())?;
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&render(report).0)?;
    writer.finish()?;
    Ok(())
}

pub fn png(path: &Path, report: &Report) -> Result<()> {
    let mut out = BufWriter::new(create(path)?);
    encode(&mut out, report)?;
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Report {
        let results = vec![Sample {
            time: 0.,
            peak: 800.,
            avg: 40.,
            r709: 0.7,
            rp3: 0.2,
            r2020: 0.1,
        }];
        Report {
            filename: "测试</ScRiPt><script>__ECHARTS__\u{2028}\u{2029}.mkv".into(),
            decoder: "CPU".into(),
            options: crate::Options::default(),
            total_duration: 1.,
            stats: crate::color::summarize(&results),
            results,
            warnings: vec![],
            ffmpeg: "test".into(),
            dimensions: [1920, 1080],
            range: "limited".into(),
        }
    }

    #[test]
    fn offline_report_escapes_script_boundaries_and_preserves_data() {
        assert_eq!(
            safe_script("x</sCrIpT>y</SCRIPT>"),
            r"x<\/sCrIpT>y<\/SCRIPT>"
        );
        let source = fixture();
        let html = document(&source).unwrap();
        assert!(html.contains("echarts-license"));
        assert!(html.contains(include_str!("../assets/echarts.NOTICE.txt")));
        assert!(html.contains("window.createHdrChart"));
        assert!(!html.contains("<script src="));
        let (_, tail) = html.split_once("const analysisData = ").unwrap();
        let (data, _) = tail.split_once(";").unwrap();
        assert!(!data.contains(['<', '\u{2028}', '\u{2029}']));
        let json: serde_json::Value = serde_json::from_str(data).unwrap();
        assert_eq!(json["filename"], source.filename);
        assert_eq!(json["totalDuration"], 1.);
        assert_eq!(json["results"][0]["peak"], 800.);
    }

    #[test]
    fn png_roundtrip_has_all_chart_colors_and_title() {
        let source = fixture();
        let mut bytes = Vec::new();
        encode(&mut bytes, &source).unwrap();
        let mut reader = png::Decoder::new(&bytes[..]).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (W as u32, H as u32));
        assert_eq!(
            reader.info().utf8_text[0].get_text().unwrap(),
            source.filename
        );
        for (y, color) in [(310, AMBER), (310, MINT), (646, LILAC), (982, BLUE)] {
            assert!(pixels[(y * W * 3)..((y + HEIGHT) * W * 3)]
                .as_chunks::<3>()
                .0
                .contains(&color));
        }
    }
}
