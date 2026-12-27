use crate::{analyze, export, Options, Report};
#[cfg(not(target_os = "macos"))]
use eframe::egui;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod mac;
use egui::{vec2, Button, Color32, Frame, RichText, Stroke, Ui};
use egui_plot::{Bar, BarChart, Line, Plot, Points};
#[cfg(target_os = "macos")]
pub use mac::run;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const BACK: Color32 = Color32::from_rgb(13, 18, 27);
const PANEL: Color32 = Color32::from_rgb(22, 30, 43);
const MUTED: Color32 = Color32::from_rgb(159, 178, 201);
const MINT: Color32 = Color32::from_rgb(88, 229, 197);
const AMBER: Color32 = Color32::from_rgb(255, 193, 103);
const BLUE: Color32 = Color32::from_rgb(110, 172, 255);
const LILAC: Color32 = Color32::from_rgb(201, 153, 255);

fn configure(ctx: &egui::Context, input: Option<PathBuf>) -> Lumex {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACK;
    visuals.extreme_bg_color = BACK;
    visuals.selection.bg_fill = Color32::from_rgb(23, 93, 94);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(39, 52, 72);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = vec2(8., 7.);
        style.spacing.button_padding = vec2(10., 6.);
    });
    let mut app = Lumex::default();
    if let Some(path) = input {
        app.start(path);
    }
    app
}

#[cfg(not(target_os = "macos"))]
pub fn run(input: Option<PathBuf>) -> anyhow::Result<()> {
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200., 860.])
            .with_min_inner_size([800., 560.])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "HDR Lumex 2",
        native,
        Box::new(move |cc| {
            let app = configure(&cc.egui_ctx, input);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

struct Job {
    cancel: Arc<AtomicBool>,
    progress: Arc<Mutex<(f32, String)>>,
    thread: JoinHandle<anyhow::Result<Report>>,
}

#[derive(Default)]
struct Lumex {
    options: Options,
    path: Option<PathBuf>,
    job: Option<Job>,
    report: Option<Report>,
    notice: Option<(Color32, String)>,
    reset: bool,
}

impl Drop for Lumex {
    fn drop(&mut self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }
}

fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().strong().color(MUTED));
}

fn primary(text: &str) -> Button<'_> {
    Button::new(RichText::new(text).strong().color(BACK))
        .fill(MINT)
        .corner_radius(6)
}

fn card() -> Frame {
    Frame::new().fill(PANEL).corner_radius(9).inner_margin(12)
}

