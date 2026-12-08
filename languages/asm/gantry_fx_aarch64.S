// Frankenrace Native ARM64 Assembly Kernels (macOS / Linux aarch64)
// Handles gantry lamp bit-packing, ordinal suffix indexing, skid-mark fade,
// and particle kinematic integration.

.text
.p2align 2

#if defined(__APPLE__)
#define SYM(name) _##name
#else
#define SYM(name) name
#endif

// int asm_pack_gantry_lamps(int red_mask, int green)
// Returns bits 0..2 = popcount(red_mask & 7), bit 3 = (green != 0 ? 1 : 0)
.globl SYM(asm_pack_gantry_lamps)
SYM(asm_pack_gantry_lamps):
    and     w2, w0, #1
    ubfx    w3, w0, #1, #1
    add     w2, w2, w3
    ubfx    w3, w0, #2, #1
    add     w2, w2, w3
    cmp     w1, #0
    cset    w3, ne
    orr     w0, w2, w3, lsl #3
    ret

// int asm_ordinal_suffix_idx(int rank)
// Returns 0="st", 1="nd", 2="rd", 3="th"
.globl SYM(asm_ordinal_suffix_idx)
SYM(asm_ordinal_suffix_idx):
    cmp     w0, #1
    b.eq    L_st
    cmp     w0, #2
    b.eq    L_nd
    cmp     w0, #3
    b.eq    L_rd
    mov     w0, #3
    ret
L_st:
    mov     w0, #0
    ret
L_nd:
    mov     w0, #1
    ret
L_rd:
    mov     w0, #2
    ret

// void asm_step_skids(float *skids, int count, float dt)
// Each skid is 6 floats: [x1, y1, x2, y2, alpha, age] (24 bytes)
.globl SYM(asm_step_skids)
SYM(asm_step_skids):
    cbz     w1, L_skids_done
    movi    v4.2s, #0
    fmov    s5, #5.0
    ldr     s6, L_fade_rate
    fmul    s6, s0, s6          // fade = dt * 0.11
L_skid_loop:
    ldr     s1, [x0, #16]       // alpha
    fcmp    s1, #0.0
    b.le    L_skid_next
    ldr     s2, [x0, #20]       // age
    fadd    s2, s2, s0          // age += dt
    str     s2, [x0, #20]
    fcmp    s2, s5              // age > 5.0?
    b.le    L_skid_next
    fsub    s1, s1, s6          // alpha -= dt * 0.11
    fmaxnm  s1, s1, s4          // max(0.0, alpha)
    str     s1, [x0, #16]
L_skid_next:
    add     x0, x0, #24
    subs    w1, w1, #1
    b.ne    L_skid_loop
L_skids_done:
    ret

// int asm_step_particle(float *p, float dt, float drag_mul)
// Particle layout: [x, y, vx, vy, size, life, max_life, color_id]
// Returns 1 if alive, 0 if expired.
.globl SYM(asm_step_particle)
SYM(asm_step_particle):
    ldr     s2, [x0, #20]       // life
    fsub    s2, s2, s0          // life -= dt
    str     s2, [x0, #20]
    fcmp    s2, #0.0
    b.gt    L_part_alive
    mov     w0, #0
    ret
L_part_alive:
    ldr     s3, [x0, #0]        // x
    ldr     s4, [x0, #4]        // y
    ldr     s5, [x0, #8]        // vx
    ldr     s6, [x0, #12]       // vy
    fmadd   s3, s5, s0, s3      // x += vx * dt
    fmadd   s4, s6, s0, s4      // y += vy * dt
    fmul    s5, s5, s1          // vx *= drag_mul
    fmul    s6, s6, s1          // vy *= drag_mul
    str     s3, [x0, #0]
    str     s4, [x0, #4]
    str     s5, [x0, #8]
    str     s6, [x0, #12]
    ldr     s7, [x0, #16]       // size
    fmov    s2, #7.0
    fmadd   s7, s0, s2, s7      // size += dt * 7.0
    str     s7, [x0, #16]
    mov     w0, #1
    ret

.p2align 2
L_fade_rate:
    .float 0.11
