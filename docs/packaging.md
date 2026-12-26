# 私有 CI 打包与复核

仅在受信的云端构建目录内执行。先按照 [构建说明](build.md) 或 `bash tools/ci.sh` 构建并完成测试。使用同一提交、同一工作区和刚验证过的二进制。打包器不上传、不签名、不创建 Release，也不下载驱动程序。需要 Python 3.9 以上、Git、Cargo、用于生成测试图的 FFmpeg CLI 和对应系统的依赖检查工具，首次收集完整 Cargo.lock 可能需要联网。请预留至少 2 GiB 临时空间。

```bash
bin=target/release/hdr-lumex-2
case "$(uname -s)" in MINGW*|MSYS*) bin+=.exe ;; esac
python3 tools/package.py "$bin"
(cd out && sha256sum -c SHA256SUMS)  # macOS 可改用 shasum -a 256 -c SHA256SUMS
```

输出目录 `out/` 必须为空或不存在。脚本拒绝已跟踪文件发生变化的工作区，并在 Actions 中检查 GITHUB_SHA。归档项目文件来自 `git archive HEAD`。工作区中的未跟踪文件不会作为项目源码加入。请勿在有未跟踪源码、个人资料或私密路径的工作区构建。脚本会收录 FFmpeg 配置记录，里面可能含构建路径。脚本无法单凭文件名验证二进制与提交的对应关系，因此 CI 应在同一作业中从干净检出依次构建、验证和打包。

## 下载私有测试包

在 GitHub Actions 的 Native builds 中选取成功作业对应的提交。从 Artifacts 下载相应系统与架构的 app 和 source 两份归档。两份共享提交标识、审计记录与校验单。解压外层 ZIP 后将内层 ZIP 放在同一目录，用 SHA256SUMS 核验。Windows 可在 PowerShell 执行 `Get-FileHash *.zip -Algorithm SHA256` 对照。再将 app.zip 解压到单独目录，保留 DLL 和许可目录。Windows 启动 hdr-lumex-2.exe，macOS 和 Linux 运行 hdr-lumex-2。源码包用于重建和许可复核，不是运行时依赖。测试产物保留 5 天，过期可在私有仓库中重新运行同一提交的工作流。仓库转为公开后该上传步骤不再启用。

## 产物和退出状态

- `*-app.zip` 含原生可执行文件、LICENSE、NOTICE、README、媒体库与 ECharts 声明、Rust 包许可清单、可找到的许可文本和审计记录。Linux 仍需系统 libva、libva-drm、图形驱动及窗口系统库。在 X11 下请安装 libxkbcommon-x11-0。macOS 为命令行可执行文件，尚未生成签名的 .app。
- `*-source.zip` 含同一提交源码、Cargo.lock、版本化 vendor 目录、离线 Cargo 配置、媒体库原始压缩包及 `build-record/`。归档文件名包含平台、架构和提交前 12 位。
- `audit.json` 记录完整提交、二进制 SHA-256、工具链、媒体源码摘要及运行库检查结果。`SHA256SUMS` 校验 ZIP 内容。应用 ZIP 会先解压，核对程序摘要，再从独立临时目录运行分析与导出。测试时程序的 PATH 不含开发工具，移除动态库搜索路径覆盖。只有退出码 0 可作为私有测试候选。退出码 2 表示运行依赖检查未通过，仅保留源码包、校验值及审计结果。其他错误应终止后续步骤。
- 所有产物仅供内部核验。补充文本及证据见[依赖核查](licenses.md)。外部分发前检查 `crates_without_notice_files` 中缺少独立许可文件的包，依据锁定版本的上游源码补足适用许可、版权及声明。清单覆盖 Cargo 锁定依赖，包含面向其他平台和构建时使用的包。仍需核对内嵌资源、系统运行库、二进制再分发条件和源码是否完整。请保留两份 ZIP 与审计记录的对应关系。

## 离线重建

校验后将源码包解压到空目录，保留 `.build/` 和 `.cargo/`。预先准备 [平台工具链和系统开发库](build.md)，在解压根目录执行下列命令。生成测试素材仍需要测试专用 FFmpeg CLI。

```bash
export CARGO_NET_OFFLINE=true
unset FFMPEG_ARCHIVE DAV1D_ARCHIVE NV_ARCHIVE
case "$(uname -s)" in
  Linux*) export RUNNER_OS=Linux ;;
  Darwin*) export RUNNER_OS=macOS ;;
  MINGW*|MSYS*) export RUNNER_OS=Windows ;;
esac
cargo metadata --locked --offline --format-version=1 > /dev/null
bash tools/ci.sh
```

构建脚本会复用 `.build/` 中已校验的 FFmpeg 7.1.5 和 dav1d 1.5.1 源码。Windows 和 Linux 还包含 nv-codec-headers 12.1.14.0。自定义原始归档路径时，打包和构建必须设置相同的三个环境变量。源码包使用固定名称保存这些文件。更新媒体库时同步核对打包器和构建脚本中的版本与 SHA-256。需要替换库重新链接时，先解压源码，按需修改并重新压缩，更新构建脚本中的对应摘要，在新目录重新构建并记录修改。

## Windows 和可复现性边界

Windows 作业打包时在 UCRT64 的 PATH 末尾加入检出代码所用的 Git 目录，保留原有编译器和依赖优先级。在 MSYS2 UCRT64 内使用 objdump 递归检查导入表。系统 DLL 由 Windows 提供。仅收集 UCRT64 中经 pacman 确认来源、具有许可文件的已知运行库，记录包版本和 DLL 摘要。缺失、未知、缺许可或意外引入动态 FFmpeg 时，停止生成应用包。出现未覆盖的软件包时，先审核其来源和再分发条件，再更新允许列表。驱动及运行时动态加载项可能不出现在导入表中，仍需在无开发工具的 Windows 环境验证启动、CPU 回退、硬解和导出。随附的非系统 DLL 需要另外核对相应源码与许可要求。

ZIP 使用固定时间戳、权限和排序。比较重复打包时须使用相同的输入、环境、构建记录、Python 和压缩库版本。独立重新编译时，系统 SDK、编译器、构建路径等可能不同。校验值可验证完整性，不能代替签名或证明独立编译的结果相同。
