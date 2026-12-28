# 构建、测试与打包复核

v0.1.2 统一三平台发行。使用 verify_packages 在三平台解包验证应用并以空 Cargo 缓存重建对应源码。仅在匹配的草稿和审查分支上启用 upload_review_candidates。macOS 使用 [AppKit 和 apple-gui](macos.md)，请参阅[许可核查](macos-licenses.md)。下述历史平台限制针对 v0.1.0。

v0.1.0 公开分发候选仅考虑 Windows x64 与 Linux x64。macOS 因五项未解决的 MIT notice 和 Apple SDK 衍生绑定边界阻塞，不能打包为公开候选。v0.1.0 的 Windows/Linux 应用、对应源码、审计记录和 SHA256 已在 [Release](https://github.com/yhsrzbg/hdr-lumex-2/releases/tag/v0.1.0) 公开。新一轮构建的应用 ZIP、对应源码 ZIP、审计记录与 SHA256 应先放入 Draft Release 审查，通过后再发布。先按照 [构建说明](build.md) 或 `bash tools/ci.sh` 构建并完成测试。使用同一提交、同一工作区和刚验证过的二进制。打包器不签名、不发布 Release，也不下载驱动程序。需要 Python 3.11 以上、Git、Cargo、用于生成测试图的 FFmpeg CLI 和对应系统的依赖检查工具。请预留至少 2 GiB 临时空间。

```bash
bin=target/release/hdr-lumex-2
case "$(uname -s)" in MINGW*|MSYS*) bin+=.exe ;; esac
python3 tools/package.py "$bin"
(cd out && sha256sum -c SHA256SUMS)  # macOS 可改用 shasum -a 256 -c SHA256SUMS
```

输出目录 `out/` 必须为空或不存在。脚本拒绝已跟踪文件发生变化的工作区，并在 Actions 中检查 GITHUB_SHA。归档项目文件来自 `git archive HEAD`。工作区中的未跟踪文件不会作为项目源码加入。请勿在有未跟踪源码、个人资料或私密路径的工作区构建。脚本会收录 FFmpeg 配置记录，里面可能含构建路径。脚本无法单凭文件名验证二进制与提交的对应关系，因此 CI 应在同一作业中从干净检出依次构建、验证和打包。

## v0.1.0 审查候选包

公开仓库的常规 CI 只构建和测试，不上传 Actions artifacts。经授权手动触发候选 workflow 时，Linux/Windows app 和匹配 source ZIP 通过 GitHub Release Assets API 上传到现有 Draft Release；脚本必须验证 Release 仍为 draft，且 `target_commitish` 与实际打包提交完全相同。上传的候选不是公开下载。每个平台的源码包只包含 `cargo metadata --filter-platform` 解析图及 build/test 闭包需要的 `.crate` 源码，Cargo 本地索引仍留有锁定记录以验证解析结果；空缓存离线解析图必须与构建机一致。Windows 源码还包含 libvpl、GCC 和 winpthreads 对应的 MSYS2 源码包、签名与构建记录。

## 产物和退出状态

- `*-app.zip` 含原生可执行文件、LICENSE、NOTICE、README、媒体库与 ECharts 声明、Rust 包许可清单、可找到的许可文本和审计记录。Linux 仍需系统 libva、libva-drm、图形驱动及窗口系统库。在 X11 下请安装 libxkbcommon-x11-0。macOS 为命令行可执行文件，尚未生成签名的 .app。
- `*-source.zip` 含同一提交源码、Cargo.lock、目标 Cargo 依赖和离线索引、媒体库源归档及 `build-record/`。FFmpeg 配置记录和嵌入配置中的本机构建前缀统一替换为 `<FFMPEG_BUILD_PREFIX>`，Rust 将源码与 Cargo 缓存路径映射到稳定虚拟目录；运行器映射的系统依赖前缀归一为 `/usr`，避免 runner 临时路径进入二进制或源码包。构建脚本会在解压位置重新配置。归档文件名包含平台、架构和提交前 12 位。
- `audit.json` 记录完整提交、二进制 SHA-256、工具链、媒体源码摘要及运行库检查结果。`SHA256SUMS` 校验 ZIP 内容。应用 ZIP 会先解压，核对程序摘要，再从独立临时目录运行分析与导出。测试时程序的 PATH 不含开发工具，移除动态库搜索路径覆盖。只有退出码 0 可作为私有测试候选。退出码 2 表示运行依赖检查未通过，仅保留源码包、校验值及审计结果。其他错误应终止后续步骤。
- 新生成的候选产物在审核和正式发布前仅供内部核验。补充文本及证据见[依赖核查](licenses.md)。审计清单只含当前目标依赖。`resolution-only` 表示锁文件解析需要此 crate，当前目标编译图未直接使用。仍需核对内嵌资源、系统运行库、二进制再分发条件和源码是否完整。请保留两份 ZIP 与审计记录的对应关系。

## 离线重建

校验后将源码包解压到空目录。预先准备 [平台工具链和系统开发库](build.md)，在解压根目录执行下列命令。生成测试素材仍需要测试专用 FFmpeg CLI。Cargo 会读取 `.cargo/config.toml` 中的本地 crate registry，不从网络下载 Rust crate。

```bash
export CARGO_NET_OFFLINE=true
unset FFMPEG_ARCHIVE DAV1D_ARCHIVE NV_ARCHIVE
case "$(uname -s)" in
  Linux*) export RUNNER_OS=Linux ;;
  Darwin*) export RUNNER_OS=macOS ;;
  MINGW*|MSYS*) export RUNNER_OS=Windows ;;
esac
bash tools/ci.sh
```

已在 Linux 空目录中对源码 ZIP 完成全程离线重建。Cargo 使用包内完整 crate registry，397 个锁定依赖无需联网；从包内 FFmpeg 7.1.5、dav1d 1.5.1 和 nv-codec-headers 源码重建后，16 项单元测试、1 项 C ABI 测试、视频入口、精度、编解码和 HDR10+ 拒绝检查通过。Windows 和 macOS 的 CI 通过，不代表这两个平台的源码 ZIP 已分别完成空缓存离线重建。需要替换库重新链接时，先解压源码，按需修改并重新压缩，更新构建脚本中的对应摘要，在新目录重新构建并记录修改。

## Windows 和可复现性边界

Windows 作业打包时在 UCRT64 的 PATH 末尾加入检出代码所用的 Git 目录，保留原有编译器和依赖优先级。在 MSYS2 UCRT64 内使用 objdump 递归检查导入表。系统 DLL 由 Windows 提供。仅收集 UCRT64 中经 pacman 确认来源、具有许可文件的已知运行库，记录包版本和 DLL 摘要。缺失、未知、缺许可或意外引入动态 FFmpeg 时，停止生成应用包。出现未覆盖的软件包时，先审核其来源和再分发条件，再更新允许列表。驱动及运行时动态加载项可能不出现在导入表中，仍需在无开发工具的 Windows 环境验证启动、CPU 回退、硬解和导出。随附的非系统 DLL 需要另外核对相应源码与许可要求。

ZIP 使用固定时间戳、权限和排序。比较重复打包时须使用相同的输入、环境、构建记录、Python 和压缩库版本。独立重新编译时，系统 SDK、编译器、构建路径等可能不同。校验值可验证完整性，不能代替签名或证明独立编译的结果相同。
