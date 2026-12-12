"""Retain native wheel faces and fit tires and brakes in wheel-local space."""

from __future__ import annotations

import math


MAT_RUBBER = 2
MAT_TRIM = 3
MAT_ALLOY = 5
MAT_ROTOR = 6
MAT_CALIPER = 7
MAT_LIVERY = 11

# Primitive tuple layout matching `export_cars_3d.py`:
# (pos_list, nrm_list, uv_list, idx_list, rgba8, mat_kind, img_idx_or_none, clearcoat)
PrimTuple = tuple[
    list[tuple[float, float, float]],
    list[tuple[float, float, float]],
    list[tuple[float, float]],
    list[int],
    tuple[int, int, int, int],
    int,
    int | None,
    float,
]


def align_gt4_wheel_normals(prims: list[PrimTuple]) -> list[PrimTuple]:
    """Repair a mirrored axle component in GT4 previews before tangent generation.

    The tread still points radially outwards. On the sidewalls and spokes
    the Z component alone disagrees with the indexed faces. Use the whole
    wheel so thin spokes and inset surfaces keep their original smoothing.
    """
    # Left and right wheels have opposite winding. Compare both sidewalls
    # against the wheel centre instead. Only use the uncoated textured tire,
    # never a rim recess or a brake disc, to infer the source convention.
    sides = {-1: [], 1: []}
    for positions, normals, _, indices, _, kind, image, coat in prims:
        if kind != MAT_LIVERY or image is None or coat != 0:
            continue
        for index in set(indices):
            z, nz = positions[index][2], normals[index][2]
            if abs(z) > 1e-6 and abs(nz) > 0.75:
                side = 1 if z > 0 else -1
                sides[side].append(side * nz)
    if any(not values or sum(values) >= -0.75 * len(values) for values in sides.values()):
        return prims
    corrected = []
    for prim in prims:
        positions, normals, uv, indices, color, kind, image, coat = prim
        if kind in (MAT_ALLOY, MAT_LIVERY):
            normals = [(x, y, -z) for x, y, z in normals]
            prim = (positions, normals, uv, indices, color, kind, image, coat)
        corrected.append(prim)
    return corrected


def _normalize(v: tuple[float, float, float]) -> tuple[float, float, float]:
    l = math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
    return (v[0] / l, v[1] / l, v[2] / l) if l > 1e-8 else (0.0, 0.0, 1.0)


