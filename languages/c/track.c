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

int32_t c_resolve_car_collisions(
    CarCollisionBody *cars, int32_t count,
    CollisionSparkEvent *events, int32_t max_events
) {
    int32_t ev_count = 0;
    for (int32_t i = 0; i < count; i++) {
        for (int32_t j = i + 1; j < count; j++) {
            CarCollisionBody *a = &cars[i];
            CarCollisionBody *b = &cars[j];
            if (a->pit_phase > 1 || b->pit_phase > 1) continue;
            if (hypot(b->x - a->x, b->y - a->y) > 52.0) continue;

            double afx = cos(a->angle), afy = sin(a->angle);
            double bfx = cos(b->angle), bfy = sin(b->angle);
            double a_pts[2][2] = {
                {a->x + afx * 11.0, a->y + afy * 11.0},
                {a->x - afx * 11.0, a->y - afy * 11.0},
            };
            double b_pts[2][2] = {
                {b->x + bfx * 11.0, b->y + bfy * 11.0},
                {b->x - bfx * 11.0, b->y - bfy * 11.0},
            };

            double min_d = 1e9;
            double best_nx = 1.0, best_ny = 0.0;
            double hit_x = (a->x + b->x) * 0.5;
            double hit_y = (a->y + b->y) * 0.5;
            for (int p = 0; p < 2; p++) {
                for (int q = 0; q < 2; q++) {
                    double sx = b_pts[q][0] - a_pts[p][0];
                    double sy = b_pts[q][1] - a_pts[p][1];
                    double d = hypot(sx, sy);
                    if (d < min_d) {
                        min_d = d;
                        if (d > 0.001) {
                            best_nx = sx / d;
                            best_ny = sy / d;
                        }
                        hit_x = (a_pts[p][0] + b_pts[q][0]) * 0.5;
                        hit_y = (a_pts[p][1] + b_pts[q][1]) * 0.5;
                    }
                }
            }

            const double min_sep = 23.5;
            if (min_d >= min_sep) continue;
            double overlap = (min_sep - min_d) * 0.52;
            a->x -= best_nx * overlap;
            a->y -= best_ny * overlap;
            b->x += best_nx * overlap;
            b->y += best_ny * overlap;

            double rel_vn = (b->vx - a->vx) * best_nx + (b->vy - a->vy) * best_ny;
            if (rel_vn >= 0.0) continue;
            double imp = -1.45 * rel_vn * 0.5;
            a->vx -= best_nx * imp;
            a->vy -= best_ny * imp;
            b->vx += best_nx * imp;
            b->vy += best_ny * imp;
            a->speed = hypot(a->vx, a->vy);
            b->speed = hypot(b->vx, b->vy);

            double strength = clamp_d(-rel_vn / 280.0, 0.0, 1.0);
            if (strength > 0.12 && ev_count < max_events) {
                events[ev_count].hit_x = hit_x;
                events[ev_count].hit_y = hit_y;
                events[ev_count].strength = strength;
                events[ev_count].involves_player = (a->is_player || b->is_player) ? 1 : 0;
                ev_count++;
            }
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