impl Lumex {
    fn start(&mut self, path: PathBuf) {
        if self.job.is_some() {
            return;
        }
        if !path.is_file() {
            self.notice = Some((AMBER, "Choose a local video file.".into()));
            return;
        }
        self.path = Some(path.clone());
        self.report = None;
        self.notice = None;
        let options = self.options;
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Mutex::new((0., String::from("Reading video metadata"))));
        let stop = cancel.clone();
        let state = progress.clone();
        match thread::Builder::new()
            .name("analysis".into())
            .spawn(move || {
                analyze(&path, options, &stop, |value, label| {
                    let mut status = state.lock().unwrap();
                    status.0 = value.clamp(0., 1.);
                    if status.1 != label {
                        label.clone_into(&mut status.1);
                    }
                })
            }) {
            Ok(thread) => {
                self.job = Some(Job {
                    cancel,
                    progress,
                    thread,
                })
            }
            Err(e) => self.notice = Some((AMBER, e.to_string())),
        }
    }

    fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        if !job.thread.is_finished() {
            return;
        }
        let Some(job) = self.job.take() else { return };
        let result = job
            .thread
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Analysis worker stopped unexpectedly.")));
        if job.cancel.load(Ordering::Relaxed) {
            self.notice = Some((MUTED, "Analysis cancelled.".into()));
            return;
        }
        match result {
            Ok(report) => {
                self.report = Some(report);
                self.reset = true;
            }
            Err(e) => self.notice = Some((AMBER, format!("{e:#}"))),
        }
    }

    fn open(&mut self) {
        #[cfg(target_os = "macos")]
        let selected = mac::dialog(None);
        #[cfg(not(target_os = "macos"))]
        let selected = rfd::FileDialog::new()
            .add_filter("Video", &["mkv", "mp4", "mov", "ts", "m2ts", "webm", "m4v"])
            .add_filter("All files", &["*"])
            .pick_file();
        if let Some(path) = selected {
            self.start(path);
        }
    }

    fn save(&mut self, ext: &str) {
        let Some(report) = &self.report else { return };
        let stem = Path::new(&report.filename)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        #[cfg(target_os = "macos")]
        let selected = mac::dialog(Some(format!("{stem}-lumex.{ext}")));
        #[cfg(not(target_os = "macos"))]
        let selected = rfd::FileDialog::new()
            .add_filter(ext.to_uppercase(), &[ext])
            .set_file_name(format!("{stem}-lumex.{ext}"))
            .save_file();
        let Some(mut path) = selected else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension(ext);
        }
        if !path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case(std::ffi::OsStr::new(ext)))
        {
            self.notice = Some((AMBER, format!("Choose a separate .{ext} file.")));
            return;
        }
        let result = if ext == "html" {
            export::html(&path, report)
        } else {
            export::png(&path, report)
        };
        self.notice = Some(match result {
            Ok(()) => (MINT, format!("Saved {}", path.display())),
            Err(e) => (AMBER, format!("Export failed. {e:#}")),
        });
    }

    fn controls(&mut self, ui: &mut Ui) {
        let idle = self.job.is_none();
        let width = ui.available_width();
        ui.add_enabled_ui(idle, |ui| {
            if ui.add_sized([width, 36.], primary("Open video")).clicked() {
                self.open();
            }
            if let Some(path) = &self.path {
                ui.add(
                    egui::Label::new(path.file_name().unwrap_or_default().to_string_lossy())
                        .truncate(),
                )
                .on_hover_text(path.display().to_string());
            }
            ui.add_space(12.);
            caption(ui, "TIME SAMPLING");
            for (n, label) in [
                (0, "Every frame"),
                (1, "Every second"),
                (2, "Every 2 seconds"),
            ] {
                ui.radio_value(&mut self.options.interval, n, label);
            }
            ui.add_space(12.);
            caption(ui, "PROCESSING");
            ui.checkbox(&mut self.options.subsample, "Pixel subsampling")
                .on_hover_text("Read one pixel per 2 × 2 block. Disable to measure every pixel.");
            ui.checkbox(&mut self.options.gpu, "Prefer GPU decoding")
                .on_hover_text("Try hardware decoding and fall back to the CPU if unavailable.");
            ui.checkbox(&mut self.options.legacy, "v3 compatibility")
                .on_hover_text("Use the v3 matrix, range and padded 3840 × 2160 canvas.");
            ui.add_space(6.);
            if let Some(path) = &self.path {
                if ui
                    .add_sized([width, 32.], Button::new("Run again"))
                    .clicked()
                {
                    self.start(path.clone());
                }
                ui.small("Settings apply to the next run.");
            }
        });
        if self.report.is_some() {
            ui.add_space(12.);
            caption(ui, "EXPORT REPORT");
            for (ext, label) in [("html", "Offline HTML"), ("png", "PNG image")] {
                if ui.add_sized([width, 32.], Button::new(label)).clicked() {
                    self.save(ext);
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
impl eframe::App for Lumex {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.draw(ctx);
    }
}
impl Lumex {
    fn draw(&mut self, ctx: &egui::Context) {
        self.poll();
        if self.job.is_none() {
            if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()))
            {
                self.start(path);
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
                self.open();
            }
        }
        egui::TopBottomPanel::top("title")
            .frame(Frame::new().fill(PANEL).inner_margin(15))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("HDR").strong().size(20.).color(MINT));
                    ui.label(
                        RichText::new("Lumex 2")
                            .strong()
                            .size(20.)
                            .color(Color32::WHITE),
                    );
                    ui.separator();
                    caption(ui, "PQ   /   BT.2020");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(report) = &self.report {
                            ui.label(RichText::new(&report.decoder).color(MINT));
                        } else {
                            caption(ui, "LOCAL VIDEO ANALYSIS");
                        }
                    });
                });
            });
        egui::SidePanel::left("options")
            .resizable(false)
            .exact_width(212.)
            .frame(Frame::new().fill(PANEL).inner_margin(15))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
            });
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BACK).inner_margin(16))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("report")
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if let Some((color, message)) = &self.notice {
                            ui.colored_label(*color, message);
                        }
                        if let Some(job) = &self.job {
                            ui.add_space(ui.available_height() * 0.32);
                            ui.vertical_centered(|ui| {
                                ui.spinner();
                                let (value, text) = job.progress.lock().unwrap().clone();
                                ui.heading(text);
                                ui.add(
                                    egui::ProgressBar::new(value)
                                        .desired_width(360.)
                                        .show_percentage()
                                        .fill(MINT),
                                );
                                if job.cancel.load(Ordering::Relaxed) {
                                    ui.label("Cancelling…");
                                } else if ui.button("Cancel").clicked() {
                                    job.cancel.store(true, Ordering::Relaxed);
                                }
                            });
                        } else if let Some(report) = &self.report {
                            dashboard(ui, report, std::mem::take(&mut self.reset));
                        } else {
                            ui.add_space((ui.available_height() * 0.5 - 105.).max(8.));
                            ui.vertical_centered(|ui| {
                                let (area, _) =
                                    ui.allocate_exact_size(vec2(144., 66.), egui::Sense::hover());
                                for (i, h) in [
                                    7., 12., 22., 10., 18., 31., 52., 28., 20., 36., 60., 35., 19.,
                                    11., 22., 9., 6.,
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    let c = area.left_center() + vec2(8. + 8. * i as f32, 0.);
                                    ui.painter().rect_filled(
                                        egui::Rect::from_center_size(c, vec2(4., h)),
                                        2,
                                        if i < 9 { MINT } else { BLUE },
                                    );
                                }
                                ui.add_space(8.);
                                ui.label(
                                    RichText::new("Drop an HDR10 video here").size(23.).strong(),
                                );
                                ui.colored_label(MUTED, "MKV   /   MP4   /   MOV   /   TS");
                                ui.add_space(10.);
                                if ui.add_sized([152., 36.], primary("Choose file")).clicked() {
                                    self.open();
                                }
                            });
                        }
                    });
            });
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        } else if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let painter =
                ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "drop".into()));
            painter.rect_stroke(
                ctx.screen_rect().shrink(6.),
                10,
                Stroke::new(3_f32, MINT),
                egui::StrokeKind::Inside,
            );
        }
    }
}

