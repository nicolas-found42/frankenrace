"""Local Metal regression for translucent car glazing and headlamp reflectors.

Build capture_3d in release mode and run this file directly with the regular
assets3d directory available. Temporary test panels replace only the player
vehicle in a private asset directory. No installed archive is changed.
"""
import os
from pathlib import Path
import struct
import subprocess
import tempfile

from PIL import Image, ImageChops, ImageStat

ROOT = Path.cwd()  # Run from the repository root.
CAR = Path("cars/gran-turismo-4/gt4_ford0013.fr3d")


def fixture(backing, pane=True, foreground=False, alpha=90, backing_kind=11):
    # Opaque backing and a double-faced sheet. Test at normal incidence.
    vertices = bytearray()
    indices = []
    nodes = []

    def quad(x, normal, tint, kind):
        start = len(vertices) // 64
        for y, z in ((0, -1), (0, 1), (2, 1), (2, -1)):
            vertices.extend(struct.pack("<8f4B2If4f", x, y, z, normal, 0, 0, 0.5, 0.5,
                                        *tint, kind, 0, 0.3, 0, 1, 0, 1))
        indices.extend(start + i for i in (0, 1, 2, 0, 2, 3))

    quad(0.6 if foreground else 0.0, 1, (*backing, 255), backing_kind)
    nodes.append((0, 0, 6))
    if pane:
        for normal in (1, -1):
            quad(0.3, normal, (255, 255, 255, 64), 11)
        nodes.append((10, 6, 12))
    return (struct.pack("<8s4I", b"FR3DCAR2", len(vertices) // 64, len(indices), len(nodes), 1)
            + vertices + struct.pack(f"<{len(indices)}I", *indices)
            + b"".join(struct.pack("<3I3f", *n, 0, 0, 0) for n in nodes)
            + struct.pack("<2I4B", 1, 1, 255, 255, 255, alpha))


def main():
    assets = ROOT / "assets3d"
    with tempfile.TemporaryDirectory() as tmp:
        dst = Path(tmp)
        (dst / CAR.parent).mkdir(parents=True)
        # Only the selected archive is writable. Share the remaining scene
        # assets and background cars so the headless race loads normally.
        for folder in (Path("."), Path("cars"), CAR.parent):
            for item in (assets / folder).iterdir():
                rel = item.relative_to(assets)
                if rel not in CAR.parents and rel != CAR:
                    (dst / rel).symlink_to(item)

        def render(*args, tod=12, **kwargs):
            (dst / CAR).write_bytes(fixture(*args, **kwargs))
            out = dst / "test.png"
            subprocess.run([ROOT / "target/release/examples/capture_3d",
                            "--car", "gran-turismo-4/gt4_ford0013", "--camera", "orbit",
                            "--orbit-yaw", "0", "--orbit-pitch", "0", "--orbit-dist", "4",
                            "--steps", "8", "--parked", "--no-hud", "--width", "640",
                            "--height", "360", "--tod", str(tod), "--out", out],
                           env=dict(os.environ, FRANKENRACE_ASSETS3D_DIR=str(dst)),
                           check=True, stdout=subprocess.DEVNULL)
            with Image.open(out) as im:
                return im.convert("RGB").crop((300, 160, 340, 200))

        dark = (25, 25, 25)
        bright = (255, 255, 255)

        def diff(a, b):
            return sum(ImageStat.Stat(ImageChops.difference(a, b)).mean) / 3

        clear = render(dark, True)
        reflection = diff(clear, render(dark, False))
        transmitted = diff(clear, render(bright, True))
        occluded = diff(render(dark, False, True), render(dark, True, True))
        frame = diff(render(dark, alpha=255), render(bright, alpha=255))
        print(f"Mean 8-bit pixel differences  {reflection=:.2f}  {transmitted=:.2f}  "
              f"{occluded=:.2f}  {frame=:.2f}")
        if reflection < 3 or transmitted < 10 or occluded > 1 or frame > 1:
            raise SystemExit("Windscreen reflection, transmission, trim or depth test failed")

        def reflector(color, alpha=255, tod=12):
            return render(color, pane=False, backing_kind=12, alpha=alpha, tod=tod)

        gray = (96, 96, 96)
        day, night = (ImageStat.Stat(reflector(gray, tod=t).convert("L")).mean[0] for t in (12, 22))
        cutout = diff(reflector(dark, 122), reflector(bright, 122))
        solid = diff(reflector(dark, 123), reflector(bright, 123))
        print(f"Reflector  {day=:.2f}  {night=:.2f}  {cutout=:.2f}  {solid=:.2f}")
        if night < day + 10 or cutout > 1 or solid < 10:
            raise SystemExit("Headlamp night emission or texture alpha cutoff failed")


if __name__ == "__main__":
    main()
