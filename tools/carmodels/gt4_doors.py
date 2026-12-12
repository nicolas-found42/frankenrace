"""Rigid closed-door poses for two static GT4 exhibits used on the track.

These vertex ranges address original GLB primitives, before concatenation and
centering. They include the moving trim, mirror and handle. Part of the cabin
shares materials with the doors, so whole-material selection would move it.
"""

from hashlib import sha256
from typing import NamedTuple


class _Pose(NamedTuple):
    rotation: tuple[tuple[float, float, float], ...]
    offset: tuple[float, float, float]
    ranges: dict[int, tuple[int, int]]
    hidden: tuple[int, ...] = ()



# Suzuki · row-vector rotation and translation fitted to the opposite closed panel.
_SUZUKI = _Pose(
    (
        (0.6629742291679279, 0.0, 0.7486422185925607),
        (0.0, 1.0, 0.0),
        (-0.7486422185925607, 0.0, 0.6629742291679279),
    ),
    (0.8412519411589171, 0.0, -0.2586245955518178),
    {
        6: (40, 44), 31: (0, 6), 32: (0, 4), 34: (0, 48),
        74: (215, 234), 75: (0, 41), 76: (20, 44),
    },
)

# Sera · row-vector rotation and translation fitted to the opposite closed panel.
_SERA = _Pose(
    (
        (0.6998012450902297, 0.34910443091779, 0.6232209188431741),
        (-0.6953228069489359, 0.532854419822446, 0.4822783028629186),
        (-0.1637205286664345, -0.770838675462804, 0.6156324592676481),
    ),
    (0.8163884704626747, 0.5494557980588074, -0.5264764369741931),
    {
        30: (44, 92), 32: (18, 43), 50: (0, 72), 62: (0, 4),
        65: (0, 11), 66: (0, 20), 80: (0, 9), 81: (0, 9),
        82: (0, 14), 83: (0, 9), 84: (0, 18), 85: (0, 14),
        86: (0, 20), 87: (0, 27), 88: (0, 9), 89: (0, 4),
        90: (0, 4), 91: (0, 6), 94: (0, 21), 105: (0, 4),
    },
    # Extended supports and their markings pierce the closed skin. The
    # black shadow decal (alpha <= 59/255) renders as a solid patch.
    hidden=(54, 55, 92),
)

_REVISIONS = {
    "suzk0008": ("7d5ccb69dd754fc55a115fbb2278490fafcf4e49d5bd39deea26c5afc656f2fa", _SUZUKI),
    "toyt0043": ("b3c4482825dbea410d8567038c569b604f0350bc5383b537321d7db6c11156d7", _SERA),
}


def reviewed_pose(stem, raw):
    entry = _REVISIONS.get(stem)
    if entry and sha256(raw).hexdigest() == entry[0]:
        return entry[1]
    return None


def close_door(pose, primitive, positions, normals, indices):
    """Apply only to the reviewed body, leaving the original wheel nodes alone."""
    if primitive in pose.hidden:
        indices.clear()
        return
    if primitive not in pose.ranges:
        return
    start, end = pose.ranges[primitive]
    if end > len(positions) or len(normals) != len(positions):
        raise ValueError("Door range does not match the reviewed mesh")
    for i in range(0, len(indices), 3):
        if sum(start <= j < end for j in indices[i:i + 3]) not in (0, 3):
            raise ValueError("Door range cuts across an indexed triangle")
    for j in range(start, end):
        positions[j] = tuple(
            sum(pose.rotation[h][axis] * positions[j][h] for h in range(3)) + pose.offset[axis]
            for axis in range(3)
        )
        normals[j] = tuple(
            sum(pose.rotation[h][axis] * normals[j][h] for h in range(3))
            for axis in range(3)
        )
