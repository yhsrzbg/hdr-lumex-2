# Windows 运行库与对应源码

本清单针对 x86_64 UCRT64。应用包的 `licenses/msys2.json` 和源码包的 `legal/windows/msys2.json` 记录原包、签名文件、DLL、许可文本和构建配方的 SHA-256。包名统一以 `mingw-w64-ucrt-x86_64-` 开头。

| 随附文件 | MSYS2 包与版本 | 许可材料和构建配方 |
| --- | --- | --- |
| libvpl-2.dll | libvpl 2.17.0-1 | Intel MIT LICENSE、third-party-programs.txt 和 [libvpl 配方](https://github.com/msys2/MINGW-packages/blob/6b0a4b9cab8a1dd3c2d8cb9ba9e7b119c272b6b5/mingw-w64-libvpl/PKGBUILD) |
| libgcc_s_seh-1.dll | libgcc 16.2.0-9 | GPLv3、GCC Runtime Library Exception 3.1 和 [GCC 配方](https://github.com/msys2/MINGW-packages/blob/91eb8f956363551843f70ccd5e25dce44b4ebbaf/mingw-w64-gcc/PKGBUILD) |
| libstdc++-6.dll | libstdc++ 16.2.0-9 | 与 libgcc 共用源码和配方，分别保留 COPYING3、COPYING.RUNTIME |
| libwinpthread-1.dll | libwinpthread 14.0.0.r777.g38da246f8-2 | mingw-w64 MIT、Lockless Inc. BSD-3-Clause 合并在 COPYING，附 [winpthreads 配方](https://github.com/msys2/MINGW-packages/blob/466387c9c1ed32a64cf7aff89fef3cac8da0706c/mingw-w64-winpthreads/PKGBUILD) |

在四个官方 DLL 上检查 PE 导入可见，libvpl 依赖 libstdc++ 和 libgcc，两者都需要 libwinpthread。保留 Intel QSV 调度功能需要带齐这条依赖链。驱动和 Windows 系统 DLL 由系统提供。Intel 的第三方声明原在 `ucrt64/share/vpl/licensing/`，随包另存于 libvpl 的许可目录。保留整份声明不表示其中每项都被链接进 DLL。

## 来源和复核

从 MSYS2 官方 [ucrt64](https://repo.msys2.org/mingw/ucrt64/) 和 [sources](https://repo.msys2.org/mingw/sources/) 下载四个二进制包、三个源码包及其同名 `.sig`。四个二进制包的摘要与 UCRT64 包索引匹配。核查时以 [msys2-keyring 1~20261203-1](https://repo.msys2.org/msys/x86_64/msys2-keyring-1~20261203-1-any.pkg.tar.zst) 的公钥验证，七次 GnuPG VALIDSIG 均为 `5F944B027F7FE2091985AA2EFA11531AA0AA7F57`。发布前已另行从 [MSYS2 官方 keyring 文档](https://www.msys2.org/dev/keyring/) 与 GitHub keyring 仓库确认这一指纹是 lazka 的当前 packager key；独立下载四个二进制包、三个源码包和签名，验证七个档案及其签名的 SHA-256 与 GPG VALIDSIG。四个 DLL 和许可文本、.BUILDINFO 与对应源码 PKGBUILD 的摘要也重新核对一致。此项验证不等同于独立重编或签名应用。再次核验时可在可信的 MSYS2 环境中运行 `pacman-key --verify <包文件>.sig <包文件>`。

每个二进制包的 `.BUILDINFO` 所载 pkgbuild_sha256sum 均与对应源码包的 PKGBUILD 以及上表链接的配方相同。三个版本的配方仓库根目录 [LICENSE](https://github.com/msys2/MINGW-packages/blob/91eb8f956363551843f70ccd5e25dce44b4ebbaf/LICENSE) 字节相同，按原文保留为 `MINGW-packages-LICENSE.txt`。各源码及补丁仍适用各自条款。

- GCC 包含 GCC 16.2.0 原始 tar.xz、其签名、18 份补丁和构建材料。内层源码归档 SHA-256 为 `e6738e29597f733270731aa90600f37ffdc045079dfc27ec7e8192cc81085c3e`，与配方相符。两份运行库的 COPYING3 和 COPYING.RUNTIME 与原始源码一致。完整源码保留原文档和 GFDL 条款。
- libvpl 包含 2.17.0 源码及三份补丁。内层源码归档 SHA-256 为 `4de3e2faf1e8307fb282e4a43f443191810f6a6b0a484fffa7995ba1c814c6ec`，与配方相符。LICENSE 与 third-party-programs.txt 均已对照源码。
- winpthreads 包含上游 mingw-w64 的 Git 镜像。配方锁定 `38da246f8b5ba7bf4a8c7f01fca63febd2de53a1`，已核对该提交下 winpthreads 的 COPYING。

## 打包与重建

Windows 打包器按锁定摘要检查包和分离签名文件，核对应用 DLL、pacman 所有者和版本、随包文本及配方。此步骤使用已验证的固定摘要，不在每次构建时重新建立 GPG 信任。环境变量 `MSYS2_RUNTIME_ARCHIVES` 可指向包含七个包及其签名文件的本机缓存目录，使用 UCRT64 原生 Python 能识别的路径。版本或摘要漂移时停止打包，需先重做上述核查。

对应源码 ZIP 中的 `.build/msys2/` 含三份完整的 `.src.tar.zst` 和分离签名，三个归档合计 184,736,533 字节。另列各 PKGBUILD 供阅读。`build-record/msys2/<包名>/` 保存 .PKGINFO 和 .BUILDINFO，包括工具链和构建时安装的软件版本。重建某一包时在独立的 MSYS2 UCRT64 工作目录中用 `tar -xf <包名及版本>.src.tar.zst` 解开完整归档，进入其含 PKGBUILD 的目录，核对配方和依赖，再运行 `makepkg-mingw -s`。应使用与 .BUILDINFO 匹配的工具链，滚动镜像未必保留旧依赖。未从源重编这些 DLL 或验证字节级可复现。

对外提供应用下载时应同时提供匹配提交的对应源码，确保同等可得且无额外费用，保留许可、版权、修改记录和构建信息。对 GCC 运行库本身一并提供源码，不依赖运行库例外免除该步骤。短期私有 CI 产物不能充当长期源码下载渠道。本文记录技术核查范围，不代表已完成发行法律审查。
