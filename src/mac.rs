// AppKit calls these functions on the main thread while the view's GL context is current.
// All AppKit types and SDK declarations stay on the Objective-C side of this interface.
use super::{configure, Lumex};
use egui::{vec2, Event, Modifiers, PointerButton, RawInput};
use egui_glow::{glow, Painter};
use std::{
    cell::RefCell,
    ffi::{c_char, c_void, CStr, CString, OsStr},
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    sync::Arc,
    time::Instant,
};

extern "C" {
    fn mac_run() -> i32;
    fn mac_gl_proc(symbol: *const c_char) -> *const c_void;
    fn mac_dialog(suggested: *const c_char) -> *mut c_char;
    fn mac_free(path: *mut c_char);
}

struct View {
    ctx: egui::Context,
    app: Lumex,
    painter: Painter,
    start: Instant,
    reported: bool,
}

thread_local! {
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
    static INPUT: RefCell<RawInput> = RefCell::new(RawInput::default());
    static INITIAL: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub fn run(input: Option<PathBuf>) -> anyhow::Result<()> {
    INITIAL.replace(input);
    // main() calls this before starting the UI event loop.
    let status = unsafe { mac_run() };
    anyhow::ensure!(status == 0, "AppKit/OpenGL window failed ({status})");
    Ok(())
}

pub(super) fn dialog(name: Option<String>) -> Option<PathBuf> {
    let suggested = match name {
        Some(n) => Some(CString::new(n).ok()?),
        None => None,
    };
    // The panel returns a strdup-owned filesystem path, or null on cancellation.
    unsafe {
        let p = mac_dialog(suggested.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()));
        if p.is_null() {
            return None;
        }
        let path = PathBuf::from(OsStr::from_bytes(CStr::from_ptr(p).to_bytes()));
        mac_free(p);
        Some(path)
    }
}

#[no_mangle]
extern "C" fn rust_init() {
    let ctx = egui::Context::default();
    let app = configure(&ctx, INITIAL.take());
    let gl = unsafe {
        glow::Context::from_loader_function(|symbol| {
            let s = CString::new(symbol).unwrap();
            mac_gl_proc(s.as_ptr())
        })
    };
    let painter = Painter::new(Arc::new(gl), "", None, true).expect("OpenGL 3.2 renderer");
    VIEW.replace(Some(View {
        ctx,
        app,
        painter,
        start: Instant::now(),
        reported: false,
    }));
}

#[no_mangle]
extern "C" fn rust_draw(w: i32, h: i32, scale: f64) {
    VIEW.with_borrow_mut(|slot| {
        let Some(View {
            ctx,
            app,
            painter,
            start,
            reported,
        }) = slot
        else {
            return;
        };
        let size = [w as u32, h as u32];
        let mut raw = INPUT.with_borrow_mut(RawInput::take);
        raw.time = Some(start.elapsed().as_secs_f64());
        raw.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            vec2(w as f32, h as f32) / scale as f32,
        ));
        raw.viewports
            .entry(raw.viewport_id)
            .or_default()
            .native_pixels_per_point = Some(scale as f32);
        let out = ctx.run(raw, |ctx| app.draw(ctx));
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        painter.clear(size, [0., 0., 0., 1.]);
        painter.paint_and_update_textures(size, out.pixels_per_point, &jobs, &out.textures_delta);
        if !*reported && app.report.is_some() && !jobs.is_empty() {
            if std::env::var("HDR_LUMEX_MAC_SMOKE").as_deref() == Ok("1") {
                eprintln!("MAC_DASHBOARD_OK");
            }
            *reported = true;
        }
    })
}

#[no_mangle]
extern "C" fn rust_destroy() {
    if let Some(mut view) = VIEW.take() {
        view.painter.destroy();
    }
}

#[no_mangle]
unsafe extern "C" fn rust_open(path: *const c_char) {
    // Caller keeps the NSURL or allocated path alive for the duration of this call.
    let path = PathBuf::from(OsStr::from_bytes(CStr::from_ptr(path).to_bytes()));
    INPUT.with_borrow_mut(|i| {
        i.dropped_files.push(egui::DroppedFile {
            path: Some(path),
            ..Default::default()
        })
    });
}
#[no_mangle]
extern "C" fn rust_hover(active: i32) {
    INPUT.with_borrow_mut(|i| {
        i.hovered_files
            .resize_with(usize::from(active != 0), Default::default)
    });
}
fn modifiers(bits: i32) -> Modifiers {
    Modifiers {
        shift: bits & 1 != 0,
        ctrl: bits & 2 != 0,
        alt: bits & 4 != 0,
        mac_cmd: bits & 8 != 0,
        command: bits & 8 != 0,
    }
}
#[no_mangle]
extern "C" fn rust_pointer(x: f64, y: f64, button: i32, down: i32, bits: i32) {
    INPUT.with_borrow_mut(|i| {
        let pos = egui::pos2(x as f32, y as f32);
        i.modifiers = modifiers(bits);
        if button == -2 {
            i.events.push(Event::PointerGone);
            return;
        }
        i.events.push(Event::PointerMoved(pos));
        let button = match button {
            0 => PointerButton::Primary,
            1 => PointerButton::Secondary,
            2 => PointerButton::Middle,
            _ => return,
        };
        i.events.push(Event::PointerButton {
            pos,
            button,
            pressed: down != 0,
            modifiers: i.modifiers,
        });
    });
}
#[no_mangle]
extern "C" fn rust_scroll(x: f64, y: f64, bits: i32) {
    INPUT.with_borrow_mut(|i| {
        i.modifiers = modifiers(bits);
        i.events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(x as f32, y as f32),
            modifiers: i.modifiers,
        });
    });
}
#[no_mangle]
extern "C" fn rust_zoom(factor: f64) {
    INPUT.with_borrow_mut(|i| i.events.push(Event::Zoom(factor as f32)));
}
