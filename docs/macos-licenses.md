# macOS ARM64 的许可与打包边界

[原版 v0.1.0](https://github.com/yhsrzbg/hdr-lumex-2/tree/479aff254b74b2ae9a29f4d08296d82f0c602571) 的 macOS 依赖中，有五项无法确认完整的 MIT 署名，另有 Apple SDK 生成绑定的再分发问题。因此不使用该版本的 macOS 构建物，也不分发收录这些 crate 的离线源码包。仓库中的项目源文件、Cargo.lock 及许可证据与打包的第三方源码有不同的分发范围。

macOS 候选改用项目自编的 [AppKit 窗口与文件面板](../src/mac_host.m)，经项目自己的 C 接口连接 Rust 和 egui_glow。判断候选是否避开上述问题，要看实际选择的源码与链接结果。以下记录用于工程审核，不是法律意见或发布批准。

## 原版的五项核对

每行链接分别指向 crates.io 原始压缩包和包内 `.cargo_vcs_info.json` 指定的上游版本。重新获取的五份压缩包的 SHA-256 均与 [v0.1.0 Cargo.lock](https://github.com/yhsrzbg/hdr-lumex-2/blob/479aff254b74b2ae9a29f4d08296d82f0c602571/Cargo.lock) 及 [许可记录](../legal/coverage.json) 相符。五份 `Cargo.toml.orig` 都只声明 MIT。

| 原始包 | 对应上游与核对的文件数 | SHA-256 |
| --- | --- | --- |
| [dispatch 0.2.0](https://static.crates.io/crates/dispatch/dispatch-0.2.0.crate) | [9](https://github.com/SSheldon/rust-dispatch/tree/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748) | `bd0c93bb4b0c6d9b77f4435b0ae98c24d17f1c45b2ff844c6151a07256ca923b` |
| [block2 0.6.2](https://static.crates.io/crates/block2/block2-0.6.2.crate) | [14](https://github.com/madsmtm/objc2/tree/b4167b582b2f75f9a1be75495c41b765344fd03c/crates/block2) | `cdeb9d870516001442e364c5220d3574d2da8dc765554b4a617230d33fa58ef5` |
| [objc2 0.6.5](https://static.crates.io/crates/objc2/objc2-0.6.5.crate) | [117](https://github.com/madsmtm/objc2/tree/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/crates/objc2) | `08849bbd4767dfae9457696856ae1c84fe4e0281bbe4a7abff2d0e06fb7981f8` |
| [objc2-encode 4.1.0](https://static.crates.io/crates/objc2-encode/objc2-encode-4.1.0.crate) | [9](https://github.com/madsmtm/objc2/tree/8d214f5477365ffcbcbb7de058c86ed9a518efb7/crates/objc2-encode) | `ef25abbcd74fb2609453eb695bd2f860d389e457f67dc17cafc8b8cbc89d0c33` |
| [objc2-foundation 0.3.2](https://static.crates.io/crates/objc2-foundation/objc2-foundation-0.3.2.crate) | [65](https://github.com/madsmtm/objc2/tree/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/framework-crates/objc2-foundation) + [171](https://github.com/madsmtm/objc2-generated/tree/4c2d6fb86d17ed4b4b7e68e80994788b60521987/Foundation) | `e3e0adef53c21f888deb4fa59fc59f7eb17404926ee8a6f59f5df0fd7f9f3272` |

以 Git blob 标识比对全部 385 个文件。排除包中的规范化 Cargo.toml、Cargo.lock 和 .cargo_vcs_info.json，将 Cargo.toml.orig 对应仓库中的 Cargo.toml。Foundation 的 `src/generated` 是指向 [generated 子模块](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/.gitmodules) 的符号链接，沿该版本锁定的子模块比对，171 个文件均匹配。包中实际包括这些生成的 Rust 源文件。`copying.rs` 实现对象复制，`NSMetadataItemCopyrightKey` 是元数据字段名，两者都不是版权声明。

- **dispatch** 的[清单](../legal/texts/dispatch-0.2.0-manifest.txt)和上游仓库没有提供适用于该版本的完整通知。[问题 #18](https://github.com/SSheldon/rust-dispatch/issues/18) 虽已关闭，其中没有给出可采用的版权正文。不能借用同作者其他项目的署名。
- **其余四项**的上游版本都使用[同一说明](../legal/texts/objc2-LICENSE.md.txt)，Git blob 为 `540ae4c81adb5f64a9f61e222b688880da24300e`。该说明链接 MIT，未提供这四个版本的完整版权通知。另行比对的 [Steven Sheldon 原文](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt)与 [Mads Marquart 原文](https://github.com/madsmtm/objc2/blob/ee9a7ada2131f5944b8750428e265c15632f2a19/LICENSE-MIT.txt)均与仓库留存文本逐字节相同。维护者[确认按各版清单授权](https://github.com/madsmtm/objc2/issues/826#issuecomment-6103078978)，但[没有确认署名充分](https://github.com/madsmtm/objc2/issues/826#issuecomment-6107377999)。该讨论问的是 objc2 0.6.4，实际锁定的 0.6.5 另查过[与补入正文的提交分叉的历史](https://github.com/madsmtm/objc2/compare/ee9a7ada2131f5944b8750428e265c15632f2a19...d7d2fa23ceaa5e6096c923b081040e5d81b3b9df)。不能仅按发布日期推定已包括该正文。

[MIT 条件](https://opensource.org/license/mit)要求在副本或实质部分中保留版权与许可通知。没有将模板、作者字段或历史材料认定为这五项的完整通知。即使某个绑定提供 Apache-2.0 等其他选项，还要单独核查 [objc2 上游指出的 SDK 来源问题](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md#apple-sdks)。

## Apple 条款的适用范围

核对的是 Apple 官网 [Xcode and Apple SDKs Agreement](https://www.apple.com/legal/sla/docs/xcode.pdf)，文末标识 EA2002、06/08/2026，PDF SHA-256 为 `5e6bd16bcba3dd591bde1c57f7c6f19f08a194c84cdc54485c4660f90e2a26ec`。网址内容可能更新。构建和发布方还须按实际安装的 Xcode 及其适用协议复核，记录 Xcode 与 SDK 版本，不能仅从网站文件推断运行环境已接受哪一版。

- 第 1 节和第 2.2.A(i)–(ii) 节列明 SDK 的范围以及在符合条件的 Apple 品牌计算机上使用开发工具与 macOS SDK 进行开发测试的条件。使用者自行取得工具链和必要的授权。构建机须满足这些条件。
- 第 2.4 节允许符合协议的 macOS 应用和库在 App Store 外分发，无需因此另订协议。App Store 分发另有要求。第 2.6 节区分 Apple 软件和开发者应用的所有权。
- 第 2.5、2.7 节限制 Apple 软件本身的复制、再分发和衍生作品，另有明示授权、适用法律及相应开源组件或示例代码条款等例外。没有据此推断所有 API 声明都受限，也没有找到明确覆盖上述整套生成绑定的再分发许可。候选不打包该绑定。
- 第 2.11.F 节要求遵守开源许可，并避免使 Apple 非开源部分承担相应义务。[GPLv3 第 1、6 节](https://www.gnu.org/licenses/gpl-3.0.html)规定对应源码、系统库及目标代码分发条件。仅依赖目标系统正常提供的系统库和开发者另行取得的通用构建工具。随应用静态链接的第三方组件须提供匹配源码和构建脚本。

## 候选复核步骤

在完整仓库缓存依赖后，按 [CI](../tools/ci.sh) 的 macOS 功能组合核查两个集合。

```sh
cargo tree --locked --offline --target aarch64-apple-darwin \
  --no-default-features --features apple-gui --edges normal,build,dev
cargo metadata --locked --offline --format-version 1 --filter-platform aarch64-apple-darwin \
  --no-default-features --features apple-gui
```

本次锁文件下，按名称与版本去重并扣除项目本身，构建和测试图有 80 项，解析图有 82 项，后者额外包含 aho-corasick 1.1.5 和 zlib-rs 0.6.10。两者均不包含 eframe、winit、rfd、dispatch、block2、objc2 及其框架绑定。扫描这 82 份 crate 的文件名与内容，未发现 SDK 目录、框架包、动态库、.tbd 或 objc2 header-translator 标记。这项筛查不替代最终 ZIP 核验。锁文件、索引和历史许可材料仍可列出其他目标的包名。

1. 检查对应源码 ZIP 的实际 `.crate` 集合及校验值、应用中的许可清单和空缓存离线重建结果。保留项目 LICENSE、NOTICE、[第三方许可](licenses.md)、FFmpeg 7.1.5、dav1d 1.5.1 的匹配源码及[构建配置](../tools/build-ffmpeg.sh)。不得收录 Apple SDK、头文件副本、链接桩、系统框架、Xcode 工具或构建输出目录中的临时绑定。ffmpeg-sys-next 在构建环境中为 FFmpeg 接口运行 bindgen。
2. [链接配置](../build.rs)使用系统 Cocoa、OpenGL 和 VideoToolbox 等框架。以实际 Mach-O 的 `otool -L` 复核，只接受系统公开框架及系统库，排除第三方动态媒体库、私有框架及构建机路径。FFmpeg 从只含静态归档的前缀链接，避免 ffmpeg-sys-next 的 static 功能硬编码旧版 QTKit。
3. 用 `file` 和 `otool -l` 检查 arm64 与最低系统版本。用 `codesign -dv --verbose=4` 和 `codesign --verify --strict` 区分临时签名与 Developer ID 签名，另行确认[公证](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)和 [Gatekeeper](https://support.apple.com/102445) 下载后启动表现。临时签名不证明开发者身份。CI 成功不能证明已公证、隔离下载后可直接打开或在用户设备上完成了 VideoToolbox 硬解。FFmpeg 7.1.5 此配置的 AV1 走软件解码。