fn dashboard(ui: &mut Ui, report: &Report, mut reset: bool) {
    let s = &report.stats;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{} × {}   /   {}   /   {} samples   /   {:.2} s",
                report.dimensions[0],
                report.dimensions[1],
                report.range,
                report.results.len(),
                report.total_duration
            ))
            .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            reset |= ui.button("Reset view").clicked();
        });
    });
    for warning in &report.warnings {
        ui.colored_label(AMBER, warning);
    }
    let metrics = [
        ("MaxCLL", s.max_cll, AMBER),
        ("MaxFALL", s.max_fall, MINT),
        ("Mean peak", s.ave_cll, AMBER),
        ("Mean FALL", s.ave_fall, MINT),
        ("Mean APL", s.mean_apl, BLUE),
        ("Median APL", s.median_apl, BLUE),
    ];
    let n = if ui.available_width() >= 760. { 6 } else { 3 };
    for row in metrics.chunks(n) {
        ui.columns(n, |cols| {
            for (col, &(name, value, color)) in cols.iter_mut().zip(row) {
                card().show(col, |ui| {
                    ui.set_min_width(ui.available_width());
                    caption(ui, name);
                    let unit = if name.ends_with("APL") { "%" } else { " nit" };
                    ui.label(
                        RichText::new(format!("{value:.2}{unit}"))
                            .size(15.)
                            .color(color)
                            .strong(),
                    );
                });
            }
        });
    }
    ui.small("Sample estimates   /   Ctrl or Cmd + scroll to zoom, drag to pan. Timelines share a cursor.");
    let height = ((ui.available_height() - 156.) / 3.).clamp(135., 290.);
    for gamut in [false, true] {
        card().show(ui, |ui| timeline(ui, report, gamut, height, reset));
    }
    card().show(ui, |ui| {
        ui.strong("APL distribution   /   samples per 1% bin");
        let bars = s
            .histogram
            .iter()
            .enumerate()
            .map(|(i, &count)| {
                Bar::new(i as f64 + 0.5, count as f64)
                    .width(0.88)
                    .fill(BLUE)
            })
            .collect();
        let mut plot = Plot::new("apl")
            .height(height)
            .y_axis_min_width(52.)
            .include_x(0.)
            .include_x(s.histogram.len() as f64)
            .include_y(0.)
            .allow_scroll(false)
            .x_axis_formatter(|m, _| format!("{}%", m.value));
        if reset {
            plot = plot.reset();
        }
        plot.show(ui, |p| {
            p.bar_chart(
                BarChart::new("APL", bars).element_formatter(Box::new(|b, _| {
                    format!(
                        "APL {:.0}–{:.0}%\n{:.0} samples",
                        b.argument - 0.5,
                        b.argument + 0.5,
                        b.value
                    )
                })),
            )
        });
    });
}

