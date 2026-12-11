#!/usr/bin/env python3
"""Parametric 3D wheel, tire, vented brake rotor, and stationary caliper generator.

Generates high-poly, pivot-centered assemblies matching `CarNodeRange` in
`crates/frankenrace-render3d/src/asset_format.rs`:
- `node_id 1..=4`: `[FL, FR, RL, RR]` rotating + steering assembly
  (profiled 40-seg tire `MAT_RUBBER`, multi-spoke alloy/chrome rim `MAT_ALLOY`/`MAT_CHROME`,
   central lug nuts, and vented brake rotor `MAT_ROTOR`).
- `node_id 5..=8`: `[FL, FR, RL, RR]` stationary 4-piston brake caliper (`MAT_CALIPER`)
  sharing the exact wheel pivot so `renderer.rs` steers front calipers without spinning them.
"""

from __future__ import annotations

import math
import re
from typing import Iterable

MAT_RUBBER = 2
MAT_TRIM = 3
MAT_CHROME = 4
MAT_ALLOY = 5
MAT_ROTOR = 6
MAT_CALIPER = 7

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


def _parse_year(year: int | str | None, text: str) -> int | None:
    if isinstance(year, int):
        return year
    for src in (str(year or ""), text):
        m = re.search(r"\b(19\d\d|20\d\d)\b", src)
        if m:
            return int(m.group(1))
        m2 = re.search(r"'(\d\d)\b", src)
        if m2:
            yy = int(m2.group(1))
            return 1900 + yy if yy >= 30 else 2000 + yy
    return None


def select_wheel_style(car_id: str, car_name: str = "", year: int | str | None = None) -> str:
    """Deterministically picks one of 6 era/make-appropriate rim styles."""
    lo = f"{car_id} {car_name}".lower()
    yr = _parse_year(year, lo)
    if yr is not None and yr < 1978:
        if any(k in lo for k in ("camaro", "chevelle", "charger", "challenger", "mustang", "cobra", "corvette", "cuda", "gto", "firebird", "belair", "thunderbird")):
            return "muscle_5"
        return "vintage_dish"
    if any(k in lo for k in ("bbs", "bmw", "m3", "m5", "porsche", "ruf", "golf", "golfr32", "audi", "sl65", "amg", "merc", "dtm", "touring")):
        return "mesh_12"
    if any(k in lo for k in ("skyline", "nr32", "niss", "supra", "nsx", "hnsx", "rx7", "rx-7", "a_a7r", "350z", "evo", "impreza", "wrx", "silvia", "s15", "integra", "civic")):
        return "jdm_6"
    if any(k in lo for k in ("camaro", "chevelle", "mustang", "viper", "corvette", "challenger", "charger", "ford_gt", "ford0006")):
        return "classic_5"
    if yr is not None and yr >= 2003:
        return "split_y_10"
    return "classic_5"


def measure_wheel_bounds(prims: Iterable[PrimTuple]) -> tuple[float, float]:
    """Measures raw `(tire_radius_m, tire_width_m)` from a wheel's centered vertex cloud."""
    max_r = 0.0
    zs: list[float] = []
    for s_pos, *_rest in prims:
        for x, y, z in s_pos:
            r = math.hypot(x, y)
            if r > max_r:
                max_r = r
            zs.append(z)
    if max_r <= 0.05 or not zs:
        return (0.33, 0.23)
    width = max(0.12, min(0.42, max(zs) - min(zs)))
    radius = max(0.18, min(0.55, max_r))
    return (radius, width)


def clamp_wheel_for_arch(
    pivot: tuple[float, float, float],
    radius: float,
    width: float,
    body_prims: list[PrimTuple],
) -> tuple[float, float]:
    """Probes `body_prims` near the wheel arch to guard against fender clipping."""
    px, py, pz = pivot
    min_arch_dist = radius * 1.5
    hits = 0
    for s_pos, *_rest in body_prims:
        for x, y, z in s_pos:
            dx = x - px
            dy = y - py
            if dy > 0.02 and abs(dx) < radius * 1.15 and abs(z - pz) < width * 0.65:
                d = math.hypot(dx, dy)
                if 0.65 * radius < d < radius * 1.35:
                    hits += 1
                    if d < min_arch_dist:
                        min_arch_dist = d
    if hits >= 3:
        safe_r = max(0.88 * radius, min(radius, min_arch_dist * 0.965))
    else:
        safe_r = radius
    safe_w = min(width, safe_r * 1.15)
    return (safe_r, safe_w)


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
        fn = _normalize((
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ))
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


