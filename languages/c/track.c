#include "track.h"
#include <math.h>
#include <string.h>

#define PI 3.14159265358979323846
#define TAU 6.28318530717958647692
#define CTRL_COUNT 15
#define SUB_STEPS 40
#define RAW_COUNT (CTRL_COUNT * SUB_STEPS)

static const double CTRL_PTS[CTRL_COUNT][2] = {
    {80.0, 640.0},   {560.0, 640.0},  {980.0, 480.0},  {1160.0, 100.0},
    {960.0, -240.0}, {920.0, -580.0}, {660.0, -850.0}, {180.0, -880.0},
    {-140.0, -620.0},{-430.0, -480.0},{-820.0, -560.0},{-1120.0, -260.0},
    {-1120.0, 220.0},{-860.0, 560.0}, {-460.0, 640.0},
};

static const int32_t CP_INDICES[NUM_CP] = {0, 53, 107, 160, 213, 267};

static inline double clamp_d(double v, double lo, double hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

static inline double lerp_d(double a, double b, double t) {
    return a + (b - a) * t;
}

static inline double norm_angle(double a) {
    while (a > PI) a -= TAU;
    while (a < -PI) a += TAU;
    return a;
}

static void catmull_rom(
    const double p0[2], const double p1[2],
    const double p2[2], const double p3[2],
    double t, double *ox, double *oy
) {
    double t2 = t * t;
    double t3 = t2 * t;
    *ox = 0.5 * (2.0 * p1[0]
        + (-p0[0] + p2[0]) * t
        + (2.0 * p0[0] - 5.0 * p1[0] + 4.0 * p2[0] - p3[0]) * t2
        + (-p0[0] + 3.0 * p1[0] - 3.0 * p2[0] + p3[0]) * t3);
    *oy = 0.5 * (2.0 * p1[1]
        + (-p0[1] + p2[1]) * t
        + (2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1]) * t2
        + (-p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1]) * t3);
}

