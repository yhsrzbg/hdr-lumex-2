# 依赖和内嵌字体许可核查

本页下表和五项 macOS 缺口对应 v0.1.0。0.1.1-macos.1 的 [独立许可核查](macos-licenses.md) 和 [打包说明](macos.md) 记录了替代方案。新 macOS 普通依赖的补充证据为 8 项 verified、1 项 covered、0 项 partial。coverage.json 的 targets 反映当前依赖图，原版证据保留。

原版清单针对 `ffmpeg-next` 和 `ffmpeg-sys-next` 8.1.0、FFmpeg 7.1.5 的构建。保留仓库根目录 LICENSE、NOTICE、ECharts 随附文本以及构建脚本收集的原生库许可。应用包还应包含 [legal](../legal/) 中的覆盖清单与补充文本。

## 核查范围和结果

Cargo.lock 共锁定 397 个外部 crate。原文件名规则识别出 59 个缺项，复核后增至 62 个。两个版本的 objc2-foundation 所含 `src/copying.rs` 是 Rust 源码，wgpu-hal 24.0.4 的两份 LICENSE 文件仅含相对路径。已为这三项补查各自的上游提交。其余 335 项仅经过文件存在性筛查，未逐一审核内容。

| Cargo 普通依赖范围 | 对应版本原文 verified | 声明及标准正文 covered | 版权待核实 partial |
| --- | ---: | ---: | ---: |
| x86_64 Linux | 10 | 1 | 0 |
| Apple Silicon macOS | 15 | 5 | 5 |
| x86_64 Windows GNU | 12 | 1 | 0 |
| 三个目标去重 | 17 | 5 | 5 |
| 全部补查项，含其他目标和构建依赖 | 48 | 7 | 7 |

按 `cargo tree --locked --offline --edges normal --target <triple>` 遍历默认功能。实际分发范围须另查各平台的应用包和源码包清单，普通依赖图无法反映构建依赖或链接器优化。保留所有目标的证据，方便复查。上表只说明许可材料覆盖情况，任何一列都不代表法律意见或发布批准。

## 如何复查

在**完整仓库**根目录运行 `cargo fetch --locked` 缓存全部目标，再用 Python 3.11 或更新版运行 `python3 legal/check.py`。该脚本需要全部依赖，单平台源码包不适用。脚本离线复核 Cargo.lock、元数据、版本与源目录、文本摘要、Git blob 标识、四份字体及三平台依赖图。不一致即失败，已知的 partial 会单独列出。通过检查表示现有记录一致。

[coverage.json](../legal/coverage.json) 的 `crates` 按名称和版本索引。`files` 列出声明或正文，`reference_only` 列出仅供参考的材料。`texts` 记录 SHA-256、上游固定提交 URL 和 Git blob 标识，或 crate 文件及引用行号。相同字节的文本共享一份副本。可按 URL 取回上游文本复核，离线检查不重新查询远端。

## 版本原文与标准正文

