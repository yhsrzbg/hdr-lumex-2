# v3.2.0 迁移基线

只读审计版本 [3863d987](https://github.com/yhsrzbg/hdr-lumex/tree/3863d9879f822a3bf79dc026e094ae9db7343acb)。原项目 package.json 依赖 ffmpeg-static ^5.3.0 和 @derhuerst/ffprobe-static ^5.3.0，不据此推断平台二进制版本。对照用原版 analyze() 传入 Debian FFmpeg/ffprobe 7.1.5，新程序选用同版本库。

* src/video-probe.js 读首视频流 PQ、BT.2020 和 Dolby 标签，首帧 side data 拒绝动态 HDR。未检查位深和后续帧。
* src/analyze.js 与 decode.js 默认软件解码、1 秒、像素步长 2。每帧模式按序号除帧率计时。间隔模式 fps=1 或 0.5 后居中补黑到 3840×2160，不缩放。输出 gbrp10le，原管道每帧 49,766,400 字节。固定画布使小画面平均值变低，超出画布会失败。
* src/color-science.js 先按 1023 归一化并应用 ST 2084，线性 Y × 10000 为 nits。低于 1 nit 和黑边算入 Rec.709，其余按 xy 三角形分为 709、P3 独有、2020 独有。原 XYZ 的 Z 行红系数 0.049461 存疑，保留兼容行为并单独验证修正。
* assets/chart-renderer.js 将每个样本的峰值、均值分别取最大和算术平均。APL 取每帧平均亮度反 PQ × 100，以 1% 分箱，统计均值及中位数。均为画面估计值，不等同于片源元数据。
* bench/analyze-bench.js 分探测、纯解码、转换、管道、完整分析、工作线程及单帧微基准。bench/production-bench.js 固定两条仓库未附的 Sony 视频，默认 GPU、1 秒、子采样。改用自生成片源对比生产入口，记录参数及误差。测试工具与产品运行时分离。