void c_track_build(TrackData *out, CornerSpeedFn corner_fn) {
    memset(out, 0, sizeof(*out));
    double raw_x[RAW_COUNT];
    double raw_y[RAW_COUNT];
    double cum[RAW_COUNT + 1];

    int idx = 0;
    for (int i = 0; i < CTRL_COUNT; i++) {
        const double *p0 = CTRL_PTS[(i - 1 + CTRL_COUNT) % CTRL_COUNT];
        const double *p1 = CTRL_PTS[i];
        const double *p2 = CTRL_PTS[(i + 1) % CTRL_COUNT];
        const double *p3 = CTRL_PTS[(i + 2) % CTRL_COUNT];
        for (int s = 0; s < SUB_STEPS; s++) {
            catmull_rom(p0, p1, p2, p3, (double)s / (double)SUB_STEPS, &raw_x[idx], &raw_y[idx]);
            idx++;
        }
    }

    cum[0] = 0.0;
    for (int i = 0; i < RAW_COUNT; i++) {
        int next = (i + 1) % RAW_COUNT;
        cum[i + 1] = cum[i] + hypot(raw_x[next] - raw_x[i], raw_y[next] - raw_y[i]);
    }
    out->total_len = cum[RAW_COUNT];
    out->seg_len = out->total_len / (double)TRACK_N;

    int j = 0;
    for (int k = 0; k < TRACK_N; k++) {
        double target = ((double)k / (double)TRACK_N) * out->total_len;
        while (j < RAW_COUNT - 1 && cum[j + 1] < target) j++;
        double sl = cum[j + 1] - cum[j];
        double t = sl > 0.0 ? (target - cum[j]) / sl : 0.0;
        int next = (j + 1) % RAW_COUNT;
        out->pts_x[k] = raw_x[j] + (raw_x[next] - raw_x[j]) * t;
        out->pts_y[k] = raw_y[j] + (raw_y[next] - raw_y[j]) * t;
    }

    for (int i = 0; i < TRACK_N; i++) {
        int prev = (i - 1 + TRACK_N) % TRACK_N;
        int next = (i + 1) % TRACK_N;
        double dx = out->pts_x[next] - out->pts_x[prev];
        double dy = out->pts_y[next] - out->pts_y[prev];
        double len = hypot(dx, dy);
        if (len == 0.0) len = 1.0;
        double tx = dx / len;
        double ty = dy / len;
        out->tan_x[i] = tx;
        out->tan_y[i] = ty;
        out->norm_x[i] = -ty;
        out->norm_y[i] = tx;
    }

    for (int i = 0; i < TRACK_N; i++) {
        int p = (i - 2 + TRACK_N) % TRACK_N;
        int n = (i + 2) % TRACK_N;
        double a1 = atan2(out->tan_y[p], out->tan_x[p]);
        double a2 = atan2(out->tan_y[n], out->tan_x[n]);
        out->curv[i] = norm_angle(a2 - a1) / (4.0 * out->seg_len);
    }

    for (int i = 0; i < TRACK_N; i++) {
        double max_abs_c = 0.0;
        for (int k = -2; k <= 6; k++) {
            double c = fabs(out->curv[(i + k + TRACK_N) % TRACK_N]);
            if (c > max_abs_c) max_abs_c = c;
        }
        out->target_speed[i] = corner_fn(max_abs_c);
    }

    for (int pass = 0; pass < 2; pass++) {
        for (int i = TRACK_N - 1; i >= 0; i--) {
            int next_idx = (i + 1) % TRACK_N;
            double v = out->target_speed[next_idx];
            double allowed = sqrt(v * v + 2.0 * 520.0 * out->seg_len);
            if (allowed < out->target_speed[i]) out->target_speed[i] = allowed;
        }
    }

    out->min_x = 1e9;
    out->max_x = -1e9;
    out->min_y = 1e9;
    out->max_y = -1e9;
    out->kerb_count = 0;
    for (int i = 0; i < TRACK_N; i++) {
        double px = out->pts_x[i];
        double py = out->pts_y[i];
        if (px < out->min_x) out->min_x = px;
        if (px > out->max_x) out->max_x = px;
        if (py < out->min_y) out->min_y = py;
        if (py > out->max_y) out->max_y = py;
        double c = out->curv[i];
        if (fabs(c) > 0.0017 && out->kerb_count < MAX_KERBS) {
            out->kerbs[out->kerb_count].idx = i;
            out->kerbs[out->kerb_count].side = c > 0.0 ? 1 : -1;
            out->kerb_count++;
        }
        double c_behind = out->curv[(i - 5 + TRACK_N) % TRACK_N];
        if (fabs(c_behind) > 0.0023 && out->kerb_count < MAX_KERBS) {
            out->kerbs[out->kerb_count].idx = i;
            out->kerbs[out->kerb_count].side = c_behind > 0.0 ? -1 : 1;
            out->kerb_count++;
        }
    }
}

static void find_closest(
    const TrackData *tr, double x, double y,
    int32_t start, int32_t count,
    int32_t *best_i, double *best_t, double *best_d2
) {
    for (int32_t step = 0; step < count; step++) {
        int32_t i = ((start + step) % TRACK_N + TRACK_N) % TRACK_N;
        int32_t next = (i + 1) % TRACK_N;
        double ax = tr->pts_x[i], ay = tr->pts_y[i];
        double abx = tr->pts_x[next] - ax;
        double aby = tr->pts_y[next] - ay;
        double ab2 = abx * abx + aby * aby;
        if (ab2 == 0.0) ab2 = 1.0;
        double t = clamp_d(((x - ax) * abx + (y - ay) * aby) / ab2, 0.0, 1.0);
        double cx = ax + abx * t;
        double cy = ay + aby * t;
        double d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
        if (d2 < *best_d2) {
            *best_d2 = d2;
            *best_i = i;
            *best_t = t;
        }
    }
}

