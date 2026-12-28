//! The plots share one time transform. Geometry is reduced only for painting.
//! Cursor values and statistics always come from the original report.
use super::{egui, extrema, nearest, Report};
use crate::{color, Sample};
use egui::{pos2, vec2, Align2, Color32, FontId, Mesh, Painter, Rect, Sense, Stroke, Ui};

pub(super) const BACKGROUND: Color32 = Color32::from_rgb(27, 44, 66);
pub(super) const TEXT: Color32 = Color32::from_rgb(230, 241, 255);
pub(super) const MUTED: Color32 = Color32::from_rgb(176, 198, 226);
pub(super) const GRID: Color32 = Color32::from_rgb(53, 78, 108);
const PEAK: Color32 = Color32::from_rgb(245, 171, 96);
const AVG: Color32 = Color32::from_rgb(106, 197, 255);
const GAMUT: [Color32; 3] = [
    Color32::from_rgb(116, 138, 165),
    Color32::from_rgb(217, 191, 104),
    Color32::from_rgb(219, 119, 110),
];

#[derive(Clone, Copy)]
struct View {
    left: f64,
    span: f64,
}

impl View {
    fn x(self, r: Rect, t: f64) -> f32 {
        r.left() + r.width() * ((t - self.left) / self.span) as f32
    }

    fn transform(&mut self, end: f64, anchor: f64, zoom: f64, pan: f64) {
        let time = self.left + anchor * self.span;
        self.span = (self.span / zoom).clamp(0.01, end);
        self.left = (time - (anchor + pan) * self.span).clamp(0., end - self.span);
    }
}

fn clock(seconds: f64, precise: bool) -> String {
    let ms = (seconds * 1000.).round() as u64;
    let t = ms / 1000;
    let mut label = if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{:02}:{:02}", t / 60, t % 60)
    };
    if precise {
        label.push_str(&format!(".{:03}", ms % 1000));
    }
    label
}

fn ticks(view: View, width: f32) -> (f64, Vec<f64>) {
    let gap = view.span / (width / 93.).floor().max(2.) as f64;
    let step = [
        0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1., 2., 5., 10., 15., 30., 60., 120.,
        300., 600., 900., 1800., 3600., 7200., 14400.,
    ]
    .into_iter()
    .find(|s| *s >= gap)
    .unwrap_or_else(|| (gap / 3600.).ceil() * 3600.);
    let start = (view.left / step).ceil();
    let marks = (0..)
        .map(|i| (start + i as f64) * step)
        .take_while(|t| *t <= view.left + view.span + 1e-8)
        .collect();
    (step, marks)
}

fn label(p: &Painter, x: f32, y: f32, anchor: Align2, value: &str, size: f32, color: Color32) {
    p.text(pos2(x, y), anchor, value, FontId::proportional(size), color);
}

