"use strict";

const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const wabtFactory = require("wabt");
const { compileFiles } = require("../core/compiler.cjs");
const { liftObject } = require("../core/lift.cjs");

const ROOT = path.resolve(__dirname, "../..");
const CORE_DIR = path.join(ROOT, "game/core");
const OUT_DIR = path.join(ROOT, ".build/core");

const CORE_FILES = [
  "math.js",
  "audio.js",
  "track.js",
  "input.js",
  "effects.js",
  "physics.js",
  "render.js",
  "boot.js",
].map((name) => path.join(CORE_DIR, name));

function resolveLlvmClang() {
  if (process.env.WASM_CLANG) {
    if (!fs.existsSync(process.env.WASM_CLANG)) {
      throw new Error(`WASM_CLANG not found: ${process.env.WASM_CLANG}`);
    }
    return process.env.WASM_CLANG;
  }
  for (const candidate of [
    "/opt/homebrew/opt/llvm/bin/clang",
    "/usr/local/opt/llvm/bin/clang",
  ]) {
    if (fs.existsSync(candidate)) return candidate;
  }
  return "clang";
}

async function buildCore() {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const compiled = compileFiles(CORE_FILES, OUT_DIR);
  console.log(
    `Compiled ${compiled.functions} functions (${compiled.constants} ABI constants)`,
  );

  const asmFile = path.join(OUT_DIR, "racer-arm64.s");
  const objFile = path.join(OUT_DIR, "racer-arm64.o");
  execFileSync(
    resolveLlvmClang(),
    ["--target=aarch64-apple-darwin", "-c", `-I${OUT_DIR}`, asmFile, "-o", objFile],
    {
      cwd: OUT_DIR,
      stdio: "inherit",
    },
  );

  const lifted = liftObject(objFile, OUT_DIR, path.join(CORE_DIR, "runtime.ts"));
  console.log(
    `Decoded ${lifted.codeBytes} ARM64 bytes across backends:`,
    lifted.counts,
  );

  execFileSync(
    "rustc",
    [
      "-Awarnings",
      "--target",
      "wasm32-unknown-unknown",
      "-C",
      "opt-level=2",
      "--crate-type",
      "cdylib",
      path.join(OUT_DIR, "game.rs"),
      "-o",
      path.join(OUT_DIR, "rust.wasm"),
    ],
    { stdio: "inherit" },
  );

  execFileSync(
    resolveLlvmClang(),
    [
      "--target=wasm32",
      "-O2",
      "-nostdlib",
      "-Wl,--no-entry",
      "-Wl,--export-all",
      "-Wl,--allow-undefined",
      path.join(OUT_DIR, "game.c"),
      "-o",
      path.join(OUT_DIR, "c.wasm"),
    ],
    { stdio: "inherit" },
  );

  const wabt = await wabtFactory();
  const watSource = fs.readFileSync(path.join(OUT_DIR, "game.wat"), "utf8");
  const mod = wabt.parseWat("game.wat", watSource);
  try {
    const { buffer } = mod.toBinary({});
    fs.writeFileSync(path.join(OUT_DIR, "asm.wasm"), Buffer.from(buffer));
  } finally {
    mod.destroy();
  }

  console.log("Built Rust, C, Assembly Wasm modules and lifted TypeScript core.");
}

if (require.main === module) {
  buildCore().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}

module.exports = { buildCore, CORE_FILES, OUT_DIR };
