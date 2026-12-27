# 应用图标

[原始图标](../assets/icon.png) 与 HDR Lumex [引入图标的提交](https://github.com/yhsrzbg/hdr-lumex/commit/3cc176b4972f36f5a76331e5daced47548b2a769) 及 v3.2.0 逐字节一致。Git blob 为 79e2455563af7ba43fc67597c560e330cb5f6879。许可和 SHA-256 见 [NOTICE](../NOTICE)。

Windows 和 Linux 构建直接使用已提交的资源。维护者可用 Python 3.12、Pillow 13.0.0 执行 python3 tools/windows-icons.py 重新生成 ICO 和 128 像素窗口 PNG。Pillow 只用于重新生成资源。Windows UCRT64 由 binutils 的 windres 编译资源，交叉编译可设置 WINDRES。MSVC 路径需在开发者命令行提供 rc.exe。

Windows 外壳读取程序的十种 ICO 尺寸，eframe 用内嵌 PNG 设置大小窗口图标。Linux 的 X11 窗口使用相同 PNG，Wayland 通过应用 ID 和[桌面文件](linux-desktop.md)关联 512 像素原图。CI 的 verify_packages 选项校验两个 ZIP 和实际程序窗口。Windows 测试在临时解压目录使用 Mesa 软件渲染，安装包不带 Mesa。

macOS 的 AppKit 打包分支独立使用同一份原 PNG。后续整合时保留 macOS 专用的应用包和签名流程，在其他系统使用 eframe。
