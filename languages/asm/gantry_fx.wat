;; Frankenrace WebAssembly Text (WAT) Assembly Kernels (wasm32 fallback)
(module
  (func (export "asm_pack_gantry_lamps") (param $red i32) (param $green i32) (result i32)
    (i32.or
      (i32.add
        (i32.add
          (i32.and (local.get $red) (i32.const 1))
          (i32.and (i32.shr_u (local.get $red) (i32.const 1)) (i32.const 1)))
        (i32.and (i32.shr_u (local.get $red) (i32.const 2)) (i32.const 1)))
      (i32.shl (i32.ne (local.get $green) (i32.const 0)) (i32.const 3))))

  (func (export "asm_ordinal_suffix_idx") (param $rank i32) (result i32)
    (if (i32.eq (local.get $rank) (i32.const 1)) (then (return (i32.const 0))))
    (if (i32.eq (local.get $rank) (i32.const 2)) (then (return (i32.const 1))))
    (if (i32.eq (local.get $rank) (i32.const 3)) (then (return (i32.const 2))))
    (i32.const 3)))
