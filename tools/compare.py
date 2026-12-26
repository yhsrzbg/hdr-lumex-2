"""Development-only reproducible A/B benchmark. No source media is uploaded."""
import argparse
import hashlib
import json
import platform
import shutil
import statistics
import subprocess
import time
import tempfile
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("binary", type=Path)
parser.add_argument("original", type=Path, help="Read-only HDR Lumex v3.2.0 checkout")
parser.add_argument("--input", type=Path, help="Reuse the same synthetic HEVC input")
parser.add_argument("--runs", type=int, default=3)
parser.add_argument("--interval", type=int, choices=[0, 1, 2], default=1)
args = parser.parse_args()
assert args.runs >= 1
binary = args.binary.resolve()
original = args.original.resolve()
old_entry = original / "src" / "analyze.js"
ffmpeg = shutil.which("ffmpeg")
ffprobe = shutil.which("ffprobe")
keys = ("time", "peak", "avg", "r709", "rp3", "r2020")


def fixture(root):
    src = root / "test.mp4"
    dst = root / "fixture.mp4"
    subprocess.run([ffmpeg, "-v", "error", "-f", "lavfi", "-i",
                    "testsrc2=size=3840x2160:rate=4:duration=4,format=yuv420p10le",
                    "-color_range", "tv", "-colorspace", "bt2020nc",
                    "-color_primaries", "bt2020", "-color_trc", "smpte2084",
                    "-c:v", "libx265", "-x265-params", "pools=2:log-level=error",
                    "-preset", "ultrafast", "-crf", "26", "-tag:v", "hvc1", src], check=True)
    # Force matching VUI and container tags even on builds ignoring color_trc.
    subprocess.run([ffmpeg, "-v", "error", "-i", src, "-c", "copy", "-bsf:v",
                    "hevc_metadata=colour_primaries=9:transfer_characteristics=16:matrix_coefficients=9",
                    "-color_primaries", "bt2020", "-color_trc", "smpte2084",
                    "-colorspace", "bt2020nc", "-tag:v", "hvc1", dst], check=True)
    return dst


def stats(rows):
    def apl(n):
        v = (n / 10000) ** (2610 / 16384)
        return 100 * ((3424 / 4096 + (2413 / 128) * v) /
                      (1 + (2392 / 128) * v)) ** (2523 / 32) if n > 0 else 0
    levels = [apl(r["avg"]) for r in rows]
    return {"max_cll": max(r["peak"] for r in rows),
            "max_fall": max(r["avg"] for r in rows),
            "ave_cll": statistics.mean(r["peak"] for r in rows),
            "ave_fall": statistics.mean(r["avg"] for r in rows),
            "mean_apl": statistics.mean(levels), "median_apl": statistics.median(levels),
            **{k: statistics.mean(r[k] for r in rows) for k in keys[3:]}}


with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    src = args.input.resolve() if args.input else fixture(root)
    node = """const [entry,video,ffmpegPath,ffprobePath,interval]=process.argv.slice(1);
require(entry).analyze(video,{ffmpegPath,ffprobePath,useGpu:false,
    useSubsample:true,sampleInterval:Number(interval)})
    .then(r=>process.stdout.write(JSON.stringify(r)))
    .catch(e=>{console.error(e);process.exitCode=1;});"""
    native = [binary, "--analyze", src, "--interval", str(args.interval)]
    commands = {"v3": ["node", "-e", node, old_entry, src, ffmpeg, ffprobe, str(args.interval)],
                "legacy": native + ["--legacy"], "native": native}
    report = {"input_sha256": hashlib.sha256(src.read_bytes()).hexdigest(),
              "input_bytes": src.stat().st_size, "interval": args.interval,
              "platform": platform.system() + " " + platform.machine(),
              "binary_bytes": binary.stat().st_size,
              "reference_ffmpeg": subprocess.check_output([ffmpeg, "-version"], text=True).splitlines()[0],
              "node": subprocess.check_output(["node", "-v"], text=True).strip(),
              "original": subprocess.check_output(["git", "-C", original, "rev-parse", "HEAD"], text=True).strip(),
              "runs": {}}
    rows = {}
    for i in range(args.runs):
        order = list(commands)
        shift = i % len(order)
        for name in order[shift:] + order[:shift]:
            t0 = time.perf_counter()
            payload = subprocess.check_output(commands[name])
            elapsed = time.perf_counter() - t0
            data = json.loads(payload)
            if name in rows:
                assert rows[name] == data["results"], "non-reproducible results"
            rows[name] = data["results"]
            run = report["runs"].setdefault(name, {"wall_s": []})
            run["wall_s"].append(round(elapsed, 6))
            run["samples"] = len(rows[name])
            run["stats"] = stats(rows[name])
            if name != "v3":
                report["native_ffmpeg"] = data["ffmpeg"]
                for key in ("max_cll", "max_fall", "ave_fall", "ave_cll", "mean_apl", "median_apl"):
                    assert abs(run["stats"][key] - data["stats"][key]) < 1e-7
    for name, run in report["runs"].items():
        assert len(rows[name]) == len(rows["v3"])
        run["median_s"] = statistics.median(run["wall_s"])
        run["max_abs_delta_vs_v3"] = {
            key: max(abs(a[key] - b[key]) for a, b in zip(rows[name], rows["v3"])) for key in keys}
    print(json.dumps(report, indent=2))
