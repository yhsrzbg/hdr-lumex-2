"""Test 10-bit level mapping on synthetic lossless clips, without user media."""
import json
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

binary = Path(sys.argv[1]).resolve()


def pq(code):
    v = (code / 1023) ** (32 / 2523)
    return 10000 * (max(0, v - 3424 / 4096) / (2413 / 128 - (2392 / 128) * v)) ** (16384 / 2610)


def compare(directory, full):
    w, h = 66, 42
    levels = [0, 128, 512, 768, 1023] if full else [64, 174, 502, 721, 940]
    frames = b"".join(struct.pack("<H", level) * (w*h)
                      + struct.pack("<H", 512) * (w*h//2) for level in levels)
    path = directory / ("full.mp4" if full else "limited.mp4")
    tag = "pc" if full else "tv"
    cmd = ["ffmpeg", "-v", "error", "-f", "rawvideo", "-pix_fmt", "yuv420p10le",
           "-video_size", f"{w}x{h}", "-framerate", "1", "-color_range", tag, "-i", "pipe:0",
           "-color_range", tag, "-colorspace", "bt2020nc", "-color_primaries", "bt2020",
           "-color_trc", "smpte2084", "-c:v", "libx264", "-qp", "0", "-preset", "ultrafast",
           "-x264-params", "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc", path]
    subprocess.run(cmd, input=frames, check=True)
    result = path.with_suffix(".json")
    subprocess.run([binary, "--analyze", path, "--interval", "0", "--full", "--json", result], check=True)
    report = json.loads(result.read_text(encoding="utf-8"))
    assert len(report["results"]) == len(levels)
    assert report["range"] == path.stem
    print(path.stem, "Y, expected 10-bit RGB, measured nits")
    for level, s in zip(levels, report["results"]):
        expected = level if full else (level - 64) * 1023 / 876
        # Bound swscale's integer quantization in code space, not in nits.
        lo, hi = pq(max(0, expected - 1)), pq(min(1023, expected + 1))
        print(level, round(expected, 4), round(s["avg"], 6), flush=True)
        for field in ["avg", "peak"]:
            assert lo - 1e-7 <= s[field] <= hi + 1e-7
        assert s["r709"] == 1


with tempfile.TemporaryDirectory() as temp:
    compare(Path(temp), False)
    compare(Path(temp), True)