void c_track_query(const TrackData *tr, double x, double y, int32_t hint_idx, TrackQuery *out) {
    int32_t best_i = 0;
    double best_t = 0.0;
    double best_d2 = 1e18;
    if (hint_idx >= 0) {
        find_closest(tr, x, y, hint_idx - 24, 49, &best_i, &best_t, &best_d2);
    }
    if (best_d2 > 240.0 * 240.0) {
        find_closest(tr, x, y, 0, TRACK_N, &best_i, &best_t, &best_d2);
    }
    int32_t next = (best_i + 1) % TRACK_N;
    double cx = lerp_d(tr->pts_x[best_i], tr->pts_x[next], best_t);
    double cy = lerp_d(tr->pts_y[best_i], tr->pts_y[next], best_t);
    double nx = lerp_d(tr->norm_x[best_i], tr->norm_x[next], best_t);
    double ny = lerp_d(tr->norm_y[best_i], tr->norm_y[next], best_t);
    double nlen = hypot(nx, ny);
    if (nlen == 0.0) nlen = 1.0;
    nx /= nlen;
    ny /= nlen;
    double s = (double)best_i + best_t;
    if (s >= (double)TRACK_N) s -= (double)TRACK_N;

    out->seg_idx = best_i;
    out->s = s;
    out->cx = cx;
    out->cy = cy;
    out->tx = ny;
    out->ty = -nx;
    out->nx = nx;
    out->ny = ny;
    out->lat = (x - cx) * nx + (y - cy) * ny;
}

void c_track_sample_at_s(
    const TrackData *tr, double s, double lane_offset,
    double *x, double *y, double *angle
) {
    double ws = fmod(s, (double)TRACK_N);
    if (ws < 0.0) ws += (double)TRACK_N;
    int32_t i = ((int32_t)floor(ws)) % TRACK_N;
    double t = ws - floor(ws);
    int32_t i2 = (i + 1) % TRACK_N;
    double cx = lerp_d(tr->pts_x[i], tr->pts_x[i2], t);
    double cy = lerp_d(tr->pts_y[i], tr->pts_y[i2], t);
    double nx = lerp_d(tr->norm_x[i], tr->norm_x[i2], t);
    double ny = lerp_d(tr->norm_y[i], tr->norm_y[i2], t);
    double nl = hypot(nx, ny);
    if (nl == 0.0) nl = 1.0;
    nx /= nl;
    ny /= nl;
    *x = cx + nx * lane_offset;
    *y = cy + ny * lane_offset;
    *angle = atan2(-nx, ny);
}

typedef struct {
    double x, y;
} ContactAxis;

static double dot_axis(ContactAxis a, ContactAxis b) {
    return a.x * b.x + a.y * b.y;
}

static ContactAxis perpendicular_axis(ContactAxis a) {
    return (ContactAxis){-a.y, a.x};
}

static double projected_radius(const CarCollisionBody *body, ContactAxis forward, ContactAxis axis) {
    return body->half_length * fabs(dot_axis(forward, axis))
        + body->half_width * fabs(dot_axis(perpendicular_axis(forward), axis));
}

static int clip_face(double v0, double v1, double limit, double *lo, double *hi) {
    if (v0 <= limit && v1 <= limit) return 1;
    if (v0 > limit && v1 > limit) return 0;
    double u = (limit - v0) / (v1 - v0);
    if (v0 > limit) *lo = fmax(*lo, u);
    else *hi = fmin(*hi, u);
    return *lo <= *hi;
}

