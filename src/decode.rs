//! Local demux, decode, HDR metadata checks and timestamp-based sampling.
use crate::{color, hardware, Options, Report, Sample};
use anyhow::{bail, ensure, Context, Result};
use ffmpeg_next::{
    self as av,
    ffi::*,
    format::{context::Input, Pixel},
    frame::Video,
    software::scaling,
};
use std::{
    ffi::{c_void, CStr, CString},
    path::Path,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
};

fn check(cancel: &AtomicBool) -> Result<()> {
    ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
    Ok(())
}

pub fn analyze(
    path: &Path,
    options: Options,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f32, &str),
) -> Result<Report> {
    check(cancel)?;
    ensure!(options.interval <= 2, "expected interval 0, 1 or 2");
    av::init()?;
    let path = std::path::absolute(path)?;
    ensure!(path.is_file(), "Select a local video file");
    let mut warnings = Vec::new();
    let devices = if options.gpu { hardware::DEVICES } else { &[] };
    for &device in devices.iter().chain(["cpu"].iter()) {
        check(cancel)?;
        progress(0., device);
        let result = attempt(&path, options, device, cancel, &mut progress);
        check(cancel)?;
        match result {
            Ok(mut report) => {
                report.warnings.splice(0..0, warnings);
                progress(1., device);
                return Ok(report);
            }
            // Reopen from the beginning, never combine partial hardware and CPU results.
            Err(e) if device != "cpu" => warnings.push(format!("{device}: {e:#}")),
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

unsafe extern "C" fn interrupted(opaque: *mut c_void) -> i32 {
    (*(opaque as *const AtomicBool)).load(Ordering::Relaxed) as i32
}

// Bound the interrupt flag's lifetime to a private input handle. The format
// context and any blocking read callbacks disappear before the reference.
struct LocalInput<'a> {
    input: Input,
    _cancel: &'a AtomicBool,
}
fn local_input<'a>(path: &Path, cancel: &'a AtomicBool) -> Result<LocalInput<'a>> {
    let filename = CString::new(path.to_str().context("File name is not UTF-8")?)?;
    unsafe {
        let mut ctx = avformat_alloc_context();
        ensure!(!ctx.is_null(), "cannot allocate input");
        (*ctx).interrupt_callback = AVIOInterruptCB {
            callback: Some(interrupted),
            opaque: ptr::from_ref(cancel).cast_mut().cast(),
        };
        // avformat_free_context owns these av_strdup strings. Restrict even
        // development builds linked against a full system FFmpeg.
        (*ctx).protocol_whitelist = av_strdup(c"file".as_ptr());
        (*ctx).format_whitelist =
            av_strdup(c"matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,mpegts".as_ptr());
        if (*ctx).protocol_whitelist.is_null() || (*ctx).format_whitelist.is_null() {
            avformat_free_context(ctx);
            bail!("cannot allocate input options")
        }
        let rc = avformat_open_input(&mut ctx, filename.as_ptr(), ptr::null(), ptr::null_mut());
        // avformat_open_input frees the caller-supplied context on failure.
        ensure!(
            rc >= 0,
            "Cannot open local MKV, MP4, MOV or TS ({})",
            av::Error::from(rc)
        );
        let input = Input::wrap(ctx);
        let rc = avformat_find_stream_info(ctx, ptr::null_mut());
        ensure!(rc >= 0, "Cannot probe video ({})", av::Error::from(rc));
        Ok(LocalInput {
            input,
            _cancel: cancel,
        })
    }
}

fn tags(
    transfer: AVColorTransferCharacteristic,
    primaries: AVColorPrimaries,
    space: AVColorSpace,
) -> Result<()> {
    ensure!(
        transfer != AVColorTransferCharacteristic::AVCOL_TRC_ARIB_STD_B67,
        "HLG is not HDR10"
    );
    ensure!(
        transfer == AVColorTransferCharacteristic::AVCOL_TRC_SMPTE2084,
        "HDR10 requires PQ / ST 2084"
    );
    ensure!(
        primaries == AVColorPrimaries::AVCOL_PRI_BT2020,
        "HDR10 requires BT.2020 primaries"
    );
    ensure!(
        matches!(
            space,
            AVColorSpace::AVCOL_SPC_BT2020_NCL | AVColorSpace::AVCOL_SPC_UNSPECIFIED
        ),
        "Expected BT.2020 non-constant luminance matrix"
    );
    Ok(())
}

