# Linux 原生窗口冒烟测试

在已构建 GUI 的 Linux 环境运行。脚本创建专用 Xvfb 显示器，关闭 TCP 监听并强制使用 Mesa 软件渲染。应用启动时没有视频路径参数。所有素材在临时目录中生成，退出后随目录清理。

## 复现步骤

准备 libxkbcommon-x11-0、Xvfb、xdotool、Mesa 的 GLX 软件驱动、Tesseract 英文模型、Python 3，以及带 10 位 libx264 的 FFmpeg 命令行工具。只有测试脚本生成视频时才调用 FFmpeg 命令行。以下命令在仓库根目录运行，截图输出路径必须尚不存在。

```sh
work=$(mktemp -d)
python3 -m pip install --target "$work/deps" python-xlib==0.33 Pillow
PYTHONPATH="$work/deps" python3 tools/gui-smoke.py target/release/hdr-lumex-2 "$work/screens"
echo "$work/screens"
```

1. 等待真实窗口映射，检查“Open video”按钮。脚本以文件管理器的身份通过 X11 XDND 5 发送拖入、定位和放下消息，响应应用的选择请求，传输 `text/uri-list`，等待目标确认。
2. 拖入可供取消测试的长视频。确认进度条已有填充，点击 Cancel，等待按钮重新启用，并用 Tesseract 识别“Analysis cancelled.”。
3. 向同一窗口拖入含空格路径的短视频。素材为 640×360、4 fps、24 秒、10 位 H.264，标注 PQ 和 BT.2020。长片由短片循环封装而成。这些合成图案用于验证交互，不作为色彩精度参考。
4. 在亮度图上按住 Ctrl 向上滚动四次。比较亮度图与色域图各自的竖向网格线位置，检查两者同步变化且 APL 直方图区域像素不变。点击 Reset view 后检查两图的网格线回到初始位置。

## 云端实测

Linux x86_64，1200×860 窗口，缩放比例 1，FFmpeg 7.1.5 生成素材，Tesseract 5.5.0、python-xlib 0.33、Pillow 13.0.0。被测可执行文件 SHA-256 为 `e489d162b2784d8373a8b87bd2c2d82a5e29d770ddd631f4152d78aea7f43c98`。

```text
Analysis cancelled.
initial luma/gamut grid columns 25 25
zoom luma/gamut grid columns 50 50
reset luma/gamut grid columns 25 25
PASS: XDND, progress, cancel, re-open, linked zoom, reset
```

截图依次为 `empty.png`、`progress.png`、`cancel.png`、`initial.png`、`zoom.png` 和 `reset.png`。网格列数随滚轮事件时序可能变化，脚本比较两图位置与重置结果。窗口布局、配色或缩放比例变化后需复核测试坐标。

本测试覆盖 X11 拖放协议接收端，不包含手动操作文件管理器、系统选文件对话框、Wayland、Windows、macOS 或 GPU 硬解。