def _add_spoke_beam(
    buf: _MeshBuf,
    angle_rad: float,
    r_inner: float,
    r_outer: float,
    w_inner: float,
    w_outer: float,
    z_inner: float,
    z_outer: float,
    thickness: float,
    side_sign: float,
) -> None:
    """Adds a 3D tapered beveled spoke beam from `r_inner` to `r_outer`."""
    ca, sa = math.cos(angle_rad), math.sin(angle_rad)
    tx, ty = -sa, ca  # Tangential unit vector
    p_in = (r_inner * ca, r_inner * sa, z_inner)
    p_out = (r_outer * ca, r_outer * sa, z_outer)

    def section(p: tuple[float, float, float], width: float) -> list[tuple[float, float, float]]:
        hw, ht = width * 0.5, thickness * 0.5
        bevel = min(hw * 0.30, ht * 0.42)
        # Two shoulder facets catch highlights independently of the machined face.
        return [(p[0] + tx * t, p[1] + ty * t, p[2] + side_sign * z)
                for t, z in ((-hw + bevel, ht), (hw - bevel, ht),
                             (hw, ht - bevel), (hw, -ht), (-hw, -ht), (-hw, ht - bevel))]

    inner, outer = section(p_in, w_inner), section(p_out, w_outer)
    for i in range(len(inner)):
        a, b = (i - 1, i) if side_sign > 0 else (i, i - 1)
        buf.add_quad_flat(inner[a], outer[a], outer[b], inner[b])


