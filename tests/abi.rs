//! Cross-check the native C compiler against the actual Rust FFI types.
//! Keep bindgen's own layout tests enabled as an independent first layer.
use ffmpeg_next::ffi::*;
use std::{
    mem::{align_of, offset_of, size_of},
    process::Command,
};

#[test]
fn native_layouts_match_bindings() {
    let executable = std::env::temp_dir().join(format!(
        "lumex-abi-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    let mut cmd = Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()));
    if let Some(dir) = std::env::var_os("FFMPEG_DIR") {
        cmd.arg("-I")
            .arg(std::path::PathBuf::from(dir).join("include"));
    } else {
        let flags = Command::new("pkg-config")
            .args(["--cflags", "libavformat", "libavcodec", "libavutil"])
            .output()
            .unwrap();
        assert!(flags.status.success());
        cmd.args(
            std::str::from_utf8(&flags.stdout)
                .unwrap()
                .split_whitespace(),
        );
    }
    assert!(cmd
        .args(["-std=c11", "tests/abi.c", "-o"])
        .arg(&executable)
        .status()
        .unwrap()
        .success());
    let out = Command::new(&executable).output().unwrap();
    std::fs::remove_file(executable).unwrap();
    assert!(out.status.success());
    let table = String::from_utf8(out.stdout).unwrap();
    println!("C ABI: type.field size alignment offset\n{table}");
    let mut rows = table.lines();
    macro_rules! layout {
        ($t:ident,$field:ident) => {
            assert_eq!(
                rows.next().unwrap(),
                format!(
                    "{}.{} {} {} {}",
                    stringify!($t),
                    stringify!($field),
                    size_of::<$t>(),
                    align_of::<$t>(),
                    offset_of!($t, $field)
                )
            );
        };
    }
    layout!(AVHWAccel, pix_fmt);
    layout!(AVCodecParser, parser_parse);
    layout!(AVFormatContext, interrupt_callback);
    layout!(AVBPrint, size_max);
    layout!(AVOption, flags);
    layout!(AVOptionRanges, nb_components);
    layout!(tm, tm_year);
    layout!(AVCodecContext, get_format);
    layout!(AVCodecContext, hw_device_ctx);
    layout!(AVCodecParameters, coded_side_data);
    layout!(AVFrame, linesize);
    layout!(AVFrame, hw_frames_ctx);
    layout!(AVFrame, duration);
    layout!(AVHWDeviceContext, hwctx);
    layout!(AVHWFramesContext, sw_format);
    layout!(AVPacket, side_data_elems);
    assert!(rows.next().is_none());
}
