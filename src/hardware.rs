//! Select an actual hardware pixel format. Never report GPU success for
//! a decoder that silently negotiated its software format.
use anyhow::{ensure, Context, Result};
use ffmpeg_next::{self as av, codec, decoder, ffi::*, frame::Video, Rational};
use std::ptr;

#[cfg(target_os = "windows")]
pub const DEVICES: &[&str] = &["d3d11va", "qsv", "cuda"];
#[cfg(target_os = "macos")]
pub const DEVICES: &[&str] = &["videotoolbox"];
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const DEVICES: &[&str] = &["vaapi", "cuda"];

// FFmpeg owns both the candidates and AVCodecHWConfig array. Their sentinels
// are AV_PIX_FMT_NONE and null respectively. No stack pointers cross callbacks.
unsafe extern "C" fn choose(
    ctx: *mut AVCodecContext,
    mut formats: *const AVPixelFormat,
) -> AVPixelFormat {
    let none = AVPixelFormat::AV_PIX_FMT_NONE;
    let device = (*ctx).hw_device_ctx;
    if device.is_null() || formats.is_null() {
        return none;
    }
    let kind = (*((*device).data as *const AVHWDeviceContext)).type_;
    while *formats != none {
        let mut index = 0;
        loop {
            let cfg = avcodec_get_hw_config((*ctx).codec, index);
            if cfg.is_null() {
                break;
            }
            if (*cfg).device_type == kind
                && (*cfg).pix_fmt == *formats
                && ((*cfg).methods & AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32) != 0
            {
                return *formats;
            }
            index += 1;
        }
        formats = formats.add(1);
    }
    none
}

pub fn open(params: codec::Parameters, tb: Rational, device: &str) -> Result<decoder::Video> {
    let id = params.id();
    let named = match (device, id) {
        ("qsv", _) => format!("{}_qsv", id.name()),
        ("cpu", codec::Id::AV1) => "libdav1d".to_owned(),
        _ => id.name().to_owned(),
    };
    let codec =
        decoder::find_by_name(&named).with_context(|| format!("decoder {named} unavailable"))?;
    let mut ctx = codec::Context::new_with_codec(codec);
    ctx.set_parameters(params)?;
    if device == "cpu" {
        // Keep enough CPU time for the Rayon pixel workers.
        let count = std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1)
            .min(8);
        let mut config = codec::threading::Config::count(count);
        config.kind = codec::threading::Type::Frame;
        ctx.set_threading(config);
    } else {
        let name = std::ffi::CString::new(device)?;
        // On success the codec context takes ownership of the device reference.
        // Its destructor unrefs it on failure, cancellation and normal completion.
        unsafe {
            let kind = av_hwdevice_find_type_by_name(name.as_ptr());
            ensure!(
                kind != AVHWDeviceType::AV_HWDEVICE_TYPE_NONE,
                "device API unavailable"
            );
            let c = ctx.as_mut_ptr();
            let result = av_hwdevice_ctx_create(
                &mut (*c).hw_device_ctx,
                kind,
                ptr::null(),
                ptr::null_mut(),
                0,
            );
            ensure!(
                result >= 0,
                "cannot initialize device ({})",
                av::Error::from(result)
            );
            (*c).get_format = Some(choose);
            (*c).thread_count = 1;
        }
    }
    let mut d = ctx.decoder();
    d.set_packet_time_base(tb);
    Ok(d.open_as(codec)?.video()?)
}

pub fn download(frame: &Video) -> Result<Video> {
    let mut cpu = Video::empty();
    // Hardware frame references remain live until both calls complete.
    unsafe {
        ensure!(
            !(*frame.as_ptr()).hw_frames_ctx.is_null(),
            "no hardware surfaces"
        );
        let result = av_hwframe_transfer_data(cpu.as_mut_ptr(), frame.as_ptr(), 0);
        ensure!(
            result >= 0,
            "hardware transfer failed ({})",
            av::Error::from(result)
        );
        ensure!(
            av_frame_copy_props(cpu.as_mut_ptr(), frame.as_ptr()) >= 0,
            "cannot copy HDR metadata"
        );
    }
    Ok(cpu)
}
