# HDR Lumex 2

**v0.1.0 审查状态：Windows x64 与 Linux x64 候选包仅在受限的 Draft Release 中供审查；尚未公开下载。macOS 因第三方许可通知和 Apple SDK 衍生绑定边界阻塞，当前不提供 macOS 应用包。**

原生 Rust 桌面 HDR10 视频分析器。将本地视频拖入窗口或按 Ctrl/Cmd + O 打开，查看亮度曲线、色域占比和 APL 分布。支持导出 PNG、可交互的离线 HTML 或 JSON。程序不会上传片源。

![在云端 Linux 用自生成测试片运行的原生界面](docs/evidence/gui.png)

## 使用

按[构建说明](docs/build.md)生成可执行文件后，直接启动 `hdr-lumex-2`。也可以把文件路径作为唯一参数传入。

- 默认 CPU 解码、每秒一个样本，每 2×2 像素取左上角。可切换为逐帧或每两秒，关闭像素子采样可检查每个像素。设置更改后按 **Run again**。分析中可随时按 **Cancel**。
- **Prefer GPU decoding** 尝试平台硬解，失败后从头重试，最后回退 CPU。右上角显示实际解码器。解码后仍在 CPU 转色及统计。
- 按住 Ctrl/Cmd 滚动缩放时间轴，拖动平移。亮度与色域图联动，悬浮查看邻近样本，**Reset view** 复位。APL 是分布图，横轴为百分比。
- **Offline HTML** 内嵌完整样本和 ECharts，浏览器断网可读。**PNG image** 生成 1920×1280 全片摘要。导出请选择新文件名，现有文件不会被覆盖。
- **v3 compatibility** 恢复原版 3840×2160 画布、XYZ 系数和范围映射。默认保留原始画幅，按校正后的算法计算。详细差异见[色彩与统计](docs/color.md)。

### 数据导出

```sh
hdr-lumex-2 --analyze input.mkv --interval 1 --json data.json --html report.html --png summary.png
hdr-lumex-2 --analyze input.mp4 --interval 0 --full --gpu --json all-frames.json
hdr-lumex-2 --analyze input.ts --interval 2 --legacy --json reference.json
```

间隔只接受 0、1、2。省略 `--json` 时将 JSON 写到标准输出。Windows 图形子系统下建议指定输出路径。JSON 和报告记录文件名，不写入源视频内容。

## 输入与边界

读取 MKV、MP4、MOV、TS 视频流，支持 HEVC、H.264、VP9 以及 dav1d 软件解码 AV1。要求 10 位、PQ/ST 2084 与 BT.2020 原色，支持 BT.2020 非恒定亮度矩阵。拒绝 SDR、HLG、已识别的 Dolby Vision、HDR10+ 和其他不支持的动态元数据。矩阵或范围缺失时分别假设 BT.2020 NCL 和有限范围并标注。无法识别解码器未暴露的动态元数据。分辨率或信号范围中途变化时停止。

MaxCLL、MaxFALL、平均值及 APL 来自采样画面。片源内已有黑边计入统计。色域曲线表示互斥的像素占比。时间和像素子采样可能漏掉亮点，需精查时选择逐帧、全像素。

## 实现与验证

`eframe`、`egui_plot` 提供原生界面。Rust 通过 `ffmpeg-next` 及其 FFI 直接调用 FFmpeg 库，用 Rayon 并行分析。产品运行时无需 Electron、Node、WebView、Tauri、ffmpeg 或 ffprobe 命令。JavaScript 仅用于导出的 HTML。构建与测试依赖见[构建说明](docs/build.md)。

[迁移基线](docs/baseline.md) · [阶段验证与限制](docs/verification.md) · [测试包和离线重建](docs/packaging.md) · [许可核查](docs/licenses.md) · [三平台 CI](.github/workflows/native.yml)

## v0.1.0 候选下载

应用包与对应源码包、`audit.json` 和平台专属 `SHA256SUMS` 仅放在[未发布的审查草稿](https://github.com/yhsrzbg/hdr-lumex-2/releases/tag/v0.1.0)中，只有仓库审查者可见。未完成审查前不公开应用下载。macOS 暂不提供候选包，原因和解除条件见[许可核查](docs/licenses.md)。平台测试、打包内容、硬件验证边界见[发行说明](docs/release-notes/v0.1.0.md)。

本项目独立于 [HDR Lumex v3.2.0](https://github.com/yhsrzbg/hdr-lumex/tree/v3.2.0) 开发。采用 [GPL-3.0-or-later](LICENSE)，保留[原作者及上游 MIT 声明](NOTICE)。离线报告使用原版模板及 Apache ECharts，附带 [ECharts 许可证](assets/echarts.LICENSE.txt) 和 [NOTICE](assets/echarts.NOTICE.txt)。分发前请核对对应源码和第三方许可清单。

依赖清单中有 7 个 crate 的 MIT 版权通知仍不完整，Apple SDK 衍生绑定另有再分发审查项。实际厂商 GPU、签名应用和全新系统部署尚未完成实机验收。详见[许可核查](docs/licenses.md)与[验证边界](docs/verification.md)。