/* Return the clipped midpoint and the vector from midpoint to one endpoint. */
static ContactAxis contact_offset(
    const CarCollisionBody *reference, ContactAxis ref_forward, const CarCollisionBody *incident,
    ContactAxis inc_forward, ContactAxis delta, ContactAxis normal, ContactAxis *half_segment
) {
    ContactAxis tangent = perpendicular_axis(normal);
    ContactAxis inc_side = perpendicular_axis(inc_forward);
    double f_dot = dot_axis(inc_forward, normal), s_dot = dot_axis(inc_side, normal);
    int end_face = fabs(f_dot) >= fabs(s_dot);
    ContactAxis face_axis = end_face ? inc_forward : inc_side;
    ContactAxis edge = end_face ? inc_side : inc_forward;
    double reach = end_face ? incident->half_length : incident->half_width;
    double edge_half = end_face ? incident->half_width : incident->half_length;
    if ((end_face ? f_dot : s_dot) > 0.0) reach = -reach;
    ContactAxis center = {delta.x + reach * face_axis.x, delta.y + reach * face_axis.y};

    double front = projected_radius(reference, ref_forward, normal);
    double side = projected_radius(reference, ref_forward, tangent);
    double center_n = dot_axis(center, normal), edge_n = edge_half * dot_axis(edge, normal);
    double center_t = dot_axis(center, tangent), edge_t = edge_half * dot_axis(edge, tangent);
    double lo = 0.0, hi = 1.0;
    double hit_n, hit_t;
    *half_segment = (ContactAxis){0.0, 0.0};
    if (clip_face(center_t - edge_t, center_t + edge_t, side, &lo, &hi)
        && clip_face(-center_t + edge_t, -center_t - edge_t, side, &lo, &hi)
        && clip_face(center_n - edge_n, center_n + edge_n, front, &lo, &hi)) {
        double u = lo + hi - 1.0;
        hit_t = center_t + u * edge_t;
        hit_n = 0.5 * (front + center_n + u * edge_n);
        double dn = (hi - lo) * 0.5 * edge_n;
        double dt = (hi - lo) * edge_t;
        *half_segment = (ContactAxis){dn * normal.x + dt * tangent.x,
                                     dn * normal.y + dt * tangent.y};
    } else {
        /* Fall back to the shared projected interval at degenerate boundaries. */
        double t = dot_axis(delta, tangent);
        double span = projected_radius(incident, inc_forward, tangent);
        hit_t = 0.5 * (fmax(-side, t - span) + fmin(side, t + span));
        hit_n = 0.5 * (front + dot_axis(delta, normal)
            - projected_radius(incident, inc_forward, normal));
    }
    return (ContactAxis){hit_n * normal.x + hit_t * tangent.x,
                         hit_n * normal.y + hit_t * tangent.y};
}

static double inverse_inertia(const CarCollisionBody *body, double inv_mass) {
    /* I = m (length^2 + width^2) / 12, expressed with half extents. */
    return 3.0 * inv_mass / (body->half_length * body->half_length
                           + body->half_width * body->half_width);
}

static const double CAR_RESTITUTION = 0.45;

/* Two unilateral normal constraints, with Poisson restitution limited
   by nonnegative post-impact speed at both ends. */
static double normal_pair(double u0, double u1, double k00, double k01, double k11,
                          double *j0, double *j1) {
    double det = k00 * k11 - k01 * k01;
    /* A nearly point-sized manifold lacks independent endpoint constraints. */
    if (det <= 1e-6 * k00 * k11) return -1.0;
    if (u0 >= 0.0 && u1 >= 0.0) return 0.0;
    double single0 = -u0 / k00;
    double single1 = -u1 / k11;
    if (single0 > 0.0 && u1 + k01 * single0 >= 0.0) {
        *j0 = single0;
        *j1 = 0.0;
    } else if (single1 > 0.0 && u0 + k01 * single1 >= 0.0) {
        *j0 = 0.0;
        *j1 = single1;
    } else {
        *j0 = fmax(0.0, (k01 * u1 - k11 * u0) / det);
        *j1 = fmax(0.0, (k01 * u0 - k00 * u1) / det);
    }
    double du0 = k00 * *j0 + k01 * *j1;
    double du1 = k01 * *j0 + k11 * *j1;
    /* Compression is dissipative. Expansion cannot make either endpoint close. */
    double expansion = 1.0 + CAR_RESTITUTION;
    if (du0 < 0.0) expansion = fmin(expansion, fmax(1.0, u0 / -du0));
    if (du1 < 0.0) expansion = fmin(expansion, fmax(1.0, u1 / -du1));
    *j0 *= expansion;
    *j1 *= expansion;
    return *j0 + *j1;
}

static int collidable(const CarCollisionBody *body) {
    return body->pit_phase <= 1 && body->half_length > 0.0 && body->half_width > 0.0
        && body->mass_kg > 0.0 && isfinite(body->mass_kg);
}