unsafe fn check_side_data(data: *const AVPacketSideData, n: i32) -> Result<()> {
    use AVPacketSideDataType::*;
    if n > 0 {
        ensure!(
            av_packet_side_data_get(data, n, AV_PKT_DATA_DOVI_CONF).is_null(),
            "Dolby Vision is not HDR10"
        );
        ensure!(
            av_packet_side_data_get(data, n, AV_PKT_DATA_DYNAMIC_HDR10_PLUS).is_null(),
            "HDR10+ dynamic metadata"
        );
    }
    Ok(())
}

fn validate_frame(frame: &Video, params: &av::codec::Parameters) -> Result<()> {
    use AVFrameSideDataType::*;
    ensure!(!frame.is_corrupt(), "Corrupt video frame");
    unsafe {
        let f = &*frame.as_ptr();
        let p = &*params.as_ptr();
        let trc = if f.color_trc == AVColorTransferCharacteristic::AVCOL_TRC_UNSPECIFIED {
            p.color_trc
        } else {
            f.color_trc
        };
        let pri = if f.color_primaries == AVColorPrimaries::AVCOL_PRI_UNSPECIFIED {
            p.color_primaries
        } else {
            f.color_primaries
        };
        let matrix = if f.colorspace == AVColorSpace::AVCOL_SPC_UNSPECIFIED {
            p.color_space
        } else {
            f.colorspace
        };
        tags(trc, pri, matrix)?;
        for (kind, name) in [
            (AV_FRAME_DATA_DOVI_METADATA, "Dolby Vision"),
            (AV_FRAME_DATA_DOVI_RPU_BUFFER, "Dolby Vision"),
            (AV_FRAME_DATA_DYNAMIC_HDR_PLUS, "HDR10+"),
            (AV_FRAME_DATA_DYNAMIC_HDR_VIVID, "HDR Vivid"),
        ] {
            ensure!(
                av_frame_get_side_data(f, kind).is_null(),
                "Unsupported dynamic metadata ({name})"
            );
        }
    }
    Ok(())
}

struct Converter {
    full: bool,
    scaler: scaling::Context,
    output: Video,
}
impl Converter {
    fn new(src: &Video, full: bool, legacy: bool) -> Result<Self> {
        let (w, h) = (src.width(), src.height());
        ensure!(
            w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 8192 * 4320,
            "Unsupported dimensions {w} x {h}"
        );
        let mut scaler = scaling::Context::get(
            src.format(),
            w,
            h,
            Pixel::GBRP10LE,
            w,
            h,
            scaling::Flags::BICUBIC,
        )?;
        let mut output = Video::empty();
        output.set_format(Pixel::GBRP10LE);
        output.set_width(w);
        output.set_height(h);
        unsafe {
            // FFmpeg 7.1 libswscale/yuv2rgb.c normalizes limited luma
            // with 255/219. At 10 bits nominal white (940) then maps to
            // 255*4 = 1020 instead of 1023. Apply the same 16.16 gain to
            // luma and chroma before rounding. Full-range input is already
            // in 0..1023. Legacy mode intentionally keeps the old scale.
            let gain = if full || legacy {
                1 << 16
            } else {
                ((1023 << 16) + 510) / 1020
            };
            let coeff = sws_getCoefficients(SWS_CS_BT2020);
            ensure!(
                sws_setColorspaceDetails(
                    scaler.as_mut_ptr(),
                    coeff,
                    full as i32,
                    coeff,
                    1,
                    0,
                    gain,
                    1 << 16
                ) >= 0,
                "BT.2020 conversion unavailable"
            );
            ensure!(
                av_frame_get_buffer(output.as_mut_ptr(), 32) >= 0,
                "cannot allocate GBR planes"
            );
        }
        Ok(Self {
            full,
            scaler,
            output,
        })
    }
    fn run(&mut self, src: &Video) -> Result<&Video> {
        // sws_scale uses each signed byte stride. Unlike the wrapper's run(),
        // check the returned line count before reusing the previous output buffer.
        unsafe {
            let input = &*src.as_ptr();
            let dst = &mut *self.output.as_mut_ptr();
            let rows = sws_scale(
                self.scaler.as_mut_ptr(),
                input.data.as_ptr().cast(),
                input.linesize.as_ptr(),
                0,
                input.height,
                dst.data.as_ptr(),
                dst.linesize.as_ptr(),
            );
            ensure!(rows == input.height, "Incomplete RGB conversion");
        }
        Ok(&self.output)
    }
}