fn header(p: &Painter, r: Rect, gamut: bool, compact: bool, report: &Report) {
    let title = if gamut {
        "Color gamut over time"
    } else if r.width() < 760. {
        "Brightness over time  ·  PQ (nit)"
    } else {
        "Brightness over time"
    };
    let x = r.left() + 17.;
    let y = r.top() + 21.;
    label(p, x, y, Align2::LEFT_CENTER, title, 17., TEXT);
    let series: &[(&str, Color32)] = if gamut {
        &[
            ("Rec.709", GAMUT[0]),
            ("P3 outside 709", GAMUT[1]),
            ("Rec.2020 outside P3", GAMUT[2]),
        ]
    } else {
        &[("Peak", PEAK), ("Average", AVG)]
    };
    let mut right = r.right() - 18.;
    let ly = if compact && gamut { y + 25. } else { y };
    for &(name, color) in series.iter().rev() {
        let text = p.text(
            pos2(right, ly),
            Align2::RIGHT_CENTER,
            name,
            FontId::proportional(13.),
            TEXT,
        );
        right = text.left() - 11.;
        if !gamut {
            p.line_segment(
                [pos2(right - 8., ly), pos2(right + 8., ly)],
                Stroke::new(1.7_f32, color),
            );
        }
        p.circle_filled(pos2(right, ly), 4.5, color);
        right -= 24.;
    }
    if !gamut {
        let s = &report.stats;
        let cell = ((r.width() - 34.) / 4.).min(149.);
        let left = r.right() - 17. - 4. * cell;
        for (i, (key, nits)) in [
            ("MaxCLL", s.max_cll),
            ("AveCLL", s.ave_cll),
            ("MaxFALL", s.max_fall),
            ("AveFALL", s.ave_fall),
        ]
        .iter()
        .enumerate()
        {
            let x = left + cell * i as f32;
            p.rect_filled(
                Rect::from_min_size(pos2(x, y + 16.), vec2(cell - 4., 42.)),
                5,
                Color32::from_rgb(40, 63, 92),
            );
            label(p, x + 9., y + 27., Align2::LEFT_CENTER, key, 11.5, MUTED);
            label(
                p,
                x + 9.,
                y + 45.,
                Align2::LEFT_CENTER,
                &format!("{nits:.2} nit"),
                13.,
                TEXT,
            );
        }
        if r.width() >= 760. {
            label(
                p,
                x,
                y + 37.,
                Align2::LEFT_CENTER,
                "Nits · PQ scale",
                13.,
                MUTED,
            );
        }
    }
}

fn y_at(r: Rect, fraction: f64) -> f32 {
    r.bottom() - r.height() * fraction.clamp(0., 1.) as f32
}

fn axes(p: &Painter, r: Rect, view: View, gamut: bool) {
    let grid = Stroke::new(
        1_f32,
        if gamut {
            Color32::from_white_alpha(41)
        } else {
            GRID
        },
    );
    for n in 0..=5 {
        let value = n as f64 / 5.;
        let y = y_at(r, value);
        let nit = color::eotf(value) * 10000.;
        let tag = if gamut {
            format!("{}%", n * 20)
        } else if n == 0 {
            "0.00".into()
        } else if n == 1 {
            format!("{nit:.1}")
        } else {
            format!("{nit:.0}")
        };
        label(p, r.left() - 10., y, Align2::RIGHT_CENTER, &tag, 12., MUTED);
        p.hline(r.x_range(), y, grid);
    }
    let (step, marks) = ticks(view, r.width());
    for t in marks {
        let x = view.x(r, t);
        p.vline(x, r.y_range(), grid);
        label(
            p,
            x,
            r.bottom() + 16.,
            Align2::CENTER_CENTER,
            &clock(t, step < 1.),
            12.,
            MUTED,
        );
    }
    p.rect_stroke(r, 0, Stroke::new(1_f32, GRID), egui::StrokeKind::Outside);
}

// Keep both sides of every band on the same timestamps. Independent reduction
// of stacked lines can invert boundaries and misrepresent thin color bands.
fn gamut_indices(samples: &[Sample], columns: usize) -> Vec<usize> {
    let chunk_size = samples.len().div_ceil(columns.max(1)).max(1);
    if chunk_size <= 8 {
        return (0..samples.len()).collect();
    }
    let mut indices = Vec::new();
    for (i, chunk) in samples.chunks(chunk_size).enumerate() {
        let mut keep = [0; 8];
        keep[1] = chunk.len() - 1;
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for (j, s) in chunk.iter().enumerate() {
            for (k, ratio) in [s.r709, s.rp3, s.r2020].into_iter().enumerate() {
                if ratio < min[k] {
                    min[k] = ratio;
                    keep[2 + 2 * k] = j;
                }
                if ratio > max[k] {
                    max[k] = ratio;
                    keep[3 + 2 * k] = j;
                }
            }
        }
        keep.sort_unstable();
        indices.extend(keep.into_iter().map(|j| i * chunk_size + j));
    }
    indices.dedup();
    indices
}

