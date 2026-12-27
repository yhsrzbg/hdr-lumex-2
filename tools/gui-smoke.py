#!/usr/bin/env python3
"""Exercise the native Linux GUI on a dedicated, ephemeral X11 display."""
import os
import select
import subprocess as sp
import sys
import tempfile
import time
from pathlib import Path

from PIL import Image, ImageChops
from Xlib import X, display
from Xlib.protocol import event

if not __debug__ or len(sys.argv) != 3:
    raise SystemExit("usage: python3 tools/gui-smoke.py BINARY NEW_SCREENSHOT_DIRECTORY")
OUT = Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=False)


def wait(check, description, seconds=15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        value = check()
        if value:
            return value
        time.sleep(0.05)
    raise RuntimeError("Timed out waiting for " + description)


def drag(dpy, target, path):
    """Act as a file manager. Transfer the URI through the XDND selection."""
    atom = dpy.intern_atom
    source = dpy.screen().root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
    source.set_selection_owner(atom("XdndSelection"), X.CurrentTime)
    uri = atom("text/uri-list")

    def send(name, *data):
        target.send_event(event.ClientMessage(
            window=target, client_type=atom(name),
            data=(32, [source.id, *data] + [0] * (4 - len(data)))))
        dpy.flush()

    send("XdndEnter", 5 << 24, uri)
    send("XdndPosition", 0, (700 << 16) | 400, X.CurrentTime, atom("XdndActionCopy"))
    accepted = served = dropped = False
    end = time.monotonic() + 10
    while time.monotonic() < end:
        if not dpy.pending_events() and not select.select([dpy], [], [], 0.1)[0]:
            continue
        ev = dpy.next_event()
        if ev.type == X.SelectionRequest:
            assert ev.target == uri
            ev.requestor.change_property(ev.property, uri, 8, (path.as_uri() + "\r\n").encode())
            ev.requestor.send_event(event.SelectionNotify(
                time=ev.time, requestor=ev.requestor, selection=ev.selection,
                target=uri, property=ev.property))
            dpy.flush()
            served = True
        elif ev.type == X.ClientMessage and ev.client_type == atom("XdndStatus"):
            assert ev.data[1][1] & 1, "XDND rejected"
            accepted = True
        elif ev.type == X.ClientMessage and ev.client_type == atom("XdndFinished"):
            assert dropped
            source.destroy()
            return
        if accepted and served and not dropped:
            time.sleep(0.2)
            send("XdndDrop", 0, X.CurrentTime)
            dropped = True
    raise RuntimeError("Incomplete XDND exchange")


def exercise(dpy, short, long):
    def xd(*args):
        sp.run(["xdotool", *map(str, args)], check=True)

    def find():
        return next((w for w in dpy.screen().root.query_tree().children
                     if w.get_wm_name() == "HDR Lumex 2" and w.get_attributes().map_state == X.IsViewable), None)

    window = wait(find, "native window")
    icon = wait(lambda: window.get_full_property(dpy.intern_atom("_NET_WM_ICON"), X.AnyPropertyType),
                "X11 application icon")
    with Image.open(Path(__file__).resolve().parents[1] / "assets/icon-128.png") as expected:
        pixels = [a << 24 | r << 16 | g << 8 | b for r, g, b, a in expected.getdata()]
        assert list(icon.value) == [*expected.size, *pixels], "Unexpected X11 icon"
    print("X11 _NET_WM_ICON matched all 128x128 ARGB pixels, WM_CLASS", window.get_wm_class())
    xd("windowfocus", window.id)

    def shot(name=None):
        raw = window.get_image(0, 0, 1200, 860, X.ZPixmap, 0xffffffff)
        image = Image.frombytes("RGB", (1200, 860), raw.data, "raw", "BGRX")
        if name:
            image.save(OUT / (name + ".png"))
        return image

    def click(x, y):
        xd("mousemove", "--window", window.id, x, y, "click", 1)

    mint = (88, 229, 197)
    wait(lambda: shot().getpixel((40, 85)) == mint, "Open video button")
    shot("empty")
    time.sleep(0.3)
    drag(dpy, window, long)
    wait(lambda: shot().getpixel((565, 379)) == mint, "progress")
    shot("progress")
    click(705, 402)
    wait(lambda: shot().getpixel((40, 85)) == mint, "worker shutdown")
    message = shot("cancel").crop((215, 52, 525, 100)).resize((930, 144))
    text = sp.check_output(["tesseract", "stdin", "stdout", "--psm", "7"],
                           input=b"P6\n930 144\n255\n" + message.tobytes()).decode().strip()
    assert "analysis cancelled" in text.lower(), text
    print(text)
    drag(dpy, window, short)
    wait(lambda: shot().getpixel((1110, 76)) == (39, 52, 72), "Reset view button")
    time.sleep(0.5)
    initial = shot("initial")
    # The second title must be legible on its own row, above the colored plot.
    title = initial.crop((235, 432, 472, 470)).resize((711, 114))
    title_text = sp.check_output(["tesseract", "stdin", "stdout", "--psm", "7"],
                                 input=b"P6\n711 114\n255\n" + title.tobytes()).decode().strip()
    print("Gamut title", title_text)
    assert "color gamut over time" in title_text.lower(), title_text
    xd("mousemove", "--window", window.id, 683, 281, "keydown", "ctrl",
       "click", "--repeat", 4, "--delay", 100, 4, "keyup", "ctrl")
    xd("mousemove", "--window", window.id, 140, 530)
    time.sleep(0.75)
    zoom = shot("zoom")
    xd("mousemove", "--window", window.id, 600, 560, "mousedown", 1)
    xd("mousemove", "--window", window.id, 665, 560)
    time.sleep(0.15)
    xd("mousemove", "--window", window.id, 730, 560, "mouseup", 1)
    xd("mousemove", "--window", window.id, 140, 530)
    time.sleep(0.5)
    pan = shot("pan")
    click(1140, 82)
    xd("mousemove", "--window", window.id, 140, 530)
    time.sleep(0.75)
    reset = shot("reset")

    # A grid line has sustained contrast with both neighbours even when
    # series intersect it. Ignore transient cursor, text and plot borders.
    def grid(image, y):
        positions = set()
        for x in range(298, 1140):
            hits = 0
            for row in range(y, y + 85, 3):
                a, b, c = [image.getpixel((col, row))[0] for col in (x-2, x, x+2)]
                if abs(a-c) < 4 and abs(b-a) > 6:
                    hits += 1
            if hits >= 18:
                positions.add(x)
        return positions

    for stage, image in [("initial", initial), ("zoom", zoom), ("pan", pan), ("reset", reset)]:
        luma, gamut = grid(image, 250), grid(image, 535)
        print(stage, "luma/gamut grid columns", sorted(luma), sorted(gamut))
        assert len(luma) >= 3 and len(luma ^ gamut) <= 2, stage
    for y in (250, 535):
        assert len(grid(initial, y) ^ grid(zoom, y)) >= 4, "zoom had no effect"
        assert len(grid(zoom, y) ^ grid(pan, y)) >= 4, "pan had no effect"
        assert len(grid(initial, y) ^ grid(reset, y)) <= 2, "failed to reset"
    histogram = (300, 715, 1170, 812)
    assert not ImageChops.difference(initial.crop(histogram), zoom.crop(histogram)).getbbox()
    print("PASS: XDND, progress, cancel, re-open, linked zoom, pan, reset")


def run(tmp):
    short, long = tmp / "short test.mp4", tmp / "cancel.mp4"
    sp.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i",
            "testsrc2=size=640x360:rate=4:duration=24,format=yuv420p10le",
            "-color_trc", "smpte2084", "-colorspace", "bt2020nc", "-color_primaries", "bt2020",
            "-c:v", "libx264", "-preset", "ultrafast", "-threads", "2",
            "-x264-params", "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc", short], check=True)
    sp.run(["ffmpeg", "-v", "error", "-stream_loop", "45", "-i", short, "-c", "copy", long], check=True)
    with sp.Popen(["Xvfb", "-displayfd", "1", "-screen", "0", "1440x1000x24", "-nolisten", "tcp"],
                  stdout=sp.PIPE) as server:
        try:
            number = server.stdout.readline().strip()
            if not number.isdigit():
                raise RuntimeError("Xvfb did not allocate a display")
            os.environ.pop("WAYLAND_DISPLAY", None)
            os.environ.update(DISPLAY=":" + number.decode(), LIBGL_ALWAYS_SOFTWARE="1",
                              XDG_RUNTIME_DIR=str(tmp), XDG_CACHE_HOME=str(tmp), WINIT_X11_SCALE_FACTOR="1")
            with sp.Popen([sys.argv[1]]) as app:
                try:
                    exercise(display.Display(), short, long)
                finally:
                    app.terminate()
        finally:
            server.terminate()


with tempfile.TemporaryDirectory() as directory:
    run(Path(directory))