// Reproduce FFmpeg 7.1 vf_pad for common planar 10-bit sources. Padding
// *before* upsampling matters at the chroma boundary. Reuse the canvas.
// drawutils.c scales limited-range 8-bit black (16,128,128) by 1023/255,
// resulting in (64,514,514), not nominal neutral chroma (512).
fn legacy_canvas<'a>(
    storage: &'a mut Option<Video>,
    src: &'a Video,
    full: bool,
) -> Result<&'a Video> {
    let (w, h) = (src.width(), src.height());
    ensure!(w > 0 && h > 0, "Empty frame");
    ensure!(w <= 3840 && h <= 2160, "Legacy canvas limited to 3840x2160");
    if (w, h) == (3840, 2160) {
        return Ok(src);
    }
    let (sub_x, sub_y) = match src.format() {
        Pixel::YUV420P10LE | Pixel::P010LE => (1, 1),
        Pixel::YUV422P10LE => (1, 0),
        Pixel::YUV444P10LE => (0, 0),
        _ => bail!("Unsupported legacy padding format {:?}", src.format()),
    };
    let p010 = src.format() == Pixel::P010LE;
    if storage.as_ref().is_none_or(|v| v.format() != src.format()) {
        let mut dst = Video::empty();
        dst.set_format(src.format());
        dst.set_width(3840);
        dst.set_height(2160);
        unsafe {
            ensure!(
                av_frame_get_buffer(dst.as_mut_ptr(), 32) >= 0,
                "cannot allocate legacy canvas"
            );
        }
        for i in 0..dst.planes() {
            let white = if p010 { 65535_u32 } else { 1023 };
            let code = if full {
                if i == 0 {
                    0
                } else {
                    white.div_ceil(2)
                }
            } else {
                (white * if i == 0 { 16 } else { 128 } + 127) / 255
            };
            let bytes = (code as u16).to_le_bytes();
            for px in dst.data_mut(i).as_chunks_mut::<2>().0 {
                *px = bytes;
            }
        }
        *storage = Some(dst);
    }
    let dst = storage.as_mut().unwrap();
    let x = (((3840 - w) / 2) >> sub_x) << sub_x;
    let y = (((2160 - h) / 2) >> sub_y) << sub_y;
    for i in 0..dst.planes() {
        let (sx, sy) = if i == 0 { (0, 0) } else { (sub_x, sub_y) };
        let bytes = if p010 && i == 1 { 4 } else { 2 };
        let stride = dst.stride(i);
        let offset = (y >> sy) as usize * stride + (x >> sx) as usize * bytes;
        let width = src.plane_width(i) as usize * bytes;
        let height = src.plane_height(i) as usize;
        ensure!(
            offset + stride * (height - 1) + width <= dst.data(i).len(),
            "legacy plane out of range"
        );
        // FFmpeg-decoded planes may have a negative stride. Copy exactly
        // width bytes per row instead of constructing an unsigned source slice.
        unsafe {
            let f = &*src.as_ptr();
            ensure!(
                f.linesize[i].unsigned_abs() as usize >= width && !f.data[i].is_null(),
                "invalid source plane"
            );
            av_image_copy_plane(
                dst.data_mut(i).as_mut_ptr().add(offset),
                stride as i32,
                f.data[i],
                f.linesize[i],
                width as i32,
                height as i32,
            );
        }
    }
    Ok(dst)
}