fn bands(s: &Sample) -> [f64; 4] {
    [0., s.r709, s.r709 + s.rp3, s.r709 + s.rp3 + s.r2020]
}

fn draw_gamut(p: &Painter, r: Rect, view: View, samples: &[Sample], columns: usize) {
    let Some(last) = samples.last() else { return };
    let mut mesh = Mesh::default();
    let mut add = |x: f32, s: &Sample| {
        let ys = bands(s).map(|v| y_at(r, v));
        let index = mesh.vertices.len() as u32;
        for (k, color) in GAMUT.into_iter().enumerate() {
            let v = index + 2 * k as u32;
            mesh.colored_vertex(pos2(x, ys[k]), color);
            mesh.colored_vertex(pos2(x, ys[k + 1]), color);
            if index > 0 {
                mesh.add_triangle(v - 6, v - 5, v);
                mesh.add_triangle(v - 5, v + 1, v);
            }
        }
    };
    for i in gamut_indices(samples, columns) {
        add(view.x(r, samples[i].time), &samples[i]);
    }
    // Hold the last sample through its final sampling interval.
    if last.time < view.left + view.span {
        add(r.right(), last);
    }
    p.add(mesh);
}

pub(super) fn show(ui: &mut Ui, report: &Report, height: f32, reset: bool) {
    let samples = &report.results;
    let end = report
        .total_duration
        .max(samples.last().map_or(0., |s| s.time))
        .max(0.1);
    let width = ui.available_width().max(160.);
    let compact = width < 680.;
    let id = ui.make_persistent_id("hdr-timelines");
    let full = View {
        left: 0.,
        span: end,
    };
    let mut view = ui.data_mut(|d| d.get_temp::<View>(id)).unwrap_or(full);
    if reset {
        view = full;
    }
    let mut panels = Vec::new();
    let mut cursor = None;
    for gamut in [false, true] {
        let top = if gamut {
            if compact {
                72.
            } else {
                51.
            }
        } else {
            96.
        };
        let h = if gamut { height * 0.86 } else { height };
        let (outer, _) = ui.allocate_exact_size(vec2(width, top + h + 34.), Sense::hover());
        let plot = Rect::from_min_max(outer.min + vec2(63., top), outer.max - vec2(39., 34.));
        let response = ui.interact(plot, id.with(gamut), Sense::click_and_drag());
        if response.double_clicked() {
            view = full;
        }
        if response.hovered() || response.dragged() {
            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                let anchor = ((pos.x - plot.left()) / plot.width()).clamp(0., 1.) as f64;
                view.transform(
                    end,
                    anchor,
                    ui.input(|i| i.zoom_delta()) as f64,
                    (response.drag_delta().x / plot.width()) as f64,
                );
                cursor = nearest(samples, view.left + anchor * view.span);
            }
        }
        panels.push((gamut, outer, plot, response));
        if !gamut {
            ui.add_space(7.);
        }
    }
    ui.data_mut(|d| d.insert_temp(id, view));
    let first = samples
        .partition_point(|s| s.time < view.left)
        .saturating_sub(1);
    let last =
        (samples.partition_point(|s| s.time <= view.left + view.span) + 1).min(samples.len());
    let visible = &samples[first..last];
    for (gamut, outer, plot, response) in panels {
        let p = ui.painter();
        p.rect_filled(outer, 10, BACKGROUND);
        header(p, outer, gamut, compact, report);
        let inner = p.with_clip_rect(plot.expand(1.));
        let columns = (plot.width() * ui.ctx().pixels_per_point()).max(1.) as usize;
        if gamut {
            draw_gamut(&inner, plot, view, visible, columns);
        }
        axes(p, plot, view, gamut);
        if !gamut {
            for (peak, col) in [(true, PEAK), (false, AVG)] {
                let points: Vec<_> = extrema(visible, columns, |s| {
                    [s.time, if peak { s.peak } else { s.avg }]
                })
                .into_iter()
                .map(|[t, n]| pos2(view.x(plot, t), y_at(plot, color::apl_percent(n) / 100.)))
                .collect();
                if points.len() == 1 {
                    inner.circle_filled(points[0], 3., col);
                } else {
                    inner.add(egui::Shape::line(points, Stroke::new(1.8_f32, col)));
                }
            }
        }
        if let Some(s) = cursor {
            let x = view.x(plot, s.time).clamp(plot.left(), plot.right());
            inner.vline(x, plot.y_range(), Stroke::new(1.2_f32, TEXT));
            if !gamut {
                for (value, col) in [(s.peak, PEAK), (s.avg, AVG)] {
                    inner.circle(
                        pos2(x, y_at(plot, color::apl_percent(value) / 100.)),
                        4.,
                        col,
                        Stroke::new(1.5_f32, Color32::WHITE),
                    );
                }
            }
            response.on_hover_ui_at_pointer(|ui| {
                ui.strong(clock(s.time, true));
                egui::Grid::new("sample-values")
                    .spacing(vec2(12., 4.))
                    .show(ui, |ui| {
                        for (name, value, color) in [
                            ("Peak", format!("{:.2} nit", s.peak), PEAK),
                            ("Average", format!("{:.2} nit", s.avg), AVG),
                            ("Rec.709", format!("{:.2}%", s.r709 * 100.), GAMUT[0]),
                            ("P3 outside 709", format!("{:.2}%", s.rp3 * 100.), GAMUT[1]),
                            (
                                "Rec.2020 outside P3",
                                format!("{:.2}%", s.r2020 * 100.),
                                GAMUT[2],
                            ),
                        ] {
                            ui.horizontal(|ui| {
                                let (dot, _) = ui.allocate_exact_size(vec2(8., 8.), Sense::hover());
                                ui.painter().circle_filled(dot.center(), 4., color);
                                ui.colored_label(TEXT, name);
                            });
                            ui.label(egui::RichText::new(value).color(Color32::WHITE).monospace());
                            ui.end_row();
                        }
                    });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pq_ticks_and_clock_match_the_report_units() {
        for (i, nit) in [0., 2.43, 32.45, 244., 1555., 10000.]
            .into_iter()
            .enumerate()
        {
            let actual = color::eotf(i as f64 / 5.) * 10000.;
            assert!((actual - nit).abs() < 0.5);
            assert!((color::apl_percent(actual) - 20. * i as f64).abs() < 1e-7);
        }
        assert_eq!(clock(90., false), "01:30");
        assert_eq!(clock(3599.9999, true), "1:00:00.000");
    }

    #[test]
    fn zoom_is_anchored_and_pan_stays_in_the_video() {
        let mut view = View {
            left: 0.,
            span: 120.,
        };
        view.transform(120., 0.25, 2., 0.);
        assert_eq!((view.left, view.span), (15., 60.));
        view.transform(120., 0.5, 1., -2.);
        assert_eq!(view.left, 60.);
        view.transform(120., 0.5, 0.01, 0.);
        assert_eq!((view.left, view.span), (0., 120.));
    }

    #[test]
    fn thin_bands_survive_reduction_and_cursor_uses_original_sample() {
        let mut samples: Vec<_> = (0..120)
            .map(|i| Sample {
                time: i as f64 / 10.,
                peak: 100.,
                avg: 5.,
                r709: 1.,
                rp3: 0.,
                r2020: 0.,
            })
            .collect();
        samples[42].r709 = 0.5;
        samples[42].rp3 = 0.5;
        samples[43].r709 = 0.75;
        samples[43].r2020 = 0.25;
        let selected = gamut_indices(&samples, 2);
        assert!(selected.contains(&42) && selected.contains(&43));
        assert!(selected.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(bands(&samples[42]), [0., 0.5, 1., 1.]);
        assert_eq!(bands(&samples[43]), [0., 0.75, 0.75, 1.]);
        assert_eq!(nearest(&samples, 4.68).unwrap().time, 4.7);
    }
}
