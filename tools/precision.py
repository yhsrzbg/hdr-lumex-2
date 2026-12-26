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
    # Supply code values unchanged. Tag the compressed stream separately to
    # keep the fixture generator from rescaling or rematrixing the samples.
    elementary = path.with_suffix(".h264")
    cmd = ["ffmpeg", "-v", "error", "-f", "rawvideo", "-pix_fmt", "yuv420p10le",
           "-video_size", f"{w}x{h}", "-framerate", "1", "-i", "pipe:0",
           "-noauto_conversion_filters", "-c:v", "libx264", "-preset", "ultrafast",
           "-x264-params", "qp=0:threads=1", elementary]
    subprocess.run(cmd, input=frames, check=True)
    metadata = (f"h264_metadata=video_full_range_flag={int(full)}"
                ":colour_primaries=9:transfer_characteristics=16:matrix_coefficients=9")
    subprocess.run(["ffmpeg", "-v", "error", "-r", "1", "-i", elementary,
                    "-c", "copy", "-bsf:v", metadata, path], check=True)
    decoded = subprocess.check_output(["ffmpeg", "-v", "error", "-noauto_conversion_filters",
                                      "-i", path, "-pix_fmt", "+yuv420p10le",
                                      "-f", "rawvideo", "pipe:1"])
    if decoded != frames:
        mismatch = next((i for i, (x, y) in enumerate(zip(decoded, frames)) if x != y), None)
        raise ValueError(f"{path.stem} fixture changed at byte {mismatch}, "
                         f"expected {len(frames)} bytes, decoded {len(decoded)}")
    print(path.stem, "fixture verified byte-for-byte", len(decoded), flush=True)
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
