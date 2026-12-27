# HDR Lumex 2 · macOS Apple Silicon · 0.1.1-macos.1

解压后将 HDR Lumex 2.app 拖到“应用程序”。启动后按 ⌘O 选取本地 HDR10 视频，或将文件拖入窗口。分析和导出沿用 Rust 与 egui 界面。应用使用系统 AppKit 和 OpenGL 3.2，支持 Apple Silicon，不含 Intel 二进制。OpenGL 已被 Apple 标记为弃用，未来系统兼容性有待验证。

程序仅作 ad hoc 完整性签名。没有 Developer ID 签名和 Apple 公证。Gatekeeper 可能阻止从互联网下载的副本启动。请先核对来源和校验值，参阅 [Apple 安全说明](https://support.apple.com/102445)。组织策略要求已公证应用时请勿安装此候选。最低系统版本取自 Mach-O 的 minos 字段，见 audit.json；仅在 CI 记录的系统版本做过运行验证。

在解压目录可运行以下命令。

```sh
codesign --verify --deep --strict "HDR Lumex 2.app"
"HDR Lumex 2.app/Contents/MacOS/hdr-lumex-2" --help
```

应用包中 Contents/Resources 保留 GPL、NOTICE、依赖和字体许可。对应源码 ZIP 按相同提交提供脚本、Cargo 依赖、FFmpeg 和 dav1d 源码。Xcode 和系统框架须自行从 Apple 获得。使用 Xcode、Rust、Python 3.11+、Meson、Ninja、pkgconf 和测试用 FFmpeg，在解压源码根目录执行：

```sh
RUNNER_OS=macOS CARGO_NET_OFFLINE=true bash tools/ci.sh
```

从 Git 检出构建也使用上述命令，首次构建移除 CARGO_NET_OFFLINE。打包时在同一干净检出运行 `cargo fetch --locked` 和 `python3 tools/package.py target/release/hdr-lumex-2`。目标使用 `--no-default-features --features apple-gui`。不要在仅含目标依赖的离线包上执行全平台 fetch。修改源码后可用相同过程编译与重新链接。

本版本沿用 v0.1.0 的色彩、采样、解码和导出代码。macOS 原生窗口经项目自写接口调用系统框架。硬解可尝试 VideoToolbox，失败回退 CPU，AV1 使用软件解码。厂商硬件、下载隔离状态、真实用户拖放和文件面板交互不在自动测试覆盖范围内。

## 应用图标

打包器用 macOS 自带的 sips 和 iconutil 从 assets/icon.png 生成 AppIcon.icns，最大尺寸沿用 512 像素原图。Info.plist 和 Dock 使用同一文件。打包时在签名前写入图标，并检查解压后资源的签名摘要。原图来源见 [NOTICE](../NOTICE)。运行未打包的命令行程序时没有应用包资源。
