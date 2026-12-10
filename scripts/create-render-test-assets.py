"""Write synthetic FR3D meshes for the native compositor tests in a clean checkout."""

import json
import struct
import sys
from pathlib import Path


def main(destination: Path) -> None:
    # A single painted quad, rendered from above by the chase camera.
    corners = [(-2.0, 0.9, -0.9), (-2.0, 0.9, 0.9), (2.0, 0.9, 0.9), (2.0, 0.9, -0.9)]
    vertices = b"".join(
        struct.pack(
            "<3f3f2f4B2If",
            *position, 0.0, 1.0, 0.0, 0.0, 0.0, 240, 100, 40, 255, 0, 0xFFFFFFFF, 0.0,
        )
        for position in corners
    )
    indices = struct.pack("<6I", 0, 1, 2, 0, 2, 3)
    body = struct.pack("<3I3f", 0, 0, 6, 0.0, 0.0, 0.0)
    mesh = struct.pack("<8s4I", b"FR3DCAR1", len(corners), 6, 1, 0) + vertices + indices + body

    root = Path(__file__).resolve().parents[1]
    catalog = json.loads((root / "assets/cars/catalog.json").read_text())
    for model_id in catalog["default_grid"]:
        path = destination / "cars" / f"{model_id}.fr3d"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(mesh)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