- `verified` 只表示核对并保留了对应版本的许可正文，双许可项目至少有一个完整选项。例如 [egui 和 eframe 0.31.1](https://github.com/emilk/egui/tree/1669e52a7ccfc3489c1b0999b9ed48894a0b3887)、[egui_plot 0.32.1](https://github.com/emilk/egui_plot/tree/46b496cd40248cd7fd62420a95ffdb2b4ec7795c) 和 [wgpu-hal 24.0.4](https://github.com/gfx-rs/wgpu/tree/993fc39b07e8a4418a15043265298d7bc016d059) 均保留了仓库根目录的 MIT 和 Apache-2.0 文件。gpu-alloc 和 gpu-descriptor 系列的 Apache 文件只有简短声明，使用其完整 MIT 选项。
- 两个 winapi 导入库 0.4.0 缺少 .cargo_vcs_info.json。此前逐一比对[上游提交 9497609](https://github.com/retep998/winapi-rs/tree/9497609ef44cc9bcd16cd2411c0ee6ccaf5483aa) 对应架构目录，x86_64 的 1,419 个文件和 i686 的 1,390 个文件全部匹配。排除 Cargo 生成的 .cargo-ok 和 Cargo.toml，将 Cargo.toml.orig 对应上游 Cargo.toml。保留原始许可及两个源文件的版权头。离线检查不重复这次远端比对。运行时 DLL 需单独审核。
- `covered` 表示对应版本明确声明了选用的许可证，另附 [SPDX License List 3.29.0](https://github.com/spdx/license-list-data/tree/31ba1a50e5397e00a304dbadc76531740e89ee48/text) 的未修改正文。`selected_license` 与 `standard_text` 给出选项和文件。正文来自 SPDX，未标为该 crate 随附文件。
- 所有目标的 [ffmpeg-sys-next 8.1.0 清单](../legal/texts/ffmpeg-sys-next-8.1.0-manifest.txt) 声明 WTFPL，随附 [WTFPL v2](../legal/texts/SPDX-WTFPL.txt)。Sam Hocevar 的署名属于许可证文本。ffmpeg-next 自带的文件单独保留供比对。hexf-parse 0.2.1 同样保留 [清单](../legal/texts/hexf-parse-0.2.1-manifest.txt) 和 [CC0-1.0](../legal/texts/SPDX-CC0-1.0.txt)。
- dispatch2 0.3.1 及 objc2-app-kit、objc2-core-foundation、objc2-core-graphics、objc2-io-surface 0.3.2 的清单和[上游说明](../legal/texts/objc2-LICENSE.md.txt) 允许 Zlib、Apache-2.0、MIT 三选一。这五项选用 [Apache-2.0](../legal/texts/SPDX-Apache-2.0.txt)，另保留上游后续补充的三种文本。此选择不适用于仅声明 MIT 的 crate。

## 待核实的版权和 SDK 边界

`partial` 七项均已找到对应版本的 MIT 声明。仍需核实应随这些版本分发的完整版权与许可通知。[SPDX MIT 模板](../legal/texts/SPDX-MIT.txt) 保留原占位符，仅供比对。没有依据作者字段补写版权人或年份。

- macOS 普通依赖 [dispatch 0.2.0](../legal/texts/dispatch-0.2.0-manifest.txt) 的[原始提交](https://github.com/SSheldon/rust-dispatch/tree/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748) 未找到独立正文。[上游问题 #18](https://github.com/SSheldon/rust-dispatch/issues/18) 记录了这个缺口。
- macOS 另有 block2 0.6.2、objc2 0.6.5、objc2-encode 4.1.0 和 objc2-foundation 0.3.2 仅声明 MIT。保留[早期 Steven Sheldon 署名原文](../legal/texts/objc2-LICENSE.txt.txt)和[后续补入的 Mads Marquart 署名文本](https://github.com/madsmtm/objc2/commit/ee9a7ada2131f5944b8750428e265c15632f2a19)。维护者[确认旧版按各自的 license 字段授权](https://github.com/madsmtm/objc2/issues/826#issuecomment-6103078978)，[未确认后附版权信息是否完整](https://github.com/madsmtm/objc2/issues/826#issuecomment-6107377999)。两份材料均仅作历史参考。
- 其他目标的 [block 0.1.6](https://github.com/SSheldon/rust-block/tree/47178790cfc9d4a8b092051d8b413b78bd31254a) 四个发布文件全部匹配版本标签。[malloc_buf 0.0.6 标签](https://github.com/SSheldon/malloc_buf/tree/a7811e5f4c6f9685dd57ad9bfe34e9bf6b0ba4f9) 的清单少一条排除 .gitignore 的配置，两个发布文件均匹配[紧随标签的提交](https://github.com/SSheldon/malloc_buf/commit/230861bf873ec72a644ae5a1b39fdf0b3a1ce654)。离线检查逐文件核对已记录的 Git blob。保留 [malloc_buf 后补的 2020 年许可](../legal/texts/malloc_buf-later-LICENSE.txt)，尚不能确认它覆盖 2015 年的发布包。
- **独立的 macOS 审查项**。objc2 [上游说明的 Apple SDKs 一节](../legal/texts/objc2-LICENSE.md.txt) 明确提出 SDK 衍生绑定的再分发问题。发布前须按实际使用的 Xcode 版本和 [Apple 条款](https://www.apple.com/legal/sla/docs/xcode.pdf) 核对生成的绑定、源码包及链接边界。此项涉及不同版本和许可选项，不能由 Rust 许可正文推定。

## 四个随程序嵌入的字体

epaint_default_fonts 0.31.1 通过 include_bytes! 引入下列字体。随包文本来自该 crate 的 fonts 目录。清单中 `fonts` 的字体文件摘要、版本与版权来自 TTF 文件及其 name 表。打包时需一同保留版权记录与许可文本。

| 字体 | 版权和附带文本 |
| --- | --- |
| Hack-Regular | Copyright (c) 2018 Source Foundry Authors / Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved. [原文含 MIT、Bitstream Vera 条款和 DejaVu 声明](../legal/texts/font-Hack-Regular.txt) |
| NotoEmoji-Regular | Copyright 2013 Google Inc. All Rights Reserved. [SIL OFL 1.1](../legal/texts/font-OFL.txt) |
| Ubuntu-Light | Copyright 2011 Canonical Ltd. Licensed under the Ubuntu Font Licence 1.0. [UFL 1.0](../legal/texts/font-UFL.txt) |
| emoji-icon-font | 字体未提供 name ID 0。附带 [MIT 文本](../legal/texts/font-emoji-icon-font-mit-license.txt) 标明 Copyright (c) 2014 John Slegers。 |

Windows GNU 与 Linux x86_64 的普通依赖图均不含这七项 `partial` crate。Windows/Linux 源码候选包只应收录该目标的解析图及构建/测试闭包，并通过包内空缓存离线重建核验；不能附带其他平台的 crate 源码。目标专属归档仍需携带该平台实际链接组件的完整对应源码和许可材料。

Apple Silicon macOS 有五项 `partial` 普通依赖，并且 Apple SDK 衍生绑定是否可再分发尚未得到可依据的许可结论。**在补齐五项实际版本的完整 notice、并澄清 Apple SDK 条款边界前，macOS 应用与源码包均不进入公开分发候选。**构建或 CI 通过不解除许可阻塞。Windows/Linux 仍需逐包检查实际运行库、匹配源代码、`audit.json`、notice 和 SHA256 后才能考虑发布。


## v0.1.0 Windows/Linux 发行补充（2026-12-27）

两个平台的应用、完整对应源码及校验文件已在 [v0.1.0 Release](https://github.com/yhsrzbg/hdr-lumex-2/releases/tag/v0.1.0) 公开。最终针对 Linux 260 个、Windows 183 个原标记 file-present 的目标 crate 做了随包许可正文的非空、声明匹配和必要版权行自动检查，未发现此扫描范围内的阻塞项。原来补查的 verified/covered 条目保留。四个 ZIP 与审核记录的 SHA-256 通过独立匿名下载复核；目标源码 crate 归档均与 Cargo.lock 匹配。macOS 边界不变，仍不发布 macOS 预编译包。该核查不构成法律意见。
