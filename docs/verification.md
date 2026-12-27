# HDR Lumex 2 云端阶段验证

## 阶段一 · 对照条件

首次核验版本为 [v3.2.0](https://github.com/yhsrzbg/hdr-lumex/tree/3863d9879f822a3bf79dc026e094ae9db7343acb)。[审计记录](baseline.md)说明原版的转换、采样和统计口径。云端 Debian 13 x86-64，CPU 配额约 2 核。原版调用 Node v24.22.3 和 Debian FFmpeg/ffprobe 7.1.5，新版用 Rust 优化构建及自行裁剪的 FFmpeg 7.1.5。固定测试码流由 FFmpeg testsrc2 生成，3840×2160、HEVC Main 10、PQ、BT.2020 NCL、有限范围，4 fps、4 秒，共 16 帧。色块经过 PQ 标记用于数值回归，不能代表电影亮度或实际长片吞吐量。

原版阶段基准 由原 bench/analyze-bench.js 运行。通过仅用于测试的 NODE_PATH 模块为两个二进制路径返回系统 ffmpeg 与 ffprobe，不改原仓库。参数为 4 秒、1 秒间隔、2×2 子采样、3 次单帧计算、1 或 2 个工作线程。探测 98 ms，纯解码 764 ms，含转换 1165 ms，原始管道 1198 ms，同步完整管道 3864 ms，双工作线程 2856 ms。单帧处理平均 446 ms。各阶段独立计时，耗时不可相加。

## 阶段二 · 生产入口复测

从独立的原版只读检出目录加载原始 analyze()，通过参数传入基准二进制路径。新版走与 GUI 相同的 analyze()，使用可执行文件的 --analyze 入口。各进程从启动到 JSON 输出结束计时，不含图形初始化及报告导出。三轮轮换运行顺序，CPU、1 秒、像素步长 2，每轮 4 个样本。记录三组各自的逐样本最大绝对差，相同模式的多次输出必须一致。

| 计算口径 | 中位秒数 | MaxCLL / nit | MaxFALL / nit | 709 / P3 独有 / 2020 独有平均占比 |
|---|---:|---:|---:|---|
| 原版 v3.2.0 | 3.571 | 9407.300 | 4844.074 | 1.67% / 16.70% / 81.63% |
| Rust 兼容 | 0.954 | 9407.300 | 4844.074 | 1.67% / 16.70% / 81.63% |
| Rust 默认 | 0.812 | 9407.302 | 4882.629 | 1.70% / 0.21% / 98.09% |

[最终三轮原始数据](evidence/final.json)来自提交 `5ac9211`。兼容模式相对原版约 3.74 倍，默认模式约 4.40 倍。[修复界面缩放前的一组重复实验](evidence/compare.json)分别用时 3.561、0.972 和 0.931 秒，说明短片计时会波动。默认模式校正了有限范围和 XYZ 矩阵，这段人工高饱和度色块中约 16 个百分点的样本从 P3 独有移至 P3 之外。两种口径不能混作同一指标。

兼容模式与原版逐样本核对结果如下。峰值、时间和三档色域占比差值均为 0，帧均亮度最大绝对误差如下。

| 对照 | 样本数 | 最大误差 / nit |
|---|---:|---:|
| [逐帧](evidence/every-frame.json) | 16 | 4.97×10⁻⁸ |
| [1 秒](evidence/final.json) | 4 | 2.48×10⁻⁸ |
| [2 秒](evidence/two-seconds.json) | 2 | 1.44×10⁻⁸ |
| [322×182 H.264 补边，1 秒](evidence/padding.json) | 4 | 1.59×10⁻⁹ |

补边用例来自 smoke.py 中的 10 位 H.264 测试图。除 4K 一秒采样外，其他对照各运行一次，仅作数值核验。

复现方式如下。需要带 libx265 的 FFmpeg、ffprobe、Python 3 和 Node，均仅供测试。

```sh
python3 tools/compare.py target/release/hdr-lumex-2 ../hdr-lumex-v3 --runs 3
python3 tools/compare.py target/release/hdr-lumex-2 ../hdr-lumex-v3 --interval 0 --runs 1
python3 tools/compare.py target/release/hdr-lumex-2 ../hdr-lumex-v3 --interval 2 --runs 1
```

可传 `--input` 重用已生成的合成基准片。默认生成器在编码后重新写入 HEVC VUI，防止编码器忽略 PQ 标记。不同编码器版本的文件哈希可能不同。同一轮对照使用同一文件。

## 阶段三 · 图形与正确性

- [Linux 静态构建测试日志](evidence/linux-test.txt) 包含严格 Clippy、16 项 Rust 测试、实际程序导出与拒绝用例、灰阶和时间戳测试。日志中主动触发的报错是拒绝用例。运行 `tools/smoke.py`、`tools/precision.py` 和 `tools/codecs.py`，每个脚本的唯一参数为可执行文件路径。
- 在云端 Xvfb 与软件 OpenGL 下启动[实际 eframe 窗口](evidence/gui.png)，用自生成信号输入测试逐秒采样、[两图同步放大与悬浮读数](evidence/zoom.png)、Reset view。另用循环 4K 视频点击 Cancel，显示 Analysis cancelled，恢复控件。未逐项操作三平台原生文件选择器和系统拖放。
- 原生 PNG 按 1920×1280 输出，解码检查了尺寸、图表颜色和文件名元数据。位图字体只绘制基本 ASCII，非 ASCII 文件名保存在 iTXt 中。HTML 报告在云端 Chromium 禁网环境用内存加载原文件内容，能渲染画布、切换缩放、复位并下载 PNG，无脚本错误。云端浏览器策略拦截 file://，未验证双击打开。
- 覆盖 MKV、MP4、MOV、TS，验证 SDR、HLG、错误原色、8 位输入被拒绝。视频流和数据包检查 Dolby 标签及附加数据，所有解码帧在采样前检查 HDR10+、Dolby Vision、HDR Vivid。动态元数据验证使用构造的帧附加数据，没有实测商业 Dolby Vision 或 HDR10+ 码流。
- 每帧取解码器的最佳时间戳，基准为首帧，缺失或倒退时用帧时长补足并标记。间隔采样按时间除以间隔再四舍五入，每个输出点选取对应的最后一个输入帧，模拟 fps 滤镜。超短片至少返回一个样本。兼容模式每帧时间沿用序号和平均帧率。HEVC、VP9、AV1 的可变帧率测试均得到 0、0.25、0.5、1、1.25、1.5、1.75 秒，完整保留测试中刻意制造的缺帧间隔。
- 逐帧平均与峰值、PQ 查表、SIMD 检查、色域矩阵及有限范围修正详见[色彩说明](color.md)。浮点累加按行分组，兼容模式也可能与旧版有舍入差异。

## 阶段四 · 构建与限制

- Linux 优化版可执行文件 19,993,712 字节，gzip -9 测量 7,836,401 字节。仅作压缩实验，未制作发行包。[旧版发行页](https://github.com/yhsrzbg/hdr-lumex/releases/tag/v3.2.0) 的 Linux AppImage 为 177,522,412 字节，Windows EXE 为 113,194,860 字节，macOS DMG 为 146,896,601 字节。文件格式和运行库打包范围有别，不据此计算发行包缩减比例。Windows 下载包 15–30 MB 仍是目标。
- ldd 未引入动态 FFmpeg 或 dav1d。仍需系统 libva、libva-drm、libdrm、标准 C 运行库及桌面图形环境。在 PATH 不含任何可执行程序时逐帧分析 HEVC 成功。构建仅保留 file 输入、三种解封装器、目标视频解码器和必要的解析器、比特流过滤器。没有 CLI、音频解码器、编码器、网络、输出封装、设备、avfilter。
- 本次云端 FFmpeg 与 dav1d 构建曾并行运行，配置时使用同版 dav1d 头文件；脚本随后改为先构建 dav1d，再构建 FFmpeg。后续跨平台 CI 通过数值修正、ABI、打包与导出检查。内部 CI 运行记录未迁入本源代码仓库。
- 本机缺少硬解设备。指定 GPU 时尝试 VAAPI 与 CUDA，失败后重新打开并使用 CPU，结果与默认 CPU 完全一致。Windows D3D11VA、QSV、NVDEC，macOS VideoToolbox，Linux VAAPI、NVDEC 均需对应硬件复验。云端构建通过也无法说明硬解运行正确。尚未做长片压力、各厂商驱动的色彩一致性、签名及全新系统部署验证。

## 阶段五 · Clang 23 和绑定修复

原 Windows 作业 在 UCRT64 使用 Clang 23.1.8。生成的 AVHWAccel、AVFormatContext 等七种 Rust 类型只有 1 字节，生成代码中的布局断言触发 E0080。Clang 22 起的前向声明行为与旧版 bindgen 不兼容。上游 [rust-bindgen #3278](https://github.com/rust-lang/rust-bindgen/pull/3278) 解析声明时优先取定义，[0.72.1 变更记录](https://github.com/rust-lang/rust-bindgen/blob/v0.72.1/CHANGELOG.md) 列出了该修复。

在 Linux 用同一份裁剪后的 FFmpeg 7.1.5 头文件、Rust 工具链与 libclang 23.1.9 做受控实验。最小 Cargo 工程只依赖 ffmpeg-sys-next，关闭默认功能，启用 avformat、avcodec、swscale、static，设置 FFMPEG_DIR、LIBCLANG_PATH 和对应 Clang 头文件目录，执行 cargo check。下表第二行只用于对照，在临时副本里改依赖，不随项目分发。

| ffmpeg-sys-next | bindgen | 结果 |
|---|---|---|
| 7.1.3 | 0.70.1 | 同样七类 E0080，另有 Linux 的 _IO_FILE。AVFormatContext 仅有 _address 字节 |
| 7.1.3 | 只改构建依赖为 0.72.1 | 编译通过，出现完整字段 |
| 8.1.0 | 0.72.1 | 编译通过，出现完整字段 |

该历史修复提交采用第三组。C 库仍为 7.1.5。Windows 校验 Rust 与 GCC 的目标架构，并让 libclang 使用 UCRT64 头文件。保留所有 bindgen 断言，另用[原生 C 探针](../tests/abi.c)独立测量，再[逐行比较 Rust 结果](../tests/abi.rs)。每平台都比较 16 个字段的偏移和所属类型的大小、对齐，允许不同平台的 C ABI 合法差异。

[Linux 复验](evidence/bindings-linux.txt) 通过 16 项单元测试、1 项 ABI 集成测试、合成片分析和导出。AVHWAccel 为 24 字节，AVFormatContext 为 472 字节。优化版 19,994,864 字节，PATH 不含可执行程序时也能逐帧分析 4K HEVC。同一二进制通过了[原生窗口拖放、取消与联动测试](gui-smoke.md)。[同一合成片三轮复测](evidence/bindings-compare.json)中，原版、兼容和默认模式的中位用时为 3.412、0.901、0.764 秒，输入哈希、样本数、各项统计及最大绝对误差与阶段二一秒采样记录完全相同。

## 阶段六 · 实际码流、打包和离线重建

- 两组 74,844 字节无损测试码流通过回读，BT.2020 NCL 色块结果正确；CPU 回退对照一致。解压后的应用在不含开发工具路径的环境中通过分析与导出测试。
- [动态元数据测试](../tools/dynamic.py)生成 8 帧 HEVC Main 10。先验证无动态元数据的对照组可以分析，再只为末帧加入 ST 2094-40 注册 SEI。ffprobe 在下标 7 检出 HDR10+。虽然两秒间隔只采样下标 3，程序仍识别并拒绝带动态元数据的码流。在 Linux 的 CPU 和请求 GPU 后回退 CPU 两条路径上均未写出结果。未使用商业片源。
- [长时间轴测试](../tools/long.py)在解压的 Linux 应用上完成。循环 1 秒合成片至 2 小时，96×54，H.264，24 fps。核对全部 172,800 个时间戳、每个重复周期的平均亮度、直方图总数和三份导出。[实测结果](evidence/long-linux.json)记录分析和写出耗时 39.671 秒，进程观测峰值内存 125,392 KiB。同期还有编译任务。该用例检验时间轴与存储规模，不能外推 4K 长片性能。
- Linux 源码 ZIP 已在空目录中完整离线重建。包内包含 397 个锁定 Rust 依赖的本地 registry，以及经摘要校验的 FFmpeg 7.1.5、dav1d 和 nv-codec-headers 源码。独立重建通过 16 项单元测试、1 项 C ABI 测试、视频入口、精度、编解码及 HDR10+ 拒绝测试。重建二进制与打包二进制摘要不同，但同一合成 4K HEVC 的逐帧 JSON 字节一致。详细步骤见[打包和离线重建说明](packaging.md)。
- 依赖文本和字体见[许可核查](licenses.md)。7 个 crate 的 MIT 版权通知仍不完整，另有 Apple SDK 衍生绑定审查项。Windows 附带 DLL 的源码和许可材料已纳入私有打包核验。真实厂商 GPU、签名应用和全新系统部署仍未完整验收，应用包尚未批准公开分发。

## 阶段七 · 跨平台集成

集成测试中，Ubuntu 通过后续的链接修复验证；Windows 七项 FFI 布局错误消失。链接时 GNU ld 报 dav1d 找不到 __mingw_vfprintf。Rust 的链接命令使用 -nodefaultlibs，并在 libdav1d.a 之前已扫描 MinGW 支持库。[修复](../build.rs)在归档后重新分组扫描 MinGW 和 UCRT64 依赖。

macOS 首次灰阶失败中，512 码值测得 94.809442 nit。运行器的测试工具使用 Homebrew FFmpeg 9.1，程序使用自行编译的 7.1.5。再次运行对旧测试片做原始像素回读，输入 (512,512,512) 变成了 (514,511,511)，0 码值的中性色度也变成 (511,511)。测试生成器改为先禁止自动转换并无损编码，再单独用 h264_metadata 写入范围与 VUI。两组码流回读全部字节一致，512 恢复至 92.69847 nit。没有调整分析算法或放宽误差阈值。

同一台 Apple Silicon 运行器的 H.264 和 HEVC 两个片段成功使用 VideoToolbox 输出硬件帧，下载后测得峰值、平均亮度、三档色域占比与 CPU 的最大绝对差均为零。这些结果证明 FFmpeg 设备接口及帧回传在该环境可运行，未独立测量物理硬解单元占用或解码速度。

Ubuntu 新增的桌面检查发现运行器缺少 libxkbcommon-x11.so.0。xkbcommon-dl 在创建 X11 窗口时加载此库，所以单独检查 ldd 或命令行入口无法发现缺项。已将 libxkbcommon-x11-0 加入运行器和构建说明。
