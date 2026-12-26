# 从源码构建 HDR Lumex 2

## 编译与验证

在干净的仓库目录执行。准备 Rust stable、Cargo、Python 3、libclang、Bash、C 编译器、GNU Make、Meson、Ninja、pkg-config、curl、tar、xz 和 x86 平台的 NASM。各平台的依赖安装命令见 [CI](../.github/workflows/native.yml)。测试环境另装含测试编码器的完整 FFmpeg，用来生成合成素材。应用本身直接调用库，无须 ffmpeg 或 ffprobe 程序。

- Linux 使用 libva-dev 提供 VAAPI 和 DRM，另需图形开发包。运行环境仍需 libva 与 libva-drm 的动态库。X11 桌面还需 libxkbcommon-x11.so.0（Debian 和 Ubuntu 的 libxkbcommon-x11-0）、X11、Xrandr、Xcursor、Xi 及 OpenGL 驱动。其中部分库由窗口系统在运行时加载，ldd 不会全部列出。无 GPU 驱动时可用 CPU。
- Windows 使用 MSYS2 UCRT64 的 GCC、Rust、Clang 和 libvpl。以下命令在 UCRT64 shell 内执行。部署时根据 `objdump -p` 的结果核对 oneVPL 和 MinGW 运行库等 DLL，验证干净系统能启动后再打包。
- macOS 使用 Xcode 工具链和 VideoToolbox。ffmpeg-sys-next 8.1.0 的 static 功能会强制链接已移除的 QTKit，因此这里用只含静态库的前缀让 Apple 链接器查找归档。CI 以 `otool -L` 检查实际结果。FFmpeg 7.1.5 的此后端不含 AV1 硬解，使用 dav1d 回退。

```bash
bash tools/build-ffmpeg.sh
export FFMPEG_DIR="$PWD/.build/ffmpeg"
opts=(--release --locked --features static-ffmpeg)
bin=target/release/hdr-lumex-2
case "$(uname -s)" in
  Darwin*)
    opts=(--release --locked)
    export LIBCLANG_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib" ;;
  MINGW*|MSYS*)
    export FFMPEG_DIR="$(cygpath -m "$FFMPEG_DIR")"
    export LIBCLANG_PATH="$(cygpath -m /ucrt64/bin)"
    export CC=gcc
    export BINDGEN_EXTRA_CLANG_ARGS="--target=x86_64-w64-windows-gnu -isystem $(cygpath -m /ucrt64/include)"
    bin+=.exe ;;
esac
cargo build "${opts[@]}"
cargo test "${opts[@]}"
python3 tools/smoke.py "$bin"
"$bin"
```

构建脚本默认使用两个任务，可设置 `JOBS`。首次构建下载源码到 `.build/` 并校验 SHA-256。离线构建可通过 `FFMPEG_ARCHIVE`、`DAV1D_ARCHIVE`、`NV_ARCHIVE` 指定同版本压缩包的绝对路径，提前缓存 Cargo 依赖。每次构建使用单独的源码目录，保留配置日志。换用不同的 FFmpeg 前缀、SDK 或配置后请使用新的 `CARGO_TARGET_DIR`，避免复用旧的绑定和归档。CI 固定媒体库源包和 Cargo.lock，系统工具链随运行器更新，尚未保证逐字节复现。

## 裁剪范围

[构建脚本](../tools/build-ffmpeg.sh) 从空组件列表启用 avformat、avcodec、avutil、swscale。仅启用 file 协议，Matroska、MOV（含 MP4）、MPEG-TS 解封装和 H.264、HEVC、VP9、AV1 相关解码、解析及比特流过滤器。未启用音频解码器、编码器、复用器、网络、设备、命令行程序、avfilter 或 swresample。带音轨的容器仍可读取，可能记录缺少音频解码器的警告。Windows 启用 D3D11VA、QSV 和 NVDEC，Linux 启用 VAAPI 和 NVDEC。成功编译不代表实机硬解通过。私有仓库的非 PR 工作流保留 5 天测试产物。Windows 15–30 MB 仅作下载体积目标。

## 分发前检查

保留根目录 LICENSE、NOTICE 中的原作者版权和 MIT 声明。当前构建使用未修改的 [FFmpeg 7.1.5](https://ffmpeg.org/releases/ffmpeg-7.1.5.tar.xz)（LGPL-2.1-or-later）、[dav1d 1.5.1](https://deb.debian.org/debian/pool/main/d/dav1d/dav1d_1.5.1.orig.tar.xz)（BSD-2-Clause），Linux/Windows 还使用 [nv-codec-headers 12.1.14.0](https://deb.debian.org/debian/pool/main/n/nv-codec-headers/nv-codec-headers_12.1.14.0.orig.tar.xz)。脚本把 FFmpeg 和 dav1d 的许可文件及构建配置复制到 `.build/ffmpeg/share/ffmpeg-build/`，NVIDIA 版权声明保留在 `include/ffnvcodec/` 的头文件中。

分发前将这些材料、第三方组件及运行库许可与成品一并整理。给接收者提供与成品匹配的完整对应源码，包括项目、Cargo 依赖（可用 `cargo vendor --locked`）、上述媒体库原始源码和所有补丁、配置、构建与重新链接说明。验证可用修改后的库重新生成程序。若涉及签名或安装限制，先核查安装信息要求。不要只提供上游链接。[私有测试打包](packaging.md)保留待复核记录，尚未生成经审核的发行包。
