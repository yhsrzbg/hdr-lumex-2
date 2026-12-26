"""Reject HEVC with HDR10+ on a non-sampled frame, using only generated input."""
import json
import re
import subprocess as sp
import sys
import tempfile
from pathlib import Path


def prefix_sei():
    # Registered ITU-T T.35 data, SMPTE ST 2094-40 application 4 version 1.
    # Single window, 1000-nit target, three MaxSCL values, AverageMaxRGB,
    # one percentile, no optional peak grids, curves or saturation mapping.
    fields = [(1, 8), (1, 2), (10_000_000, 27), (0, 1), (10000, 17),
              (10000, 17), (10000, 17), (5000, 17), (1, 4), (99, 7),
              (9000, 17), (0, 10), (0, 1), (0, 1), (0, 1)]
    bits = "".join(f"{value:0{size}b}" for value, size in fields)
    bits += "0" * (-len(bits) % 8)
    data = bytes.fromhex("b5 00 3c 00 01 04") + int(bits, 2).to_bytes(len(bits) // 8, "big")
    escaped = bytearray()
    for byte in bytes([4, len(data)]) + data + b"\x80":
        if escaped.endswith(b"\x00\x00") and byte <= 3:
            escaped.append(3)
        escaped.append(byte)
    return bytes.fromhex("00 00 00 01 4e 01") + escaped


def fixture(folder):
    raw = folder / "static.hevc"
    opts = ("pools=none:frame-threads=1:bframes=0:log-level=error:aud=1:"
            "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc")
    sp.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i",
            "testsrc2=size=192x108:rate=4:duration=2,format=yuv420p10le",
            "-c:v", "libx265", "-preset", "ultrafast", "-x265-params", opts,
            "-color_range", "tv", "-colorspace", "bt2020nc",
            "-color_primaries", "bt2020", "-color_trc", "smpte2084", raw], check=True)
    stream = raw.read_bytes()
    slices = [m.start() for m in re.finditer(rb"\x00\x00\x00?\x01(.)", stream, re.S)
              if ((m[1][0] >> 1) & 63) <= 31]
    assert len(slices) == 8
    # A 2 s sampling interval picks frame 3. Tag the final frame only.
    pos = slices[-1]
    dynamic = folder / "dynamic.hevc"
    dynamic.write_bytes(stream[:pos] + prefix_sei() + stream[pos:])
    for src in (raw, dynamic):
        dst = src.with_suffix(".mp4")
        sp.run(["ffmpeg", "-v", "error", "-r", "4", "-i", src, "-c", "copy", dst], check=True)
        yield dst


def test(folder, app):
    control, tagged = fixture(folder)
    probe = sp.check_output(["ffprobe", "-v", "error", "-show_frames", "-of", "json", tagged])
    found = [n for n, frame in enumerate(json.loads(probe)["frames"])
             if any("2094-40" in side["side_data_type"] or "HDR10+" in side["side_data_type"]
                    for side in frame.get("side_data_list", []))]
    print("HDR10+ detected by ffprobe on zero-based frames", found)
    assert found == [7]
    output = folder / "control.json"
    sp.run([app, "--analyze", control, "--interval", "2", "--json", output], check=True)
    assert len(json.loads(output.read_text("utf-8"))["results"]) == 1
    for flags in ([], ["--gpu"]):
        output = folder / "rejected.json"
        run = sp.run([app, "--analyze", tagged, "--interval", "2", "--json", output,
                      *flags], capture_output=True, timeout=60)
        print("HDR10+ rejection", flags, run.returncode, run.stderr.decode(errors="replace")[-140:])
        assert run.returncode != 0 and not output.exists()
        if sys.platform != "win32":
            assert b"HDR10+" in run.stderr


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        test(Path(work), Path(sys.argv[1]).resolve())
