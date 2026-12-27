#!/usr/bin/env bash
# Build from a verified archive in an isolated tree, without installing globally.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
base="$root/.build"
prefix="$base/ffmpeg"
version=7.1.5
sha=de668509caf9e35e3cd162473441fdb29538c6d96ed080292b3cf9e6fc5d558f
archive=${FFMPEG_ARCHIVE:-"$base/ffmpeg-$version.tar.xz"}
mkdir -p "$base"
fetch() {
    local path=$1 digest=$2 url=$3
    if [[ ! -f "$path" ]]; then
        curl -fL --retry 3 "$url" -o "$path.part"
        mv "$path.part" "$path"
    fi
    if command -v sha256sum >/dev/null; then
        echo "$digest  $path" | sha256sum -c -
    else
        echo "$digest  $path" | shasum -a 256 -c -
    fi
}

fetch "$archive" "$sha" "https://ffmpeg.org/releases/ffmpeg-$version.tar.xz"
dav=${DAV1D_ARCHIVE:-"$base/dav1d-1.5.1.tar.xz"}
fetch "$dav" 401813f1f89fa8fd4295805aa5284d9aed9bc7fc1fdbe554af4292f64cbabe21 \
    https://deb.debian.org/debian/pool/main/d/dav1d/dav1d_1.5.1.orig.tar.xz
davsrc=$(mktemp -d "$base/dav1d-src.XXXXXX")
tar -xf "$dav" -C "$davsrc" --strip-components=1
# Normalize C compiler source and debug paths in both static media libraries.
# Rust's own --remap-path-prefix cannot rewrite C object metadata.
c_path_flags="-ffile-prefix-map=$root=/src/hdr-lumex-2 -fdebug-prefix-map=$root=/src/hdr-lumex-2"
if [[ $(uname -s) == MINGW* || $(uname -s) == MSYS* ]]; then
    c_path_flags+=" -ffile-prefix-map=$(cygpath -m "$root")=/src/hdr-lumex-2 -fdebug-prefix-map=$(cygpath -m "$root")=/src/hdr-lumex-2"
fi
export CFLAGS="${CFLAGS:-} $c_path_flags"
meson setup "$davsrc/build" "$davsrc" --prefix="$prefix" --libdir=lib \
    --buildtype=release --default-library=static -Denable_tools=false -Denable_tests=false
ninja -C "$davsrc/build" -j"${JOBS:-2}" install
test -s "$prefix/lib/libdav1d.a"
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
[[ $(pkg-config --modversion dav1d) == 1.5.1 ]]

if [[ $(uname -s) != Darwin* ]]; then
    nv=${NV_ARCHIVE:-"$base/nv-codec-headers-12.1.14.0.tar.xz"}
    fetch "$nv" 0ca1a0c85b149646fa6ce4d600584507fdccf5a23d58e668d8701e89cee0c3fb \
        https://deb.debian.org/debian/pool/main/n/nv-codec-headers/nv-codec-headers_12.1.14.0.orig.tar.xz
    nvsrc=$(mktemp -d "$base/nv-src.XXXXXX")
    tar -xf "$nv" -C "$nvsrc" --strip-components=1
    make -C "$nvsrc" PREFIX="$prefix" install
    [[ $(pkg-config --modversion ffnvcodec) == 12.1.14.0 ]]
fi

src=$(mktemp -d "$base/ffmpeg-src.XXXXXX")
tar -xf "$archive" -C "$src" --strip-components=1
cd "$src"
flags=(
    --prefix="$prefix" --disable-autodetect --disable-everything
    --enable-static --disable-shared --enable-pic --disable-debug
    --disable-doc --disable-programs --disable-network --disable-avdevice
    --disable-avfilter --disable-swresample --disable-postproc
    --enable-avformat --enable-avcodec --enable-avutil --enable-swscale
    --enable-protocol=file --enable-demuxer=matroska,mov,mpegts
    --enable-parser=av1,h264,hevc,vp9
    --enable-bsf=extract_extradata,h264_mp4toannexb,hevc_mp4toannexb,vp9_superframe_split,av1_frame_split
    --enable-libdav1d --enable-decoder=libdav1d,av1,hevc,h264,vp9
)
case $(uname -s) in
    Linux*) accel=(vaapi nvdec); flags+=(--enable-vaapi --enable-ffnvcodec --enable-cuda --enable-nvdec) ;;
    Darwin*) accel=(videotoolbox); flags+=(--enable-videotoolbox) ;;
    MINGW*|MSYS*)
        # 7.1 builds dxva2_hevc.o under D3D11VA, including the D3D11VA2 entry.
        accel=(d3d11va d3d11va2 nvdec)
        flags+=(--disable-iconv --enable-d3d11va --enable-ffnvcodec --enable-cuda
            --enable-nvdec --enable-libvpl --enable-decoder=h264_qsv,hevc_qsv,vp9_qsv,av1_qsv)
        ;;
    *) echo "Unsupported platform" >&2; exit 1 ;;
esac
for api in "${accel[@]}"; do
    for codec in h264 hevc vp9 av1; do
        # FFmpeg 7.1 has no AV1 VideoToolbox hwaccel.
        if [[ $api == videotoolbox && $codec == av1 ]]; then continue; fi
        flags+=("--enable-hwaccel=${codec}_${api}")
    done
done
./configure "${flags[@]}"
# FFmpeg embeds FFMPEG_CONFIGURATION and data directories in libavutil. Keep
# the actual install prefix in config.mak for make install, but normalize the
# prefix strings in config.h before compiling so binaries carry no runner path.
python3 - "$prefix" <<'PY'
from pathlib import Path
import sys

prefix = sys.argv[1]
values = {prefix, prefix.replace("\\", "/"), prefix.replace("/", "\\")}
if sys.platform == "win32":
    import subprocess
    for option in ("-m", "-u"):
        values.add(subprocess.check_output(["cygpath", option, prefix], text=True).strip())
values.add(str(Path.cwd().parent.parent))
values.add(str(Path.cwd().parent.parent).replace("\\", "/"))
if sys.platform == "win32":
    for option in ("-m", "-u"):
        values.add(subprocess.check_output(["cygpath", option, str(Path.cwd().parent.parent)], text=True).strip())
for value in sorted(values, key=len, reverse=True):
    if value:
        path = Path("config.h")
        path.write_bytes(path.read_bytes().replace(value.encode(), b"<FFMPEG_BUILD_PREFIX>"))
PY
for api in "${accel[@]}"; do
    grep -iq "^#define CONFIG_HEVC_${api}_HWACCEL 1$" config_components.h || { echo "Missing HEVC $api" >&2; exit 1; }
done
case $(uname -s) in
    Linux*) grep -q '^#define HAVE_VAAPI_DRM 1$' config.h ;;
    MINGW*|MSYS*) grep -q '^#define CONFIG_HEVC_QSV_DECODER 1$' config_components.h ;;
esac
grep -q '^#define CONFIG_NETWORK 0$' config.h
if grep -E '^#define CONFIG_.*_(ENCODER|MUXER|INDEV|OUTDEV) 1$' config_components.h; then
    echo "Unexpected output or device component" >&2
    exit 1
fi
make -j"${JOBS:-2}"
make install
mkdir -p "$prefix/share/ffmpeg-build"
cp COPYING* LICENSE.md config.h config_components.h ffbuild/config.mak "$prefix/share/ffmpeg-build/"
cp "$davsrc/COPYING" "$prefix/share/ffmpeg-build/dav1d-COPYING"
