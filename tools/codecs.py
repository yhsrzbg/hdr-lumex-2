"""Exercise additional codecs and VFR. Requires x265, libaom and libvpx encoders."""
from pathlib import Path
import json
import subprocess as sp
import sys
import tempfile

app = Path(sys.argv[1]).resolve()

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    for codec, flags in [
        ("libx265", ["-preset", "ultrafast", "-x265-params",
                      "pools=none:frame-threads=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:log-level=error"]),
        ("libaom-av1", ["-cpu-used", "8"]),
        ("libvpx-vp9", ["-cpu-used", "8"]),
    ]:
        if "--hevc-only" in sys.argv and codec != "libx265":
            continue
        src = root / (codec + ".mkv")
        # Remove a frame without renumbering to create a visible timing gap.
        sp.run(["ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi", "-i",
                "testsrc2=size=192x108:rate=4:duration=2,format=yuv420p10le",
                "-vf", "select='not(eq(n,3))',setparams=range=limited:color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc", "-fps_mode", "vfr",
                "-c:v", codec, "-threads", "2", *flags,
                "-color_range", "tv", "-colorspace", "bt2020nc",
                "-color_primaries", "bt2020", "-color_trc", "smpte2084", src], check=True)
        out = root / (codec + ".json")
        sp.run([app, "--analyze", src, "--interval", "0", "--json", out], check=True)
        report = json.loads(out.read_text(encoding="utf-8"))
        times = [s["time"] for s in report["results"]]
        print(report["decoder"], times, flush=True)
        assert times == [0, 0.25, 0.5, 1, 1.25, 1.5, 1.75]
        assert report["totalDuration"] == 2
        assert all(s["peak"] > 0 for s in report["results"])
        if codec == "libx265":
            other = root / "gpu.json"
            sp.run([app, "--analyze", src, "--interval", "0", "--gpu", "--json", other], check=True)
            gpu = json.loads(other.read_text(encoding="utf-8"))
            assert [s["time"] for s in gpu["results"]] == times
            assert gpu["range"] == report["range"]
            if gpu["decoder"].startswith("cpu"):
                assert gpu["warnings"] and gpu["results"] == report["results"]
            print("HEVC GPU request", gpu["decoder"], "max deltas", {
                key: max(abs(a[key] - b[key]) for a, b in zip(gpu["results"], report["results"]))
                for key in ("peak", "avg", "r709", "rp3", "r2020")
            }, flush=True)