struct Sampler<'a> {
    canvas: Option<Video>,
    options: Options,
    cancel: &'a AtomicBool,
    gpu: bool,
    results: Vec<Sample>,
    pending: Option<Video>,
    converter: Option<Converter>,
    dimensions: [u32; 2],
    full: Option<bool>,
    range_unknown: bool,
    matrix_unknown: bool,
}

fn depth(format: AVPixelFormat) -> Result<()> {
    unsafe {
        let desc = av_pix_fmt_desc_get(format);
        ensure!(
            !desc.is_null()
                && (*desc).nb_components >= 3
                && (&(*desc).comp)[..3].iter().all(|c| c.depth == 10),
            "HDR10 requires 10-bit video"
        );
    }
    Ok(())
}

impl Sampler<'_> {
    fn sample(&mut self, video: Video, time: f64) -> Result<()> {
        check(self.cancel)?;
        let src = if self.gpu {
            hardware::download(&video)?
        } else {
            video
        };
        depth(src.format().into())?;
        let full = self.full.unwrap_or_default();
        let src = if self.options.legacy {
            legacy_canvas(&mut self.canvas, &src, full)?
        } else {
            &src
        };
        let (w, h) = (src.width(), src.height());
        if self.converter.as_ref().is_none_or(|c| {
            let spec = c.scaler.input();
            c.full != full || (spec.format, spec.width, spec.height) != (src.format(), w, h)
        }) {
            self.converter = Some(Converter::new(src, full, self.options.legacy)?);
        }
        let converted = self.converter.as_mut().unwrap().run(src)?;
        self.results.push(color::measure(
            converted,
            time,
            self.options.subsample,
            self.options.legacy,
            self.cancel,
        )?);
        Ok(())
    }

    // Match vf_fps's AV_ROUND_NEAR_INF and keep the last input whose rounded
    // PTS is <= the output timestamp. Hold only one referenced decode surface.
    fn flush_until(&mut self, limit: usize) -> Result<()> {
        let delta = self.options.interval as f64;
        if self.results.len() >= limit {
            return Ok(());
        }
        ensure!(
            limit - self.results.len() <= 86400,
            "Invalid timestamp discontinuity"
        );
        if let Some(frame) = self.pending.take() {
            self.sample(frame, self.results.len() as f64 * delta)?;
            while self.results.len() < limit {
                check(self.cancel)?;
                let mut duplicate = self.results.last().unwrap().clone();
                duplicate.time = self.results.len() as f64 * delta;
                self.results.push(duplicate);
            }
        }
        Ok(())
    }

    fn accept(&mut self, frame: Video, time: f64, params: &av::codec::Parameters) -> Result<()> {
        validate_frame(&frame, params)?;
        let dimensions = [frame.width(), frame.height()];
        if self.dimensions == [0, 0] {
            self.dimensions = dimensions;
        }
        ensure!(
            self.dimensions == dimensions,
            "Resolution changed during playback"
        );
        unsafe {
            let f = &*frame.as_ptr();
            let p = &*params.as_ptr();
            if self.gpu {
                ensure!(
                    !f.hw_frames_ctx.is_null(),
                    "decoder did not produce hardware frames"
                );
                depth((*((*f.hw_frames_ctx).data as *const AVHWFramesContext)).sw_format)?;
            } else {
                depth(frame.format().into())?;
            }
            let range = if f.color_range == AVColorRange::AVCOL_RANGE_UNSPECIFIED {
                p.color_range
            } else {
                f.color_range
            };
            self.range_unknown |= range == AVColorRange::AVCOL_RANGE_UNSPECIFIED;
            self.matrix_unknown |= f.colorspace == AVColorSpace::AVCOL_SPC_UNSPECIFIED
                && p.color_space == AVColorSpace::AVCOL_SPC_UNSPECIFIED;
            let full = range == AVColorRange::AVCOL_RANGE_JPEG;
            ensure!(
                *self.full.get_or_insert(full) == full,
                "Color range changed during playback"
            );
        }
        let interval = self.options.interval;
        if interval == 0 {
            return self.sample(frame, time);
        }
        self.flush_until(slot(time, interval))?;
        self.pending = Some(frame);
        Ok(())
    }
}

