// Frankenrace Native x86_64 Assembly Kernels (System V ABI: Linux / macOS x86_64)
.intel_syntax noprefix
.text
.p2align 4

#if defined(__APPLE__)
#define SYM(name) _##name
#else
#define SYM(name) name
#endif

.globl SYM(asm_pack_gantry_lamps)
SYM(asm_pack_gantry_lamps):
    mov     eax, edi
    and     eax, 1
    mov     ecx, edi
    shr     ecx, 1
    and     ecx, 1
    add     eax, ecx
    shr     edi, 2
    and     edi, 1
    add     eax, edi
    test    esi, esi
    setne   cl
    movzx   ecx, cl
    shl     ecx, 3
    or      eax, ecx
    ret

.globl SYM(asm_ordinal_suffix_idx)
SYM(asm_ordinal_suffix_idx):
    cmp     edi, 1
    je      .L_st
    cmp     edi, 2
    je      .L_nd
    cmp     edi, 3
    je      .L_rd
    mov     eax, 3
    ret
.L_st:
    xor     eax, eax
    ret
.L_nd:
    mov     eax, 1
    ret
.L_rd:
    mov     eax, 2
    ret

.globl SYM(asm_step_skids)
SYM(asm_step_skids):
    test    esi, esi
    jle     .L_skids_done
    xorps   xmm3, xmm3
    movss   xmm4, dword ptr [rip + .L_five]
    movss   xmm5, dword ptr [rip + .L_fade]
    mulss   xmm5, xmm0
.L_skid_loop:
    movss   xmm1, dword ptr [rdi + 16]
    ucomiss xmm1, xmm3
    jbe     .L_skid_next
    movss   xmm2, dword ptr [rdi + 20]
    addss   xmm2, xmm0
    movss   dword ptr [rdi + 20], xmm2
    ucomiss xmm2, xmm4
    jbe     .L_skid_next
    subss   xmm1, xmm5
    maxss   xmm1, xmm3
    movss   dword ptr [rdi + 16], xmm1
.L_skid_next:
    add     rdi, 24
    dec     esi
    jnz     .L_skid_loop
.L_skids_done:
    ret

.globl SYM(asm_step_particle)
SYM(asm_step_particle):
    movss   xmm2, dword ptr [rdi + 20]
    subss   xmm2, xmm0
    movss   dword ptr [rdi + 20], xmm2
    xorps   xmm3, xmm3
    ucomiss xmm2, xmm3
    ja      .L_part_alive
    xor     eax, eax
    ret
.L_part_alive:
    movss   xmm4, dword ptr [rdi + 8]
    movss   xmm5, dword ptr [rdi + 12]
    movss   xmm6, xmm4
    mulss   xmm6, xmm0
    addss   xmm6, dword ptr [rdi]
    movss   dword ptr [rdi], xmm6
    movss   xmm6, xmm5
    mulss   xmm6, xmm0
    addss   xmm6, dword ptr [rdi + 4]
    movss   dword ptr [rdi + 4], xmm6
    mulss   xmm4, xmm1
    mulss   xmm5, xmm1
    movss   dword ptr [rdi + 8], xmm4
    movss   dword ptr [rdi + 12], xmm5
    movss   xmm6, dword ptr [rip + .L_seven]
    mulss   xmm6, xmm0
    addss   xmm6, dword ptr [rdi + 16]
    movss   dword ptr [rdi + 16], xmm6
    mov     eax, 1
    ret

.p2align 2
.L_five:
    .float 5.0
.L_fade:
    .float 0.11
.L_seven:
    .float 7.0