class _MeshBuf:
    """Lightweight indexed triangle accumulator for parametric hard-surface parts."""

    def __init__(self, mat_kind: int, rgba8: tuple[int, int, int, int], clearcoat: float):
        self.mat_kind = mat_kind
        self.rgba8 = rgba8
        self.clearcoat = clearcoat
        self.pos: list[tuple[float, float, float]] = []
        self.nrm: list[tuple[float, float, float]] = []
        self.uv: list[tuple[float, float]] = []
        self.idx: list[int] = []

    def add_quad_flat(
        self,
        p0: tuple[float, float, float],
        p1: tuple[float, float, float],
        p2: tuple[float, float, float],
        p3: tuple[float, float, float],
    ) -> None:
        e1 = (p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2])
        e2 = (p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2])
        fn = _normalize(
            (
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            )
        )
        base = len(self.pos)
        self.pos.extend((p0, p1, p2, p3))
        self.nrm.extend((fn, fn, fn, fn))
        self.uv.extend(((0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)))
        self.idx.extend((base, base + 1, base + 2, base, base + 2, base + 3))

    def add_box_oriented(
        self,
        origin: tuple[float, float, float],
        u_vec: tuple[float, float, float],
        v_vec: tuple[float, float, float],
        w_vec: tuple[float, float, float],
    ) -> None:
        """Adds an outward-oriented hexahedron spanned by `origin + (+/-0.5)u + (+/-0.5)v + (+/-0.5)w`."""

        def pt(su: float, sv: float, sw: float) -> tuple[float, float, float]:
            return (
                origin[0] + su * u_vec[0] + sv * v_vec[0] + sw * w_vec[0],
                origin[1] + su * u_vec[1] + sv * v_vec[1] + sw * w_vec[1],
                origin[2] + su * u_vec[2] + sv * v_vec[2] + sw * w_vec[2],
            )

        # Ensure (u x v) . w > 0 so faces point outward
        cx = u_vec[1] * v_vec[2] - u_vec[2] * v_vec[1]
        cy = u_vec[2] * v_vec[0] - u_vec[0] * v_vec[2]
        cz = u_vec[0] * v_vec[1] - u_vec[1] * v_vec[0]
        if cx * w_vec[0] + cy * w_vec[1] + cz * w_vec[2] < 0.0:
            v_vec = (-v_vec[0], -v_vec[1], -v_vec[2])

        c000 = pt(-0.5, -0.5, -0.5)
        c100 = pt(0.5, -0.5, -0.5)
        c110 = pt(0.5, 0.5, -0.5)
        c010 = pt(-0.5, 0.5, -0.5)
        c001 = pt(-0.5, -0.5, 0.5)
        c101 = pt(0.5, -0.5, 0.5)
        c111 = pt(0.5, 0.5, 0.5)
        c011 = pt(-0.5, 0.5, 0.5)

        self.add_quad_flat(c001, c101, c111, c011)  # +w
        self.add_quad_flat(c100, c000, c010, c110)  # -w
        self.add_quad_flat(c101, c100, c110, c111)  # +u
        self.add_quad_flat(c000, c001, c011, c010)  # -u
        self.add_quad_flat(c011, c111, c110, c010)  # +v
        self.add_quad_flat(c000, c100, c101, c001)  # -v

    def add_lathe_profile(
        self,
        profile_rz: list[tuple[float, float]],
        n_seg: int,
        side_sign: float,
    ) -> None:
        """Revolves a `(radius, z)` profile around the Z axis with smooth normals."""
        n_prof = len(profile_rz)
        ring_verts: list[list[int]] = []
        # Compute smooth 2D profile normals in (r, z)
        prof_n: list[tuple[float, float]] = []
        for pi in range(n_prof):
            p_prev = profile_rz[max(0, pi - 1)]
            p_next = profile_rz[min(n_prof - 1, pi + 1)]
            dr = p_next[0] - p_prev[0]
            dz = p_next[1] - p_prev[1]
            # Outward normal perpendicular to tangent (dr, dz)
            nr, nz = -dz * side_sign, dr * side_sign
            ln = math.hypot(nr, nz)
            prof_n.append((nr / ln, nz / ln) if ln > 1e-8 else (1.0, 0.0))

        for si in range(n_seg):
            ang = (2.0 * math.pi * si) / n_seg
            ca, sa = math.cos(ang), math.sin(ang)
            col: list[int] = []
            for pi, (r, z) in enumerate(profile_rz):
                nr, nz = prof_n[pi]
                col.append(len(self.pos))
                self.pos.append((r * ca, r * sa, z))
                self.nrm.append(_normalize((nr * ca, nr * sa, nz)))
                self.uv.append((si / n_seg, pi / max(1, n_prof - 1)))
            ring_verts.append(col)

        for si in range(n_seg):
            sn = (si + 1) % n_seg
            c0 = ring_verts[si]
            c1 = ring_verts[sn]
            for pi in range(n_prof - 1):
                i00, i01 = c0[pi], c0[pi + 1]
                i10, i11 = c1[pi], c1[pi + 1]
                if side_sign < 0.0:
                    self.idx.extend((i00, i10, i11, i00, i11, i01))
                else:
                    self.idx.extend((i00, i11, i10, i00, i01, i11))

    def to_prim(self) -> PrimTuple:
        return (
            self.pos,
            self.nrm,
            self.uv,
            self.idx,
            self.rgba8,
            self.mat_kind,
            None,
            self.clearcoat,
        )


def wheel_bounds(prims: list[PrimTuple]) -> tuple[tuple[float, float, float], float, float]:
    axes = list(zip(*(pt for pr in prims for pt in pr[0])))
    center = tuple((min(v) + max(v)) * 0.5 for v in axes)
    radius = max(math.hypot(x - center[0], y - center[1]) for x, y in zip(*axes[:2]))
    return center, radius, max(axes[2]) - min(axes[2])


