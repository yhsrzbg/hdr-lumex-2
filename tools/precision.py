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


def decode_pixels(path):
    return subprocess.check_output(["ffmpeg", "-v", "error", "-noauto_conversion_filters",
                                    "-i", path, "-pix_fmt", "+yuv420p10le",
                                    "-f", "rawvideo", "pipe:1"])


def audit_old_generator(path, frames, w, h):
    # Reproduce the old full-range test input on each CLI version. An encoder
    # can remap the samples before a lossless encode, so check them directly.
    old = path.with_name("old-full.mp4")
    cmd = ["ffmpeg", "-v", "error", "-f", "rawvideo", "-pix_fmt", "yuv420p10le",
           "-video_size", f"{w}x{h}", "-framerate", "1", "-color_range", "pc", "-i", "pipe:0",
           "-color_range", "pc", "-colorspace", "bt2020nc", "-color_primaries", "bt2020",
           "-color_trc", "smpte2084", "-c:v", "libx264", "-qp", "0", "-preset", "ultrafast",
           "-x264-params", "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc", old]
    subprocess.run(cmd, input=frames, check=True)
    decoded = decode_pixels(old)
    for i in range(5):
        offsets = [(i * 3 * w * h) + offset for offset in (0, 2*w*h, 5*w*h//2)]
        def values(raw):
            return tuple(struct.unpack_from("<H", raw, j)[0] for j in offsets)
        print("old full fixture YCbCr", values(frames), "=>", values(decoded), flush=True)
    print("old full fixture byte match", frames == decoded, flush=True)


def compare(directory, full):
    w, h = 66, 42
    levels = [0, 128, 512, 768, 1023] if full else [64, 174, 502, 721, 940]
    # Uniform chroma isolates BT.2020 NCL coefficients from chroma siting.
    colors = [(512, 512, 712), (512, 712, 512), (512, 352, 352), (512, 612, 412)]
    patches = [(v, 512, 512) for v in levels] + colors
    frames = b"".join(struct.pack("<H", y) * (w*h)
                      + struct.pack("<H", u) * (w*h//4)
                      + struct.pack("<H", v) * (w*h//4) for y, u, v in patches)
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
    decoded = decode_pixels(path)
    if decoded != frames:
        mismatch = next((i for i, (x, y) in enumerate(zip(decoded, frames)) if x != y), None)
        raise ValueError(f"{path.stem} fixture changed at byte {mismatch}, "
                         f"expected {len(frames)} bytes, decoded {len(decoded)}")
    print(path.stem, "fixture verified byte-for-byte", len(decoded), flush=True)
    if full and "--audit-generator" in sys.argv:
        audit_old_generator(path, frames[:5 * 3 * w * h], w, h)
    result = path.with_suffix(".json")
    subprocess.run([binary, "--analyze", path, "--interval", "0", "--full", "--json", result], check=True)
    report = json.loads(result.read_text(encoding="utf-8"))
    assert len(report["results"]) == len(patches)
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
    weights = (0.26270021201126703, 0.677998071518871, 0.059301716469861945)
    for (y, u, v), sample in zip(colors, report["results"][len(levels):]):
        y = y if full else (y - 64) * 1023 / 876
        u, v = ((c - 512) * (1 if full else 1023 / 896) for c in (u, v))
        red = y + 2 * (1 - .2627) * v
        blue = y + 2 * (1 - .0593) * u
        green = (y - .2627 * red - .0593 * blue) / .678
        rgb = (red, green, blue)
        limits = [sum(w * pq(min(1023, max(0, x + delta))) for x, w in zip(rgb, weights))
                  for delta in (-1, 1)]
        print("BT.2020", [round(x, 2) for x in rgb], limits, sample["avg"], flush=True)
        for field in ("avg", "peak"):
            assert limits[0] - 1e-7 <= sample[field] <= limits[1] + 1e-7


with tempfile.TemporaryDirectory() as temp:
    compare(Path(temp), False)
    compare(Path(temp), True)
