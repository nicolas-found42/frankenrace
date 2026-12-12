"""Placement corrections for exact GT4 preview meshes, in game metres."""

from hashlib import sha256
from math import cos, radians, sin

_REVISIONS = {
    "ford0013": "68f302939f2c13b9e28866bbb136d29890dbebe25caa011444707c3fc26ec363",
    "benz0001": "ae131adae1f8ffede6d476f18ce227ef72af5d6755c0de6d1263bf78c892f300",
    "dmlr0001": "fd5b7149ed4750bbe714586e811d4ad00c098e70c85ffbc3bf5f8e24291b67b6",
    "jay_0001": "972dd5bfe04c42da1e4258e97859f99707d38d04e192c6c742fbb13236816ed9",
}

# Original mesh primitive numbers and half-open vertex ranges. Each range is
# a union of complete connected parts. Material names alone would also move
# unrelated pieces, including the rear springs on the Daimler.
_DAIMLER_FRONT = {
    0: 254, 1: 48, 2: 4, 3: 24, 11: 56, 22: 56, 33: 48, 44: 32,
    55: 24, 66: 28, 72: 78, 73: 115,
}
_TANK_FRONT = {2: (8, 34), 4: (0, 86), 5: (0, 32), 6: (0, 12), 65: (84, 100)}
# Disconnected strips projecting through the cockpit and below the ground.
_TANK_STRIPS = {2: (0, 8), 45: (20, 32), 64: (0, 192), 65: (0, 84), 67: (0, 28)}


def reviewed_mesh(stem, raw):
    if stem in _REVISIONS and sha256(raw).hexdigest() == _REVISIONS[stem]:
        return stem
    return None


def _model_t(primitive, positions, normals, indices):
    """Return the two displaced beams to the hub axes in the unscaled mesh."""
    # Primitive 12 contains the front links, rear shaft, then the fixed frame.
    # The other listed primitives belong entirely to one axle.
    if primitive not in (12, 22, 33, 44, 55, 66):
        return
    if primitive == 12:
        front, end = 18, 26
        for i in range(0, len(indices), 3):
            triangle = indices[i:i + 3]
            if any(min(triangle) < cut <= max(triangle) for cut in (front, end)):
                raise ValueError("Model T linkage cuts across an indexed triangle")
    else:
        end = len(positions)
        front = end if primitive in (22, 33, 44) else 0
    # Align front hub centers (1.1507, 1.09535, 0.7785) to (1.27, 0.0721, 0).
    positions[:front] = [(x + 0.1193, y - 1.02325, z - 0.7785) for x, y, z in positions[:front]]
    # Rotate the rear assembly around its lateral axis. The shaft points
    # from the differential toward the frame at x=0.5, y≈0.27.
    theta = radians(128.5)
    c, s = cos(theta), sin(theta)
    for j in range(front, end):
        x, y, z = positions[j]
        x -= 0.99305
        y -= 2.23185
        positions[j] = (c * x - s * y - 1.27, s * x + c * y + 0.0721, z - 0.7785)
        nx, ny, nz = normals[j]
        normals[j] = (c * nx - s * ny, s * nx + c * ny, nz)


def place_axle(mesh, primitive, node, tire, positions, normals, uv, indices):
    """Operate before measuring the chassis and centring each wheel."""
    if node == 0 and mesh == "ford0013":
        _model_t(primitive, positions, normals, indices)
    elif node == 0 and mesh == "jay_0001":
        # The front beam is in a separate local frame. Its two ends are at
        # z=0.2217 and 1.8433. Align their midpoint with the front hub line.
        if primitive in _TANK_FRONT:
            start, end = _TANK_FRONT[primitive]
            positions[start:end] = [
                (x + 2.425, y + 0.29915, z - 1.0325) for x, y, z in positions[start:end]
            ]
        if primitive in _TANK_STRIPS:
            start, end = _TANK_STRIPS[primitive]
            kept = []
            for i in range(0, len(indices), 3):
                tri = indices[i:i + 3]
                removed = sum(start <= v < end for v in tri)
                if removed == 0:
                    kept.extend(v if v < start else v - (end - start) for v in tri)
                elif removed != 3:
                    raise ValueError("Tank Car strip cuts across an indexed triangle")
            indices[:] = kept
            for values in (positions, normals, uv):
                del values[start:end]
    elif node == 0 and mesh == "dmlr0001" and primitive in _DAIMLER_FRONT:
        # The complete spring and steering assembly has a 605 mm side offset.
        end = _DAIMLER_FRONT[primitive]
        positions[:end] = [(x, y, z - 0.605) for x, y, z in positions[:end]]
    elif node in (1, 2):
        side = -1 if node == 1 else 1
        if mesh == "benz0001":
            # One narrow fork. Keep both original wire faces on a single
            # rotating node. The other slot holds only the duplicate tire's
            # placement bounds, with no draw indices or independent spin.
            positions[:] = [(x, y, z - side * 0.6995) for x, y, z in positions]
            if node == 1 and tire:
                indices.clear()
            else:
                node = 2
        elif mesh == "dmlr0001":
            # Move each complete spoke face rigidly onto its tire shoulder.
            # The axle ends are 565 mm from centre and the tires 52 mm wide.
            for i, (x, y, z) in enumerate(positions):
                offset = 0.582 if tire else (0.510 if side * z > 0 else 0.610)
                positions[i] = (x, y, z + side * offset)
    return node
