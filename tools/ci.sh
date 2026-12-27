#!/usr/bin/env bash
set -euo pipefail
rustc -vV
if [[ $RUNNER_OS == macOS ]]; then
  cargo tree --locked --no-default-features --features apple-gui -i bindgen
else
  cargo tree --locked -i bindgen
fi
export CC=${CC:-cc}
if [[ $RUNNER_OS == Windows ]]; then
  export CC=gcc
  rustc -vV | grep -q 'host: x86_64-pc-windows-gnu'
  gcc -dumpmachine | grep -q 'x86_64-w64-mingw32'
  clang --version
  export LIBCLANG_PATH="$(cygpath -m /ucrt64/bin)"
  export BINDGEN_EXTRA_CLANG_ARGS="--target=x86_64-w64-windows-gnu -isystem $(cygpath -m /ucrt64/include)"
fi
"$CC" --version
if [[ ${MEDIA_CACHE_HIT:-false} != true ]]; then
  bash tools/build-ffmpeg.sh
fi
export FFMPEG_DIR="$PWD/.build/ffmpeg"
ffmpeg_pkgconfig="$FFMPEG_DIR/lib/pkgconfig"
opts=(--release --locked --features static-ffmpeg)
bin=target/release/hdr-lumex-2
case "$RUNNER_OS" in
  Windows)
    export FFMPEG_DIR="$(cygpath -m "$FFMPEG_DIR")"
    ffmpeg_pkgconfig="$(cygpath -u "$FFMPEG_DIR")/lib/pkgconfig"
    bin+=.exe ;;
  macOS)
    # Avoid ffmpeg-sys-next 8.1.0's obsolete QTKit framework.
    # Apple ld resolves -lav* from our archive-only prefix.
    opts=(--release --locked --no-default-features --features apple-gui)
    export LIBCLANG_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib" ;;
esac
# ffmpeg-sys-next consults pkg-config during linking. Put the prefix built
# from our pinned source archives first so the app cannot silently link the
# runner's distro FFmpeg instead of the audited local build.
export PKG_CONFIG_PATH="$ffmpeg_pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
pkg-config --modversion libavcodec
rust_source_root="$PWD"
rust_cargo_home="${CARGO_HOME:-$HOME/.cargo}"
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$rust_source_root=/src/hdr-lumex-2 --remap-path-prefix=$rust_cargo_home=/cargo"
native_path_flags="-ffile-prefix-map=$rust_source_root=/src/hdr-lumex-2 -ffile-prefix-map=$rust_cargo_home=/cargo -fdebug-prefix-map=$rust_source_root=/src/hdr-lumex-2 -fdebug-prefix-map=$rust_cargo_home=/cargo"
if [[ $RUNNER_OS == Windows ]]; then
  rust_source_win=$(cygpath -m "$rust_source_root")
  rust_cargo_win=$(cygpath -m "$rust_cargo_home")
  export RUSTFLAGS="$RUSTFLAGS --remap-path-prefix=$rust_source_win=/src/hdr-lumex-2 --remap-path-prefix=$rust_cargo_win=/cargo"
  native_path_flags="$native_path_flags -ffile-prefix-map=$rust_source_win=/src/hdr-lumex-2 -ffile-prefix-map=$rust_cargo_win=/cargo -fdebug-prefix-map=$rust_source_win=/src/hdr-lumex-2 -fdebug-prefix-map=$rust_cargo_win=/cargo"
fi
# cc/cc-rs build scripts used by Rust dependencies need their own path maps.
export CFLAGS="${CFLAGS:-} $native_path_flags"
export CXXFLAGS="${CXXFLAGS:-} $native_path_flags"
cargo build "${opts[@]}"
cargo test "${opts[@]}" -- --nocapture
wc -c "$bin"
case "$RUNNER_OS" in
  Windows) objdump -p "$bin" | grep 'DLL Name' > target/imports.txt ;;
  macOS) otool -L "$bin" > target/imports.txt ;;
  Linux) ldd "$bin" > target/imports.txt ;;
esac
cat target/imports.txt
if grep -Ei '(avcodec|avformat|avutil|swscale|dav1d)[-0-9.]*\.(dll|so|dylib)' target/imports.txt; then
  echo 'Unexpected dynamic media dependency' >&2
  exit 1
fi
python3 tools/smoke.py "$bin"
ffmpeg -version | sed -n '1p'
python3 tools/precision.py "$bin" --audit-generator
# The Ubuntu image supplies all three additional test encoders.
if [[ $RUNNER_OS == Linux ]]; then
  python3 tools/codecs.py "$bin"
else
  python3 tools/codecs.py "$bin" --hevc-only
fi
python3 tools/dynamic.py "$bin"

if [[ $RUNNER_OS == macOS ]]; then
  python3 tools/smoke.py "$bin" --isolated
fi