int32_t c_resolve_car_collisions(
    CarCollisionBody *cars, int32_t count,
    CollisionSparkEvent *events, int32_t max_events
) {
    int32_t ev_count = 0;
    for (int32_t i = 0; i < count; i++) {
        CarCollisionBody *a = &cars[i];
        if (!collidable(a)) continue;
        ContactAxis af = {cos(a->angle), sin(a->angle)};
        for (int32_t j = i + 1; j < count; j++) {
            CarCollisionBody *b = &cars[j];
            if (!collidable(b)) continue;
            ContactAxis bf = {cos(b->angle), sin(b->angle)};
            ContactAxis ao = {a->center_offset * af.x, a->center_offset * af.y};
            ContactAxis bo = {b->center_offset * bf.x, b->center_offset * bf.y};
            ContactAxis cg_delta = {b->x - a->x, b->y - a->y};
            /* SAT and face clipping use the geometric box centers. */
            ContactAxis delta = cg_delta;
            if (a->center_offset != 0.0 || b->center_offset != 0.0)
                delta = (ContactAxis){cg_delta.x + bo.x - ao.x, cg_delta.y + bo.y - ao.y};
            double reach = a->half_length + a->half_width + b->half_length + b->half_width;
            if (fabs(delta.x) >= reach || fabs(delta.y) >= reach) continue;

            ContactAxis axes[4] = {af, perpendicular_axis(af), bf, perpendicular_axis(bf)};
            ContactAxis normal = af;
            ContactAxis rel_v = {b->vx - a->vx, b->vy - a->vy};
            double depth = INFINITY;
            int reference_a = 1;
            // Each rectangle contributes two face normals. Center distance gives
            // the translation to separate even when one projection contains the other.
            for (int k = 0; k < 4; k++) {
                ContactAxis axis = axes[k];
                double d = dot_axis(delta, axis);
                double a_radius = projected_radius(a, af, axis);
                double b_radius = projected_radius(b, bf, axis);
                double overlap = a_radius + b_radius - fabs(d);
                if (overlap < depth) {
                    depth = overlap;
                    reference_a = k < 2;
                    normal = d < 0.0 || (d == 0.0 && dot_axis(rel_v, axis) > 0.0)
                        ? (ContactAxis){-axis.x, -axis.y} : axis;
                }
                if (depth <= 0.0) break;
            }
            if (depth <= 0.0 || !isfinite(depth)) continue;

            double a_inv_mass = 1.0 / a->mass_kg;
            double b_inv_mass = 1.0 / b->mass_kg;
            double inv_mass_sum = a_inv_mass + b_inv_mass;
            ContactAxis r_a, half_segment;
            if (reference_a) {
                r_a = contact_offset(a, af, b, bf, delta, normal, &half_segment);
            } else {
                ContactAxis r = contact_offset(b, bf, a, af, (ContactAxis){-delta.x, -delta.y},
                                               (ContactAxis){-normal.x, -normal.y}, &half_segment);
                r_a = (ContactAxis){delta.x + r.x, delta.y + r.y};
            }
            /* Convert the clipped point to CG-relative impulse arms. */
            if (a->center_offset != 0.0) {
                r_a.x += ao.x;
                r_a.y += ao.y;
            }
            ContactAxis r_b = {r_a.x - cg_delta.x, r_a.y - cg_delta.y};
            // r cross n is both the torque lever and the yaw contribution to
            // the contact's normal velocity.
            double lever_a = dot_axis(perpendicular_axis(r_a), normal);
            double lever_b = dot_axis(perpendicular_axis(r_b), normal);
            double rel_vn = dot_axis(rel_v, normal) + b->ang_vel * lever_b - a->ang_vel * lever_a;
            double a_inv_inertia = inverse_inertia(a, a_inv_mass);
            double b_inv_inertia = inverse_inertia(b, b_inv_mass);
            double dl = dot_axis(perpendicular_axis(half_segment), normal);
            double va0 = lever_a - dl, va1 = lever_a + dl;
            double vb0 = lever_b - dl, vb1 = lever_b + dl;
            double dv = (b->ang_vel - a->ang_vel) * dl;
            double u0 = rel_vn - dv, u1 = rel_vn + dv;
            double k00 = inv_mass_sum + va0 * va0 * a_inv_inertia + vb0 * vb0 * b_inv_inertia;
            double k11 = inv_mass_sum + va1 * va1 * a_inv_inertia + vb1 * vb1 * b_inv_inertia;
            double k01 = inv_mass_sum + va0 * va1 * a_inv_inertia + vb0 * vb1 * b_inv_inertia;
            double j0 = 0.0, j1 = 0.0;
            double impulse = normal_pair(u0, u1, k00, k01, k11, &j0, &j1);
            double cop = 0.0;
            if (impulse > 0.0) cop = (j1 - j0) / impulse;
            double speed_n = impulse < 0.0 ? rel_vn : fmin(u0, u1);
            double strength = clamp_d(-speed_n / 280.0, 0.0, 1.0);
            if (strength > 0.12 && ev_count < max_events) {
                events[ev_count].hit_x = a->x + r_a.x + cop * half_segment.x;
                events[ev_count].hit_y = a->y + r_a.y + cop * half_segment.y;
                events[ev_count].strength = strength;
                events[ev_count].involves_player = (a->is_player || b->is_player) ? 1 : 0;
                ev_count++;
            }

            double correction = depth / inv_mass_sum;
            a->x -= normal.x * (correction * a_inv_mass);
            a->y -= normal.y * (correction * a_inv_mass);
            b->x += normal.x * (correction * b_inv_mass);
            b->y += normal.y * (correction * b_inv_mass);

            if (impulse < 0.0) {
                if (rel_vn >= 0.0) continue;
                double kn = inv_mass_sum + lever_a * lever_a * a_inv_inertia
                    + lever_b * lever_b * b_inv_inertia;
                impulse = -(1.0 + CAR_RESTITUTION) * rel_vn / kn;
                j0 = impulse;
                va0 = lever_a;
                vb0 = lever_b;
            }
            if (impulse == 0.0) continue;
            a->ang_vel -= (j0 * va0 + j1 * va1) * a_inv_inertia;
            b->ang_vel += (j0 * vb0 + j1 * vb1) * b_inv_inertia;
            a->vx -= normal.x * (impulse * a_inv_mass);
            a->vy -= normal.y * (impulse * a_inv_mass);
            b->vx += normal.x * (impulse * b_inv_mass);
            b->vy += normal.y * (impulse * b_inv_mass);
            a->speed = hypot(a->vx, a->vy);
            b->speed = hypot(b->vx, b->vy);
        }
    }
    return ev_count;
}

