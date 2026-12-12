"""The GT4 pass catalog is opt-in for an exact donor and layer."""

import hashlib
import io
import json
import struct
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from PIL import Image

import export_cars_3d as export


def sample_glb(names):
    # A shared tile with the same alpha on paint, cover, overlay and wheel.
    image = io.BytesIO()
    Image.new("RGBA", (2, 2), (180, 180, 180, 99)).save(image, format="PNG")
    positions = struct.pack("<9f", 1, 0.7, -1, 1, 1, -1, 0, 1, -1)
    # The overlay overhangs the base. Dropping its bounds would shift the pivot.
    positions += struct.pack("<9f", 1.2, 0.7, -1, 1.2, 1, -1, 0, 1, -1)
    data = positions + image.getvalue()
    materials = [
        {"name": name, "alphaMode": name.split("/")[-2],
         "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}
        for name in names
    ]
    mesh = {"primitives": [
        {"material": i, "attributes": {"POSITION": int(i == 1)}} for i in range(len(names))
    ]}
    model = {
        "nodes": [{"name": "body", "mesh": 0}, {"name": "wheel_front_left", "mesh": 0}],
        "scenes": [{"nodes": [0, 1]}], "meshes": [mesh], "materials": materials,
        "textures": [{"source": 0}], "images": [{"bufferView": 1}],
        "bufferViews": [{"byteLength": len(positions)},
                        {"byteOffset": len(positions), "byteLength": len(image.getvalue())}],
        "accessors": [{"componentType": 5126, "count": 3, "type": "VEC3", "bufferView": 0,
                       "byteOffset": offset} for offset in (0, 36)],
    }
    header = json.dumps(model).encode()
    header += b" " * (-len(header) % 4)
    data += b"\0" * (-len(data) % 4)
    return (struct.pack("<4sIII4s", b"glTF", 2, 28 + len(header) + len(data), len(header), b"JSON")
            + header + struct.pack("<I4s", len(data), b"BIN\0") + data)


class GT4MaterialTests(unittest.TestCase):
    def test_manifest_only_targets_known_pass_types(self):
        patterns = {
            "body_texture": r"body/set0/tex\d+/mat1/MASK/paint0$",
            "lens": r"body/set\d+/tex\d+/mat\d+/OPAQUE/paint0$",
            "reflection": r"body/set\d+/tex\d+/mat-1/BLEND/paint0$",
            "rim_mask": r"wheel_(front|rear)/set\d+/tex\d+/mat\d+/BLEND/paint0$",
        }
        for donor, entry in export._gt4_materials().items():
            with self.subTest(donor=donor):
                self.assertRegex(entry["sha256"], r"^[0-9a-f]{64}$")
                self.assertTrue(entry["materials"])
                for name, layer in entry["materials"].items():
                    self.assertRegex(name, patterns[layer])

    def test_blue_body_exception_preserves_window_and_layer_defaults(self):
        def classify(layer, mode, reviewed):
            return export.classify_material(
                f"body/set0/tex12/{layer}/{'BLEND' if mode == 'BLEND' else 'MASK'}/paint0", "body", 0, True,
                (1, 1, 1, 1), 0, 0.7, mode, (0, 0, 0), "gran-turismo-4",
                tex_avg_rgba=(24, 40, 81, 207), body_texture=reviewed,
            )[0]

        for mode in ("MASK", "OPAQUE"):
            self.assertEqual(classify("mat1", mode, False), export.MAT_GLASS)
            self.assertEqual(classify("mat1", mode, True), export.MAT_LIVERY)
        self.assertEqual(classify("mat-1", "BLEND", True), export.MAT_GLASS)

    def test_materials_are_scoped_to_donor_revision_game_and_node(self):
        lens = "body/set0/tex1/mat0/OPAQUE/paint0"
        coat = "body/set0/tex2/mat-1/BLEND/paint0"
        mask = "wheel_front/set0/tex1/mat1/BLEND/paint0"
        data = sample_glb([lens, coat, mask, lens.replace("tex1", "tex3")])
        entry = {"sha256": hashlib.sha256(data).hexdigest(),
                 "materials": {lens: "lens", coat: "reflection", mask: "rim_mask"}}
        with tempfile.TemporaryDirectory() as tmp, patch.object(
            export, "_gt4_materials", return_value={"test": entry}
        ):
            path = Path(tmp) / "test.glb"
            path.write_bytes(data)

            def layers(game="gran-turismo-4", wheels_only=False):
                prims, _ = export._read_primitives(path, game, (0, 0, 0, 255), wheels_only=wheels_only)
                # Suppressed passes still carry placement bounds and texture slots.
                self.assertTrue(all(p[1] and p[7] == 0 for p in prims))
                return [(p[5][3], len(p[4])) for p in prims]

            original = [(255, 3), (128, 3), (128, 3), (255, 3)]
            wheel = [(255, 3), (128, 3), (128, 0), (255, 3)]
            self.assertEqual(layers(), [(64, 3), (128, 0), (128, 3), (255, 3)] + wheel)
            self.assertEqual(layers(wheels_only=True), wheel)
            self.assertEqual(layers("another-game"), original * 2)
            self.assertEqual(export._gt4_passes(Path("other.glb"), data), {})
            path.write_bytes(data.replace(b"tex3", b"tex4"))
            self.assertEqual(layers(), original * 2)

    def test_mask_keeps_wheel_bounds_and_atlas_but_emits_no_triangles(self):
        face = "wheel_front/set0/tex0/mat0/OPAQUE/paint0"
        mask = "wheel_front/set0/tex1/mat1/BLEND/paint0"
        data = sample_glb([face, mask])
        entry = {"sha256": hashlib.sha256(data).hexdigest(), "materials": {mask: "rim_mask"}}
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "sample.glb"
            path.write_bytes(data)
            out = path.with_suffix(".fr3d")
            job = dict(id="test", game="gran-turismo-4", glb=path,
                       out=out, length_m=4, accent_hex="#ffffff")

            def capture(catalog):
                with patch.object(export, "_gt4_materials", return_value=catalog):
                    _, ok, message = export.export_one_car(job)
                self.assertTrue(ok, message)
                raw = out.read_bytes()
                vertices, indices, nodes = struct.unpack_from("<3I", raw, 8)
                first = 24 + vertices * 64
                offset = first + indices * 4
                end = offset + nodes * 24
                wheel = next(row for row in struct.iter_unpack("<3I3f", raw[offset:end]) if row[0] == 1)
                _, start, count, *pivot = wheel
                corners = struct.unpack_from(f"<{count}I", raw, first + start * 4)
                return pivot, [raw[24 + n * 64:24 + (n + 1) * 64] for n in corners], raw[end:]

            pivot, original, atlas = capture({})
            current, restored, packed = capture({"sample": entry})
            self.assertEqual(current, pivot)
            self.assertEqual(len(original), 6)
            self.assertEqual(restored, original[:3])
            self.assertTrue(atlas)
            self.assertEqual(packed, atlas)