def generate_wheel_assembly(
    node_id: int,
    radius: float,
    width: float,
    style: str,
) -> tuple[list[PrimTuple], list[PrimTuple]]:
    """Generates `(rotating_wheel_prims, stationary_caliper_prims)` centered at `(0, 0, 0)`.

    `node_id` is in `1..=4` (`FL=1, FR=2, RL=3, RR=4`).
    """
    side_sign = -1.0 if node_id in (1, 3) else 1.0
    is_front = node_id in (1, 2)
    hw = width * 0.5
    r_rim = radius * 0.72
    r_lip = r_rim * 0.96
    r_hub = r_rim * 0.27
    z_out = side_sign * hw
    z_in = -side_sign * hw

    # 1. Profiled 40-segment tire (MAT_RUBBER)
    tire = _MeshBuf(MAT_RUBBER, (22, 24, 28, 255), 0.0)
    tire_prof = [
        (r_rim * 0.94, z_out * 0.80),
        (r_rim * 1.01, z_out * 0.92),
        (radius * 0.758, z_out * 0.946),
        (radius * 0.772, z_out * 0.984),
        (radius * 0.787, z_out * 0.965),
        (radius * 0.86, z_out),
        (radius * 0.921, z_out * 0.98),
        (radius * 0.946, z_out * 0.94),
        (radius * 0.962, z_out * 0.942),
        (radius * 0.995, z_out * 0.84),
        (radius * 1.00, 0.0),
        (radius * 0.995, z_in * 0.84),
        (radius * 0.955, z_in * 0.95),
        (radius * 0.86, z_in * 1.00),
        (r_rim * 1.01, z_in * 0.92),
        (r_rim * 0.94, z_in * 0.80),
    ]
    tire.add_lathe_profile(tire_prof, 40, side_sign)

    # 2. Rim barrel + machined lip + inner wheel well cap
    lip_mat = MAT_CHROME if style in ("mesh_12", "muscle_5", "vintage_dish") else MAT_ALLOY
    lip = _MeshBuf(lip_mat, (215, 222, 232, 255), 0.65)
    lip_prof = [
        (r_rim * 0.895, z_in * 0.76),
        (r_rim * 0.895, z_out * 0.63),
        (r_rim * 0.913, z_out * 0.72),
        (r_rim * 0.934, z_out * 0.74),
        (r_rim * 0.946, z_out * 0.88),
        (r_rim * 0.963, z_out * 0.945),
        (r_rim * 1.003, z_out * 0.948),
        (r_rim * 1.017, z_out * 0.91),
    ]
    lip.add_lathe_profile(lip_prof, 40, side_sign)

    # Dark inner wheel-well backing disc behind the rotor
    backing = _MeshBuf(MAT_TRIM, (24, 26, 30, 255), 0.15)
    back_z = z_in * 0.62
    backing.add_lathe_profile(
        [(0.02, back_z), (r_rim * 0.91, back_z), (r_rim * 0.91, z_in * 0.82)],
        24,
        side_sign,
    )

    # 3. Sculpted alloy spokes + center hub + 5 chrome lug nuts
    spoke_rgb = (206, 178, 92, 255) if style == "mesh_12" else (210, 216, 226, 255)
    spokes = _MeshBuf(MAT_ALLOY, spoke_rgb, 0.58)
    z_spoke_out = z_out * (0.74 if style in ("jdm_6", "split_y_10", "classic_5") else 0.60)
    z_spoke_in = z_out * 0.54
    spokes.add_lathe_profile(
        [
            (0.01, z_spoke_in + side_sign * 0.012),
            (r_hub * 0.92, z_spoke_in + side_sign * 0.010),
            (r_hub * 1.05, z_spoke_in - side_sign * 0.018),
            (0.01, z_spoke_in - side_sign * 0.020),
        ],
        20,
        side_sign,
    )

    if style == "jdm_6":
        for si in range(6):
            ang = (2.0 * math.pi * si) / 6.0
            _add_spoke_beam(spokes, ang, r_hub * 0.82, r_lip, r_rim * 0.17, r_rim * 0.14, z_spoke_in, z_spoke_out, 0.024, side_sign)
    elif style == "split_y_10":
        r_fork = r_hub + (r_lip - r_hub) * 0.32
        for si in range(5):
            base_a = (2.0 * math.pi * si) / 5.0
            _add_spoke_beam(spokes, base_a, r_hub * 0.80, r_fork, r_rim * 0.16, r_rim * 0.14, z_spoke_in, z_spoke_out * 0.90, 0.022, side_sign)
            for sub in (-0.21, 0.21):
                p0 = (r_fork * 0.96 * math.cos(base_a), r_fork * 0.96 * math.sin(base_a))
                p1 = (r_lip * math.cos(base_a + sub), r_lip * math.sin(base_a + sub))
                dx, dy = p1[0] - p0[0], p1[1] - p0[1]
                seg_len = math.hypot(dx, dy)
                ux, uy = dx / seg_len, dy / seg_len
                tx, ty = -uy, ux
                hw_b = r_rim * 0.048
                # Oriented tapered arm from fork to outer lip
                a0 = (p0[0] - tx * hw_b, p0[1] - ty * hw_b, z_spoke_out * 0.92)
                a1 = (p0[0] + tx * hw_b, p0[1] + ty * hw_b, z_spoke_out * 0.92)
                b0 = (p1[0] - tx * hw_b * 0.85, p1[1] - ty * hw_b * 0.85, z_spoke_out)
                b1 = (p1[0] + tx * hw_b * 0.85, p1[1] + ty * hw_b * 0.85, z_spoke_out)
                c0 = (a0[0], a0[1], z_spoke_in * 0.92)
                c1 = (a1[0], a1[1], z_spoke_in * 0.92)
                d0 = (b0[0], b0[1], z_spoke_in * 0.96)
                d1 = (b1[0], b1[1], z_spoke_in * 0.96)
                if side_sign > 0.0:
                    spokes.add_quad_flat(a0, b0, b1, a1)
                    spokes.add_quad_flat(a1, b1, d1, c1)
                    spokes.add_quad_flat(c1, d1, d0, c0)
                    spokes.add_quad_flat(c0, d0, b0, a0)
                else:
                    spokes.add_quad_flat(a0, a1, b1, b0)
                    spokes.add_quad_flat(a1, c1, d1, b1)
                    spokes.add_quad_flat(c1, c0, d0, d1)
                    spokes.add_quad_flat(c0, a0, b0, d0)
    elif style == "mesh_12":
        for si in range(6):
            base_a = (2.0 * math.pi * si) / 6.0
            for sub in (-0.18, 0.18):
                _add_spoke_beam(spokes, base_a + sub, r_hub * 0.78, r_lip, r_rim * 0.065, r_rim * 0.055, z_spoke_in, z_spoke_out, 0.018, side_sign)
    elif style == "muscle_5":
        for si in range(5):
            ang = (2.0 * math.pi * si) / 5.0
            _add_spoke_beam(spokes, ang, r_hub * 0.85, r_lip * 0.96, r_rim * 0.22, r_rim * 0.18, z_spoke_in, z_spoke_out * 0.92, 0.026, side_sign)
    elif style == "vintage_dish":
        spokes.add_lathe_profile(
            [(r_hub * 0.8, z_spoke_out), (r_lip * 0.92, z_spoke_out * 0.88), (r_lip * 0.92, z_spoke_out * 0.76), (r_hub * 0.8, z_spoke_out * 0.80)],
            28,
            side_sign,
        )
        for si in range(8):
            ang = (2.0 * math.pi * si) / 8.0
            _add_spoke_beam(spokes, ang, r_hub * 0.95, r_lip * 0.90, r_rim * 0.10, r_rim * 0.10, z_spoke_out * 0.92, z_spoke_out * 0.96, 0.016, side_sign)
    else:  # classic_5
        for si in range(5):
            ang = (2.0 * math.pi * si) / 5.0
            _add_spoke_beam(spokes, ang, r_hub * 0.82, r_lip, r_rim * 0.19, r_rim * 0.13, z_spoke_in, z_spoke_out, 0.024, side_sign)

    # Center cap & 5 chrome lug nuts
    chrome_detail = _MeshBuf(MAT_CHROME, (230, 236, 245, 255), 0.75)
    chrome_detail.add_lathe_profile(
        [(0.005, z_spoke_in + side_sign * 0.020), (r_hub * 0.42, z_spoke_in + side_sign * 0.018), (r_hub * 0.46, z_spoke_in + side_sign * 0.002)],
        16,
        side_sign,
    )
    r_lug = r_hub * 0.68
    for li in range(5):
        la = (2.0 * math.pi * li) / 5.0
        lx, ly = r_lug * math.cos(la), r_lug * math.sin(la)
        lug_s = r_rim * 0.055
        chrome_detail.add_box_oriented(
            (lx, ly, z_spoke_in + side_sign * 0.012),
            (lug_s, 0.0, 0.0),
            (0.0, lug_s, 0.0),
            (0.0, 0.0, 0.018),
        )

    # 4. Vented brake disc rotor (`MAT_ROTOR`, rotates with wheel & glows under braking!)
    r_rotor = r_rim * 0.76
    z_rotor = z_out * 0.18
    rotor = _MeshBuf(MAT_ROTOR, (145, 150, 160, 255), 0.35)
    rotor.add_lathe_profile(
        [
            (r_hub * 0.94, z_spoke_in),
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
        points = [(r_rotor * r * math.cos(a + t), r_rotor * r * math.sin(a + t), z)
                  for r, t in ((0.69, 0), (0.925, 0.11), (0.925, 0.136), (0.69, 0.035))]
        backing.add_quad_flat(*(points if side_sign > 0 else reversed(points)))

    # 5. Stationary 4-piston curved brake caliper (`MAT_CALIPER`, node_id 5..=8, steered without spinning!)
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

    rotating_prims = [
        tire.to_prim(),
        lip.to_prim(),
        backing.to_prim(),
        spokes.to_prim(),
        chrome_detail.to_prim(),
        rotor.to_prim(),
    ]
    caliper_prims = [caliper.to_prim()]
    return rotating_prims, caliper_prims
