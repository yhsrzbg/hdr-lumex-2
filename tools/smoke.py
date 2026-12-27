"""Generate local fixtures, then exercise the same native analyzer as the GUI."""
import json
import os
import struct
import subprocess as sp
import sys
import tempfile
from pathlib import Path

app = Path(sys.argv[1]).resolve()
environment = os.environ.copy()
if "--isolated" in sys.argv:
    # Keep the test driver environment intact for fixture generation. For
    # the application, only packaged DLLs and OS system paths may resolve.
    environment["PATH"] = str(Path(os.environ["SystemRoot"]) / "System32") if os.name == "nt" else "/no-cli"
    for key in ("LD_LIBRARY_PATH", "LD_PRELOAD", "DYLD_LIBRARY_PATH", "DYLD_FALLBACK_LIBRARY_PATH"):
        environment.pop(key, None)
    print("Testing extracted app without developer PATH or library overrides", flush=True)
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    # Windows locks the working directory. Only children enter the fixture tree.

    def fixture(dst, transfer="smpte2084", depth=10, primaries="bt2020"):
        pixel = "yuv420p10le" if depth == 10 else "yuv420p"
        opts = f"colorprim={primaries}:transfer={transfer}:colormatrix=bt2020nc"
        sp.run(["ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi", "-i",
                f"testsrc2=size=322x182:rate=4:duration=4,format={pixel}",
                "-c:v", "libx264", "-threads", "2", "-preset", "ultrafast",
                "-color_range", "tv", "-colorspace", "bt2020nc",
                "-color_primaries", primaries, "-color_trc", transfer,
                "-x264-params", opts, dst], cwd=root, check=True)

    def run(src, *args, reject=False):
        out = root / "output.json"
        out.unlink(missing_ok=True)
        r = sp.run([app, "--analyze", src, *args, "--json", out], cwd=root, timeout=60, env=environment)
        if reject:
            assert r.returncode != 0 and not out.exists(), src
            return
        r.check_returncode()
        return json.loads(out.read_text(encoding="utf-8"))

    src = "hdr.mp4"
    fixture(src)
    if sys.platform == "darwin" and "--isolated" in sys.argv:
        if "--launch-services" in sys.argv:
            # Ask Launch Services to send an open-document event, like Finder.
            # No positional video argument goes to the executable.
            bundle = app.parents[2]
            assert bundle.suffix == ".app"
            log = root / "launch.log"
            log.touch()
            sp.run(["/usr/bin/open", "-n", "-W", "--stderr", log, "--env", "HDR_LUMEX_MAC_SMOKE=1",
                    "--env", "PATH=/no-cli", "-a", bundle, root / src], cwd=root,
                   check=True, timeout=50)
            output = log.read_text()
            print("Launch Services open-document test", flush=True)
        else:
            proc = sp.run([app, root / src], cwd=root, timeout=50, text=True, stderr=sp.PIPE,
                          env=dict(environment, HDR_LUMEX_MAC_SMOKE="1"))
            output = proc.stderr
            if proc.returncode:
                print(output, flush=True)
                proc.check_returncode()
        print(output, flush=True)
        markers = ["MAC_DASHBOARD_OK", "MAC_SMOKE_RENDER_OK"]
        if app.parents[2].suffix == ".app":
            markers.append("MAC_APP_ICON_OK")
        for marker in markers:
            if marker not in output:
                raise RuntimeError("Missing GUI verification: " + marker)
    for ext in ("mkv", "mov", "ts"):
        sp.run(["ffmpeg", "-nostdin", "-v", "error", "-i", src, "-c", "copy",
                "remux." + ext], cwd=root, check=True)
        remux = run("remux." + ext)
        assert len(remux["results"]) == 4
        assert remux["results"][0]["time"] == 0

    report = run(src, "--html", "chart.html", "--png", "chart.png")
    assert report["decoder"].startswith("cpu")
    assert report["dimensions"] == [322, 182]
    assert report["range"] == "limited"
    assert [s["time"] for s in report["results"]] == [0, 1, 2, 3]
    for s in report["results"]:
        assert 0 < s["avg"] <= s["peak"] <= 10000.001
        assert abs(sum(s[k] for k in ("r709", "rp3", "r2020")) - 1) < 1e-10
    assert sum(report["stats"]["histogram"]) == 4
    assert report["stats"]["max_fall"] == max(s["avg"] for s in report["results"])
    html = (root / "chart.html").read_text(encoding="utf-8")
    assert "createHdrChart" in html and "__ANALYSIS_DATA__" not in html
    assert struct.unpack(">II", (root / "chart.png").read_bytes()[16:24]) == (1920, 1280)
    assert len(run(src, "--interval", "0", "--full")["results"]) == 16
    assert len(run(src, "--interval", "2")["results"]) == 2
    gpu = run(src, "--gpu")
    assert gpu["range"] == report["range"]
    assert [s["time"] for s in gpu["results"]] == [0, 1, 2, 3]
    print("H264 GPU request", gpu["decoder"], "max deltas", {
        key: max(abs(a[key] - b[key]) for a, b in zip(gpu["results"], report["results"]))
        for key in ("peak", "avg", "r709", "rp3", "r2020")
    })
    if gpu["decoder"].startswith("cpu"):
        assert gpu["warnings"] and gpu["results"] == report["results"]
    legacy = run(src, "--legacy")
    assert legacy["stats"]["max_fall"] < report["stats"]["max_fall"] * 0.01
    run(src, "--interval", "3", reject=True)
    run(src, "--png", src, reject=True)
    for filename, options in [
        ("hlg.mp4", {"transfer": "arib-std-b67"}),
        ("sdr.mp4", {"transfer": "bt709"}),
        ("709.mp4", {"primaries": "bt709"}),
        ("8bit.mp4", {"depth": 8}),
    ]:
        fixture(filename, **options)
        run(filename, reject=True)
    print("Smoke OK", report["ffmpeg"], report["decoder"], gpu["decoder"])
