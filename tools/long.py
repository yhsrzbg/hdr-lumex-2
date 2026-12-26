"""Optional two-hour timeline test. Small frames isolate sample storage and export."""
import json
from pathlib import Path
import platform
import subprocess as sp
import sys
import tempfile
import time


def exercise(app, root):
    seed = root / "second.mp4"
    movie = root / "two hours.mp4"
    sp.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i",
            "testsrc2=size=96x54:rate=24:duration=1,format=yuv420p10le",
            "-c:v", "libx264", "-threads", "2", "-preset", "ultrafast",
            "-color_range", "tv", "-colorspace", "bt2020nc", "-color_primaries",
            "bt2020", "-color_trc", "smpte2084", "-x264-params",
            "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc", seed], check=True)
    sp.run(["ffmpeg", "-v", "error", "-stream_loop", "7199", "-i", seed,
            "-c", "copy", movie], check=True)
    outputs = [root / ("report." + ext) for ext in ("json", "html", "png")]
    args = [app, "--analyze", movie, "--interval", "0"]
    for out in outputs:
        args.extend(["--" + out.suffix[1:], out])
    start = time.monotonic()
    process = sp.Popen(args)
    peak = 0
    try:
        while process.poll() is None:
            if sys.platform == "linux":
                try:
                    for line in Path(f"/proc/{process.pid}/status").read_text().splitlines():
                        if line.startswith("VmHWM:"):
                            peak = max(peak, int(line.split()[1]))
                except FileNotFoundError:
                    pass
            time.sleep(.05)
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait()
    assert process.returncode == 0, process.returncode
    elapsed = time.monotonic() - start
    report = json.loads(outputs[0].read_bytes())
    rows = report["results"]
    assert len(rows) == 7200 * 24 and report["totalDuration"] == 7200
    assert sum(report["stats"]["histogram"]) == len(rows)
    assert all(abs(s["time"] - i / 24) < 1e-8 for i, s in enumerate(rows))
    assert all(row["avg"] == rows[i % 24]["avg"] for i, row in enumerate(rows))
    assert all(f.stat().st_size > 1000 for f in outputs)
    print(json.dumps({"os": platform.system(), "arch": platform.machine(),
                      "samples": len(rows), "duration_s": report["totalDuration"],
                      "decoder": report["decoder"], "ffmpeg": report["ffmpeg"],
                      "size": report["dimensions"], "elapsed_s": round(elapsed, 3),
                      "peak_rss_kib_observed": peak or None,
                      "bytes": {p.name: p.stat().st_size for p in [movie, *outputs]}}, indent=2))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        exercise(Path(sys.argv[1]).resolve(), Path(temp))