fn slot(seconds: f64, interval: u8) -> usize {
    (seconds / interval as f64).round() as usize
}

fn attempt(
    path: &Path,
    options: Options,
    device: &str,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(f32, &str),
) -> Result<Report> {
    use av::packet::Ref;
    let mut handle = local_input(path, cancel)?;
    let input = &mut handle.input;
    let stream = input
        .streams()
        .find(|s| {
            s.parameters().medium() == av::media::Type::Video
                && !s
                    .disposition()
                    .contains(av::format::stream::Disposition::ATTACHED_PIC)
        })
        .context("No video stream")?;
    let index = stream.index();
    let params = stream.parameters();
    let tb = stream.time_base();
    let ticks = f64::from(tb);
    ensure!(ticks.is_finite() && ticks > 0., "Invalid time base");
    let rate = f64::from(stream.avg_frame_rate());
    let fps = if rate.is_finite() && rate > 0. {
        rate
    } else {
        f64::from(stream.rate())
    };
    let guess = if fps.is_finite() && fps > 0. {
        fps.recip()
    } else {
        1. / 24.
    };
    let duration = if stream.duration() > 0 {
        stream.duration() as f64 * ticks
    } else {
        input.duration().max(0) as f64 / 1e6
    };
    unsafe {
        let p = &*params.as_ptr();
        let tag = p.codec_tag.to_le_bytes();
        ensure!(
            ![b"dvhe", b"dvh1", b"dav1", b"dvav", b"dva1"].contains(&&tag),
            "Dolby Vision is not HDR10"
        );
        check_side_data(p.coded_side_data, p.nb_coded_side_data)?;
        tags(p.color_trc, p.color_primaries, p.color_space)?;
    }
    ensure!(
        matches!(
            params.id(),
            av::codec::Id::HEVC | av::codec::Id::H264 | av::codec::Id::AV1 | av::codec::Id::VP9
        ),
        "Unsupported codec"
    );
    let mut decoder = hardware::open(params.clone(), tb, device)?;
    let decoder_name = format!("{} / {}", device, decoder.codec().unwrap().name());
    let mut sampler = Sampler {
        canvas: None,
        options,
        cancel,
        gpu: device != "cpu",
        results: Vec::new(),
        pending: None,
        converter: None,
        dimensions: [0, 0],
        full: None,
        range_unknown: false,
        matrix_unknown: false,
    };
    let mut base = None;
    let mut end = 0.0;
    let mut last = 0.0;
    let mut synthetic = false;
    let mut frames = 0usize;
    loop {
        check(cancel)?;
        let mut packet = av::Packet::empty();
        let eof = match packet.read(input) {
            Ok(()) if packet.stream() != index => continue,
            Ok(()) => {
                ensure!(!packet.is_corrupt(), "Corrupt video packet");
                unsafe {
                    let p = &*packet.as_ptr();
                    check_side_data(p.side_data, p.side_data_elems)?;
                }
                decoder.send_packet(&packet).context("Decode failed")?;
                false
            }
            Err(av::Error::Eof) => {
                decoder.send_eof()?;
                true
            }
            Err(e) => return Err(e).context("Read failed"),
        };
        loop {
            check(cancel)?;
            let mut frame = Video::empty();
            match decoder.receive_frame(&mut frame) {
                Err(av::Error::Eof) => break,
                Err(av::Error::Other {
                    errno: av::error::EAGAIN,
                }) if !eof => break,
                Err(e) => return Err(e).context("Frame decode failed"),
                Ok(()) => {}
            }
            let time = match frame.timestamp().or_else(|| frame.pts()) {
                Some(pts) => {
                    let start = *base
                        .get_or_insert_with(|| pts.saturating_sub((end / ticks).round() as i64));
                    let t = pts.saturating_sub(start) as f64 * ticks;
                    if t < last {
                        synthetic = true;
                        end
                    } else {
                        t
                    }
                }
                None => {
                    synthetic = true;
                    end
                }
            };
            let span = unsafe { (*frame.as_ptr()).duration } as f64 * ticks;
            end = time + if span > 0. { span } else { guess };
            last = time;
            let display = if options.legacy && options.interval == 0 {
                frames as f64 * guess
            } else {
                time
            };
            sampler.accept(frame, display, &params)?;
            frames += 1;
            let fraction = if duration > 0. {
                (end / duration).min(0.999)
            } else {
                0.
            };
            progress(fraction as f32, &decoder_name);
        }
        if eof {
            break;
        }
    }
    ensure!(frames > 0, "No video frames decoded");
    if options.interval != 0 {
        sampler.flush_until(slot(end, options.interval).max(1))?;
    }
    let mut warnings = Vec::new();
    if synthetic {
        warnings.push("Missing or backwards PTS, interpolated using frame duration".into());
    }
    if sampler.range_unknown {
        warnings.push("Missing color range, assumed limited".into());
    }
    if sampler.matrix_unknown {
        warnings.push("Missing matrix, assumed BT.2020 NCL".into());
    }
    let stats = color::summarize(&sampler.results);
    Ok(Report {
        filename: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        decoder: decoder_name,
        options,
        total_duration: end,
        results: sampler.results,
        stats,
        warnings,
        ffmpeg: unsafe { CStr::from_ptr(av_version_info()) }
            .to_string_lossy()
            .into(),
        dimensions: sampler.dimensions,
        range: if sampler.full == Some(true) {
            "full"
        } else {
            "limited"
        }
        .into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearest_half_up() {
        assert_eq!(slot(0.49, 1), 0);
        assert_eq!(slot(0.5, 1), 1);
        assert_eq!(slot(1., 2), 1);
        assert_eq!(slot(2.99, 2), 1);
    }
    #[test]
    fn cancellation_precedes_open_and_retry() {
        let options = Options {
            gpu: true,
            ..Options::default()
        };
        let result = analyze(
            Path::new("missing"),
            options,
            &AtomicBool::new(true),
            |_, _| panic!(),
        );
        assert_eq!(result.unwrap_err().to_string(), "cancelled");
    }

    #[test]
    fn hdr_checks_reject_dynamic_frame_data() {
        let mut params = av::codec::Parameters::new();
        unsafe {
            let p = &mut *params.as_mut_ptr();
            p.color_trc = AVColorTransferCharacteristic::AVCOL_TRC_SMPTE2084;
            p.color_primaries = AVColorPrimaries::AVCOL_PRI_BT2020;
            p.color_space = AVColorSpace::AVCOL_SPC_BT2020_NCL;
        }
        use AVFrameSideDataType::*;
        for item in [
            AV_FRAME_DATA_DYNAMIC_HDR_PLUS,
            AV_FRAME_DATA_DOVI_RPU_BUFFER,
            AV_FRAME_DATA_DOVI_METADATA,
            AV_FRAME_DATA_DYNAMIC_HDR_VIVID,
        ] {
            let mut f = Video::empty();
            validate_frame(&f, &params).unwrap();
            unsafe {
                assert!(!av_frame_new_side_data(f.as_mut_ptr(), item, 64).is_null());
            }
            assert!(validate_frame(&f, &params).is_err());
        }
    }

    #[test]
    fn reject_wrong_matrix_and_depth() {
        assert!(tags(
            AVColorTransferCharacteristic::AVCOL_TRC_SMPTE2084,
            AVColorPrimaries::AVCOL_PRI_BT2020,
            AVColorSpace::AVCOL_SPC_BT709
        )
        .is_err());
        for format in [Pixel::YUV420P10LE, Pixel::P010LE] {
            depth(format.into()).unwrap();
        }
        assert!(depth(Pixel::YUV420P.into()).is_err());
    }
}