def fit_wheel(prims: list[PrimTuple], target: list[PrimTuple]) -> list[PrimTuple]:
    """Fit the original assembly to a body donor's axle, without changing its face proportions."""
    (cx, cy, cz), r, w = wheel_bounds(prims)
    (tx, ty, tz), tr, tw = wheel_bounds(target)
    if min(r, w, tr, tw) <= 1e-6:
        raise ValueError("degenerate wheel bounds")
    radial, axial = tr / r, tw / w
    fitted = []
    for pos, nrm, *attrs in prims:
        points = [(tx + (x - cx) * radial, ty + (y - cy) * radial, tz + (z - cz) * axial) for x, y, z in pos]
        normals = [_normalize((x, y, z * radial / axial)) for x, y, z in nrm]
        fitted.append((points, normals, *attrs))
    return fitted


def profile_palette_wheel(node_id: int, prim: PrimTuple, radius: float, width: float) -> list[PrimTuple]:
    """Revolve a shallow dish under the GT1 face, keeping its actual hub and perimeter UVs.

    The source face is a fan in a shared body sheet. Find the fan geometrically,
    so reordered triangles and opposite axles retain their authored orientation.
    """
    pos, _, uv, indices, color, kind, image, coat = prim
    side = -1 if node_id in (1, 3) else 1
    if image is None or width <= 0 or radius <= 0:
        return [prim]
    rim = {}
    centers = set()
    for i in range(0, len(indices), 3):
        tri = indices[i : i + 3]
        if any(pos[k][2] * side < width * 0.49 for k in tri):
            continue
        for k in tri:
            x, y, _ = pos[k]
            r = math.hypot(x, y)
            if r < 0.01 * radius:
                centers.add(uv[k])
            elif r > 0.98 * radius:
                rim[math.atan2(y, x)] = uv[k]
    if len(centers) != 1 or len(rim) != 16:
        return [prim]

    hub = centers.pop()
    samples = sorted(rim.items())
    # A slight recess at the hub, a rounded shoulder and two tread channels.
    # No spoke layout, badge, cap, lug pattern or paint is generated.
    half = side * width / 2
    profile = [
        (0.08, 0.85),
        (0.24, 0.84),
        (0.55, 0.92),
        (0.68, 0.97),
        (0.79, 0.98),
        (0.89, 1.0),
        (0.95, 0.96),
        (0.985, 0.87),
        (1.0, 0.73),
        (1.0, 0.42),
        (0.989, 0.38),
        (1.0, 0.34),
        (1.0, -0.34),
        (0.989, -0.38),
        (1.0, -0.42),
        (1.0, -0.73),
        (0.985, -0.87),
        (0.95, -0.96),
        (0.88, -1.0),
        (0.001, -1.0),
    ]
    shoulder = 7
    wheel = _MeshBuf(kind, color, coat)
    wheel.add_lathe_profile([(r * radius, z * half) for r, z in profile], 64, side)
    # The supplied fan can be mirrored or rotated. Interpolate between its
    # actual UV samples, including the segment crossing the angle seam.
    stride = len(profile)
    for i in range(64):
        a = math.tau * i / 64
        a = (a - samples[0][0]) % math.tau + samples[0][0]
        j = max(k for k, (angle, _) in enumerate(samples) if angle <= a)
        lo, start = samples[j]
        hi, end = samples[(j + 1) % len(samples)]
        t = (a - lo) / ((hi - lo) % math.tau)
        edge = tuple(u + (v - u) * t for u, v in zip(start, end))
        for k, (fraction, _) in enumerate(profile):
            wheel.uv[i * stride + k] = tuple(c + fraction * (v - c) for c, v in zip(hub, edge))
    center = len(wheel.pos)
    wheel.pos.append((0.0, 0.0, 0.85 * half))
    wheel.uv.append(hub)
    wheel.nrm.append((0.0, 0.0, float(side)))
    for i in range(64):
        wheel.idx.extend((center, i * stride, ((i + side) % 64) * stride))
    # Keep the face artwork including painted sidewall lettering. Give the
    # tread its own opaque rubber surface rather than stretching the face over it.
    face, tread = [], []
    for i in range(0, len(wheel.idx), 3):
        tri = wheel.idx[i : i + 3]
        (face if center in tri or min(v % stride for v in tri) < shoulder else tread).extend(tri)

    def section(idx, rgba, material, texture, finish):
        remap = {v: i for i, v in enumerate(dict.fromkeys(idx))}
        return (
            [wheel.pos[v] for v in remap],
            [wheel.nrm[v] for v in remap],
            [wheel.uv[v] for v in remap],
            [remap[v] for v in idx],
            rgba,
            material,
            texture,
            finish,
        )

    return [section(face, color, kind, image, coat), section(tread, (22, 24, 28, 255), MAT_RUBBER, None, 0.0)]