fn timeline(ui: &mut Ui, report: &Report, gamut: bool, height: f32, reset: bool) {
    let (title, series): (_, &[(&str, Color32)]) = if gamut {
        (
            "Gamut coverage",
            &[("Rec.709", BLUE), ("P3 only", LILAC), ("2020 only", AMBER)],
        )
    } else {
        ("Luminance (nits)", &[("Peak", AMBER), ("Average", MINT)])
    };
    ui.horizontal_wrapped(|ui| {
        ui.strong(title);
        for &(name, color) in series {
            ui.colored_label(color, name);
        }
    });
    let samples = &report.results;
    let end = report
        .total_duration
        .max(samples.last().map_or(0., |s| s.time))
        .max(0.1);
    let top = if gamut {
        102.
    } else {
        report.stats.max_cll.max(1.) * 1.05
    };
    let mut plot = Plot::new(title)
        .height(height)
        .y_axis_min_width(52.)
        // In egui_plot 0.32 default_x_bounds resets *every* paint,
        // including the next linked plot. Include endpoints only on auto-fit.
        .include_x(0.)
        .include_x(end)
        .set_margin_fraction(vec2(0.01, 0.01))
        .default_y_bounds(-top * 0.02, top)
        .link_axis("time", [true, false])
        .link_cursor("cursor", [true, false])
        .allow_zoom([true, false])
        .allow_drag([true, false])
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .x_axis_formatter(|m, _| format!("{}s", m.value))
        .y_grid_spacer(move |_| {
            let max = if gamut { 100. } else { top / 1.05 };
            let step = max / 4.;
            (0..=4)
                .map(|i| egui_plot::GridMark {
                    value: i as f64 * step,
                    step_size: step * 2.,
                })
                .collect()
        })
        .y_axis_formatter(move |m, _| {
            if gamut {
                format!("{:.0}%", m.value)
            } else if top > 20. {
                format!("{:.0}", m.value)
            } else {
                format!("{:.2}", m.value)
            }
        })
        .label_formatter(|_, _| String::new())
        .show_y(false);
    if reset {
        plot = plot.reset();
    }
    let width = ui.available_width().max(1.) as usize;
    let response = plot.show(ui, |p| {
        let bounds = p.plot_bounds();
        let first = samples
            .partition_point(|s| s.time < bounds.min()[0])
            .saturating_sub(1);
        let last = (samples.partition_point(|s| s.time <= bounds.max()[0]) + 1).min(samples.len());
        for (i, &(name, color)) in series.iter().enumerate() {
            let points = extrema(&samples[first..last], width, |s| {
                let value = if gamut {
                    [s.r709, s.rp3, s.r2020][i] * 100.
                } else {
                    [s.peak, s.avg][i]
                };
                [s.time, value]
            });
            if points.len() == 1 {
                p.points(Points::new(name, points).radius(4_f32).color(color));
            } else {
                p.line(Line::new(name, points).width(1.6_f32).color(color));
            }
        }
    });
    if let Some(pos) = response.response.hover_pos() {
        let time = response.transform.value_from_position(pos).x;
        response.response.on_hover_ui_at_pointer(|ui| {
            ui.monospace(nearest_label(samples, time));
        });
    }
}

