# 依赖和内嵌字体许可核查

当前清单针对 `ffmpeg-next` 和 `ffmpeg-sys-next` 8.1.0、FFmpeg 7.1.5 的构建。保留仓库根目录 LICENSE、NOTICE、ECharts 随附文本以及构建脚本收集的原生库许可。应用包还应包含 [legal](../legal/) 中的覆盖清单与补充文本。

## 核查范围和结果

按打包器的文件名规则，Cargo.lock 中 397 个外部依赖有 59 个未找到独立许可或声明文件。对这 59 项，46 项已核对原文，11 项仅能确认部分证据，2 项仍无对应原文。其余 338 项仅经过文件存在性检查，未逐一审核内容。

| Cargo 普通依赖范围 | 已核对原文 | 部分证据 | 缺失 |
| --- | ---: | ---: | ---: |
| x86_64 Linux | 10 | 1 | 0 |
| Apple Silicon macOS | 14 | 9 | 0 |
| x86_64 Windows GNU | 12 | 1 | 0 |
| 三个目标去重 | 16 | 9 | 0 |
| 全部缺项，含其他目标和构建依赖 | 46 | 11 | 2 |

以 `cargo tree --locked --offline --edges normal --target <triple>` 遍历默认功能的依赖图。各平台可能共享相同依赖，实际被链接器保留的代码还受功能选择、条件编译和优化影响。未计入桌面普通依赖的项目仍会随完整 vendor 源码分发。

## 来源和复核

在已缓存全部锁定依赖的仓库或已解压的源码包根目录运行 `python3 legal/check.py`，需要 Python 3.11 及 Cargo。脚本离线核对缺项集合、锁定摘要、crate 许可声明、可用的上游提交、补充文本摘要、Git blob 标识、字体及三平台依赖图。出现不匹配时退出失败。核对已记录的缺项通过时仍会输出待审清单。

[coverage.json](../legal/coverage.json) 的 `crates` 按名称和版本索引，`files` 指向相对 legal 目录的材料。`texts` 记录 SHA-256、上游固定提交 URL 和 Git blob 标识，或本地 crate 文件以及引用行号。字节一致的文本共享一份副本，多处来源全部保留。可按 URL 重新取回上游文本并复核摘要。离线检查依赖已记录的上游标识，不重新访问远端。

- `verified` 表示找到、核对并保留了对应版本的许可文本。egui 和 eframe 0.31.1 使用 [egui 仓库的指定提交](https://github.com/emilk/egui/tree/1669e52a7ccfc3489c1b0999b9ed48894a0b3887)，egui_plot 0.32.1 使用[单独仓库的指定提交](https://github.com/emilk/egui_plot/tree/46b496cd40248cd7fd62420a95ffdb2b4ec7795c)。均保留原始 MIT 和 Apache-2.0 文本。
- 两个 winapi 导入库 0.4.0 缺少 .cargo_vcs_info.json。核查时逐一比对[上游提交 9497609](https://github.com/retep998/winapi-rs/tree/9497609ef44cc9bcd16cd2411c0ee6ccaf5483aa) 对应架构目录，x86_64 的 1,419 个文件和 i686 的 1,390 个文件全部匹配。排除 Cargo 生成的 .cargo-ok 和 Cargo.toml，将 Cargo.toml.orig 对应上游 Cargo.toml。保留原始许可及两个源文件的版权头。此比对仅针对导入库 crate，运行时 DLL 需单独审核。
- `partial` 表示仅有声明或上游说明。所有目标使用的 [ffmpeg-sys-next 8.1.0](https://github.com/zmwangx/rust-ffmpeg-sys/tree/6ab3d0d81e50c2c4039824b21829c4300cea24d7) 的 Cargo.toml.orig 声明 WTFPL。该提交根目录和 crate 内未找到独立文本。已保存原始清单，另列同版本 ffmpeg-next 提供的 WTFPL 文本供比对，未把后者当作前者提供的原文。
- macOS 的 dispatch 0.2.0 仅有 MIT 声明。block2 0.6.2、dispatch2 0.3.1、objc2 0.6.5、objc2-encode 4.1.0、objc2-app-kit、objc2-core-foundation 和 objc2-core-graphics 0.3.2 对应的 [上游说明](../legal/texts/objc2-LICENSE.md.txt) 涉及 Apple SDK，并未附齐独立许可原文。另有非桌面普通依赖 objc2-io-surface 0.3.2 同样待核对，以及 hexf-parse 0.2.1 仅有 CC0-1.0 声明。
- `missing` 涵盖 block 0.1.6 和 malloc_buf 0.0.6，两者缺少可核对的提交记录与独立文本。未使用其他库的版权人信息代填。

## 四个随程序嵌入的字体

epaint_default_fonts 0.31.1 通过 include_bytes! 引入下列字体。随包文本来自该 crate 的 fonts 目录。清单中 `fonts` 的字体文件摘要、版本与版权来自 TTF 文件及其 name 表。打包时需一同保留版权记录与许可文本。

| 字体 | 版权和附带文本 |
| --- | --- |
| Hack-Regular | Copyright (c) 2018 Source Foundry Authors / Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved. [原文含 MIT、Bitstream Vera 条款和 DejaVu 声明](../legal/texts/font-Hack-Regular.txt) |
| NotoEmoji-Regular | Copyright 2013 Google Inc. All Rights Reserved. [SIL OFL 1.1](../legal/texts/font-OFL.txt) |
| Ubuntu-Light | Copyright 2011 Canonical Ltd. Licensed under the Ubuntu Font Licence 1.0. [UFL 1.0](../legal/texts/font-UFL.txt) |
| emoji-icon-font | 字体未提供 name ID 0。附带 [MIT 文本](../legal/texts/font-emoji-icon-font-mit-license.txt) 标明 Copyright (c) 2014 John Slegers。 |

上述记录用于私有测试包复核。对外分发前仍应核对未解决项、原生库与驱动边界、第三方资源和完整对应源码。
