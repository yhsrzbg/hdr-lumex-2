// FFMPEG_DIR bypasses pkg-config in ffmpeg-sys-next, so include the extra
// dependencies of our archive-only build at the end of the link command.
use std::{env, path::PathBuf, process::Command};

fn windows_icon() {
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let resource = out.join(if msvc { "icon.res" } else { "icon.o" });
    let status = if msvc {
        Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&resource)
            .arg("assets/icon.rc")
            .status()
    } else {
        Command::new(env::var_os("WINDRES").unwrap_or_else(|| "windres".into()))
            .args(["-i", "assets/icon.rc", "-O", "coff", "-o"])
            .arg(&resource)
            .status()
    };
    assert!(
        status
            .expect("Install windres or the Windows SDK resource compiler")
            .success(),
        "Windows icon compilation failed"
    );
    println!(
        "cargo:rustc-link-arg-bin=hdr-lumex-2={}",
        resource.display()
    );
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        windows_icon();
    }
    #[cfg(target_os = "macos")]
    if env::var_os("CARGO_FEATURE_APPLE_GUI").is_some() {
        println!("cargo:rerun-if-changed=src/mac_host.m");
        cc::Build::new()
            .file("src/mac_host.m")
            .flag("-fobjc-arc")
            .compile("mac_host");
        println!("cargo:rustc-link-lib=objc");
        for framework in ["Cocoa", "OpenGL"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    println!("cargo:rerun-if-env-changed=FFMPEG_DIR");
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
    let Some(prefix) = env::var_os("FFMPEG_DIR") else {
        return;
    };
    let lib = PathBuf::from(prefix).join("lib");
    let dav1d = lib.join("libdav1d.a");
    if !dav1d.exists() {
        return;
    }
    println!("cargo:rerun-if-changed={}", lib.display());
    println!("cargo:rustc-link-arg={}", dav1d.display());
    match env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "linux" => {
            let paths = Command::new("pkg-config")
                .args(["--libs-only-L", "libva-drm", "libva"])
                .output()
                .expect("Install pkg-config");
            assert!(paths.status.success(), "Install libva-dev");
            for path in String::from_utf8(paths.stdout).unwrap().split_whitespace() {
                println!("cargo:rustc-link-arg={path}");
            }
            for name in ["va-drm", "va", "atomic", "m", "dl", "pthread"] {
                println!("cargo:rustc-link-arg=-l{name}");
            }
        }
        "windows" => {
            // Rust uses -nodefaultlibs and places its CRT archives before
            // our late libdav1d.a argument. Rescan the UCRT64 support
            // libraries here for dav1d's __mingw_vfprintf and its callees.
            println!("cargo:rustc-link-arg=-Wl,--start-group");
            for name in ["mingwex", "mingw32", "gcc", "ucrt", "kernel32"] {
                println!("cargo:rustc-link-arg=-l{name}");
            }
            println!("cargo:rustc-link-arg=-Wl,--end-group");
            for name in [
                "vpl", "ole32", "gdi32", "uuid", "dxgi", "d3d11", "bcrypt", "user32", "shell32",
                "ws2_32", "secur32", "advapi32",
            ] {
                println!("cargo:rustc-link-arg=-l{name}");
            }
        }
        "macos" => {
            for name in [
                "CoreFoundation",
                "CoreMedia",
                "CoreVideo",
                "CoreServices",
                "QuartzCore",
                "VideoToolbox",
            ] {
                println!("cargo:rustc-link-lib=framework={name}");
            }
            println!("cargo:rustc-link-lib=iconv");
        }
        _ => (),
    }
}