fn nearest_label(samples: &[crate::Sample], time: f64) -> String {
    let i = samples.partition_point(|s| s.time < time);
    let nearest = if i == 0 {
        0
    } else if i == samples.len() || time - samples[i - 1].time <= samples[i].time - time {
        i - 1
    } else {
        i
    };
    let Some(s) = samples.get(nearest) else {
        return String::new();
    };
    format!(
        "{:.3} s\nPeak    {:.2} nit\nMean    {:.2} nit\n709     {:.2}%\nP3 only {:.2}%\n2020    {:.2}%",
        s.time, s.peak, s.avg, s.r709 * 100., s.rp3 * 100., s.r2020 * 100.
    )
}

// Limit geometry for long clips while preserving narrow spikes and their order.
fn extrema<T>(samples: &[T], width: usize, point: impl Fn(&T) -> [f64; 2]) -> Vec<[f64; 2]> {
    let mut out = Vec::with_capacity(samples.len().min(width * 2));
    for chunk in samples.chunks(samples.len().div_ceil(width).max(1)) {
        let mut min = point(&chunk[0]);
        let mut max = min;
        for p in chunk[1..].iter().map(&point) {
            if p[1] < min[1] {
                min = p;
            }
            if p[1] > max[1] {
                max = p;
            }
        }
        if min == max {
            out.push(min);
            if chunk.len() > 1 {
                out.push(point(&chunk[chunk.len() - 1]));
            }
        } else if min[0] < max[0] {
            out.extend([min, max]);
        } else {
            out.extend([max, min]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dashboard_draws_single_black_frame_at_both_widths() {
        let results = vec![crate::Sample {
            time: 0.,
            peak: 0.,
            avg: 0.,
            r709: 1.,
            rp3: 0.,
            r2020: 0.,
        }];
        let report = Report {
            filename: "black.mkv".into(),
            decoder: "CPU".into(),
            options: Options::default(),
            total_duration: 0.,
            stats: crate::color::summarize(&results),
            results,
            warnings: vec![],
            ffmpeg: "test".into(),
            dimensions: [1920, 1080],
            range: "limited".into(),
        };
        let ctx = egui::Context::default();
        for width in [530., 930.] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(width, 820.),
                )),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| dashboard(ui, &report, true));
            });
            assert!(!ctx
                .tessellate(output.shapes, output.pixels_per_point)
                .is_empty());
        }
    }

    #[test]
    fn timeline_preserves_peaks_and_troughs_in_order() {
        let points = [
            [0., 1.],
            [1., 1000.],
            [2., 0.],
            [3., 2.],
            [4., 3.],
            [5., 3.],
            [6., 3.],
            [7., 3.],
        ];
        assert_eq!(
            extrema(&points, 2, |p| *p),
            [points[1], points[2], points[4], points[7]]
        );
        assert_eq!(extrema(&points, 100, |p| *p), points);
    }
}
