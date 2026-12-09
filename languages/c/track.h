#ifndef FRANKENRACE_TRACK_H
#define FRANKENRACE_TRACK_H

#include <stdint.h>

#define TRACK_N 320
#define NUM_CP 6
#define MAX_KERBS 640
#define ROAD_HALF_W 88.0

typedef struct {
    int32_t idx;
    int32_t side;
} KerbSegment;

typedef struct {
    double pts_x[TRACK_N];
    double pts_y[TRACK_N];
    double tan_x[TRACK_N];
    double tan_y[TRACK_N];
    double norm_x[TRACK_N];
    double norm_y[TRACK_N];
    double curv[TRACK_N];
    double target_speed[TRACK_N];
    double total_len;
    double seg_len;
    double min_x, max_x, min_y, max_y;
    KerbSegment kerbs[MAX_KERBS];
    int32_t kerb_count;
} TrackData;

typedef struct {
    int32_t seg_idx;
    double s;
    double cx, cy;
    double tx, ty;
    double nx, ny;
    double lat;
} TrackQuery;

typedef struct {
    double x, y;
    double vx, vy;
    double angle;
    double ang_vel; /* radians per second */
    double speed;
    double half_length, half_width; /* world units */
    double center_offset; /* signed forward from CG to body center, world units */
    double mass_kg;
    int32_t pit_phase;
    int32_t is_player;
} CarCollisionBody;

typedef struct {
    double hit_x, hit_y;
    double strength;
    int32_t involves_player;
} CollisionSparkEvent;

typedef struct {
    double s;
    int32_t lap;
    int32_t next_cp;
    int32_t finished;
    int32_t finish_rank;
    double progress;
    int32_t rank;
} CarRankEntry;

typedef double (*CornerSpeedFn)(double kappa);

void c_track_build(TrackData *out, CornerSpeedFn corner_fn);
void c_track_query(const TrackData *t, double x, double y, int32_t hint_idx, TrackQuery *out);
void c_track_sample_at_s(const TrackData *t, double s, double lane_offset, double *x, double *y, double *angle);
int32_t c_resolve_car_collisions(CarCollisionBody *cars, int32_t count, CollisionSparkEvent *events, int32_t max_events);
void c_update_rankings(CarRankEntry *cars, int32_t count);

#endif