def inset_brakes(node_id: int, prims: list[PrimTuple], radius: float, width: float):
    """Fit brakes behind open source rims only where there is axial clearance."""
    side_sign = -1.0 if node_id in (1, 3) else 1.0
    is_front = node_id in (1, 2)
    if any(pr[5] in (MAT_ROTOR, MAT_CALIPER) for pr in prims):
        return [], []
    r_rim = radius * 0.67
    r_hub = r_rim * 0.27
    z_in = -side_sign * width * 0.5
    back_z = z_in * 0.86
    face = [
        z * side_sign for pr in prims for x, y, z in pr[0] if 0.13 * radius < math.hypot(x, y) < r_rim * 0.9
    ]
    if not face or min(face) < -width * 0.12 or width < 0.12:
        return [], []
    z_rotor = side_sign * min(0.0, min(face) - 0.03)
    if side_sign * (z_rotor - back_z) <= 0.023:
        return [], []
    backing = _MeshBuf(MAT_TRIM, (24, 26, 30, 255), 0.15)
    backing.add_lathe_profile([(0.001, back_z), (r_rim, back_z)], 32, side_sign)
    # Vented brake disc rotor (`MAT_ROTOR`, rotates with wheel & glows under braking!)
    r_rotor = r_rim * 0.76
    rotor = _MeshBuf(MAT_ROTOR, (145, 150, 160, 255), 0.35)
    rotor.add_lathe_profile(
        [
            (r_hub * 0.94, z_rotor + side_sign * 0.012),
            (r_rotor * 0.54, z_rotor + side_sign * 0.014),
            (r_rotor * 0.57, z_rotor + side_sign * 0.009),
            (r_rotor * 0.60, z_rotor + side_sign * 0.011),
            (r_rotor * 0.97, z_rotor + side_sign * 0.011),
            (r_rotor, z_rotor + side_sign * 0.008),
            (r_rotor, z_rotor - side_sign * 0.011),
            (r_hub * 1.05, z_rotor - side_sign * 0.011),
        ],
        32,
        side_sign,
    )

    # Dark slot markings, swept back from the outer friction track.
    for slot in range(18):
        a = slot * math.tau / 18
        z = z_rotor + side_sign * 0.0115
        points = [
            (r_rotor * r * math.cos(a + t), r_rotor * r * math.sin(a + t), z)
            for r, t in ((0.69, 0), (0.925, 0.11), (0.925, 0.136), (0.69, 0.035))
        ]
        backing.add_quad_flat(*(points if side_sign > 0 else reversed(points)))

    # Stationary 4-piston curved brake caliper (`MAT_CALIPER`, node_id 5..=8, steered without spinning!)
    caliper = _MeshBuf(MAT_CALIPER, (195, 24, 24, 255), 0.75)
    cal_center_ang = 2.35 if is_front else 0.78
    r_cal = r_rotor * 0.84
    cal_rad = r_rotor * 0.28
    cal_w = 0.044
    for seg_off in (-0.20, 0.0, 0.20):
        ang = cal_center_ang + seg_off
        ca, sa = math.cos(ang), math.sin(ang)
        seg_len = r_rotor * (0.20 if seg_off == 0.0 else 0.16)
        seg_rad = cal_rad * (1.0 if seg_off == 0.0 else 0.86)
        caliper.add_box_oriented(
            (r_cal * ca, r_cal * sa, z_rotor),
            (-sa * seg_len, ca * seg_len, 0.0),
            (ca * seg_rad, sa * seg_rad, 0.0),
            (0.0, 0.0, cal_w),
        )

    return [backing.to_prim(), rotor.to_prim()], [caliper.to_prim()]