void c_update_rankings(CarRankEntry *cars, int32_t count) {
    for (int32_t i = 0; i < count; i++) {
        CarRankEntry *c = &cars[i];
        if (c->finished) {
            c->progress = 10000.0 - (double)c->finish_rank;
        } else {
            int32_t cleared = (c->lap - 1) * NUM_CP + ((c->next_cp == 0 ? NUM_CP : c->next_cp) - 1);
            int32_t prev_cp = CP_INDICES[(c->next_cp + NUM_CP - 1) % NUM_CP];
            int32_t next_cp = CP_INDICES[c->next_cp];
            int32_t span = (next_cp - prev_cp + TRACK_N) % TRACK_N;
            if (span == 0) span = 53;
            double d = fmod(c->s - (double)prev_cp + (double)TRACK_N, (double)TRACK_N);
            if (d > (double)TRACK_N * 0.65) d -= (double)TRACK_N;
            c->progress = (double)cleared + clamp_d(d / (double)span, -0.49, 0.999);
        }
    }

    int32_t order[16];
    for (int32_t i = 0; i < count && i < 16; i++) order[i] = i;
    for (int32_t i = 0; i < count && i < 16; i++) {
        for (int32_t j = i + 1; j < count && j < 16; j++) {
            if (cars[order[j]].progress > cars[order[i]].progress) {
                int32_t tmp = order[i];
                order[i] = order[j];
                order[j] = tmp;
            }
        }
    }
    for (int32_t r = 0; r < count && r < 16; r++) {
        cars[order[r]].rank = r + 1;
    }
}
