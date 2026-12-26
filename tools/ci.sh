#!/usr/bin/env bash
set -euo pipefail
bash tools/build-ffmpeg.sh
export FFMPEG_DIR="$PWD/.build/ffmpeg"
opts=(--release --locked --features static-ffmpeg)
bin=target/release/hdr-lumex-2
case "$RUNNER_OS" in
  Windows)
    export FFMPEG_DIR="$(cygpath -m "$FFMPEG_DIR")"
    export LIBCLANG_PATH="$(cygpath -m /ucrt64/bin)"
    bin+=.exe ;;
  macOS)
    # Avoid ffmpeg-sys-next 7.1.3's obsolete QTKit framework.
    # Apple ld resolves -lav* from our archive-only prefix.
    opts=(--release --locked)
    export LIBCLANG_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib" ;;
esac
cargo build "${opts[@]}"
cargo test "${opts[@]}"
wc -c "$bin"
case "$RUNNER_OS" in
  Windows) objdump -p "$bin" | grep 'DLL Name' > imports.txt ;;
  macOS) otool -L "$bin" > imports.txt ;;
  Linux) ldd "$bin" > imports.txt ;;
esac
cat imports.txt
if grep -Ei '(avcodec|avformat|avutil|swscale|dav1d)[-0-9.]*\.(dll|so|dylib)' imports.txt; then
  echo 'Unexpected dynamic media dependency' >&2
  exit 1
fi
python3 tools/smoke.py "$bin"
python3 tools/precision.py "$bin"
# The Ubuntu image supplies all three additional test encoders.
if [[ $RUNNER_OS == Linux ]]; then
  python3 tools/codecs.py "$bin"
fi
