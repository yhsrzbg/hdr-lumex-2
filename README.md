# HDR Lumex 2

原生 Rust 桌面 HDR10 视频亮度与色域分析器。打开本地视频即可查看亮度曲线、色域占比和 APL 分布，并导出 PNG、离线 HTML 或 JSON 报告。

![在云端 Linux 用自生成测试片运行的原生界面](docs/evidence/gui.png)

## 下载 v0.1.2

- [Windows x64 · 下载 ZIP](https://github.com/yhsrzbg/hdr-lumex-2/releases/download/v0.1.2/hdr-lumex-2-windows-x86_64-v0.1.2-app.zip)
- [Linux x64 · 下载 ZIP](https://github.com/yhsrzbg/hdr-lumex-2/releases/download/v0.1.2/hdr-lumex-2-linux-x86_64-v0.1.2-app.zip)
- [macOS Apple Silicon（仅 ARM64） · 下载 ZIP](https://github.com/yhsrzbg/hdr-lumex-2/releases/download/v0.1.2/hdr-lumex-2-macos-arm64-v0.1.2-app.zip)

[发行说明、对应源码和 SHA-256 校验值](https://github.com/yhsrzbg/hdr-lumex-2/releases/tag/v0.1.2)

请完整解压后启动应用。Windows 请保留同目录的 DLL。Linux 可按[桌面集成说明](docs/linux-desktop.md)安装快捷方式。

Mac 版仅有 ad hoc 签名，未经 Apple 公证。Gatekeeper 可能阻止启动，请勿绕过安全限制。详见 [Apple 安全说明](https://support.apple.com/102445)和 [Mac 使用说明](docs/macos.md)。

## 使用

启动 `hdr-lumex-2`，也可以把视频路径作为唯一参数传入。拖入文件，或按 Ctrl/Cmd + O 选择视频。悬停可查看精确读数，按住 Ctrl 或 ⌘ 滚动缩放，拖动平移，双击重置。程序只读取本地文件，不上传片源。

```sh
hdr-lumex-2 --analyze input.mkv --interval 1 --json data.json --html report.html --png summary.png
hdr-lumex-2 --analyze input.mp4 --interval 0 --full --gpu --json all-frames.json
```

间隔支持每帧、每秒或每两秒采样；像素可按 2×2 子采样或全像素分析。默认使用 CPU，可尝试平台硬解并在失败后回退 CPU。分析过程支持取消。

## 输入与功能

- 支持 MKV、MP4、MOV、TS，视频解码包括 HEVC、H.264、VP9 与 AV1 软件解码。
- 仅接受 10 位、PQ/ST 2084 和 BT.2020 HDR10 输入；拒绝 SDR、HLG 和已识别的不支持动态元数据。
- 显示亮度曲线、色域比例、APL 直方图，以及基于采样画面的 MaxCLL、MaxFALL 等统计。
- 支持交互缩放和多图联动；导出 PNG、可离线打开的 HTML 或 JSON。

采样间隔与像素子采样可能漏掉亮点。需要精查时使用逐帧和全像素模式。色域比例描述视频帧颜色，不代表显示器色域覆盖率。

## 构建与文档

图表使用 egui。Windows 和 Linux 使用 eframe，Mac 使用 AppKit。Rust 通过 FFmpeg 库读取和解码视频；运行应用不需要 Electron、Node.js、WebView、Tauri 或 FFmpeg 命令行程序。构建环境见[构建说明](docs/build.md)。

[使用与验证](docs/verification.md) · [打包说明](docs/packaging.md) · [色彩与统计](docs/color.md) · [许可证](LICENSE) · [上游声明](NOTICE) · [第三方依赖许可](docs/licenses.md)

HDR Lumex 2 独立于 [HDR Lumex v3.2.0](https://github.com/yhsrzbg/hdr-lumex/tree/v3.2.0) 开发。项目采用 GPL-3.0-or-later，并保留上游版权和 MIT 声明。离线 HTML 报告使用 Apache ECharts，许可证和 NOTICE 随仓库及发行包提供。
