"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { OPS } = require("./ops.cjs");
const decode = require("./decode.cjs");

const TARGET_SETS = {
  Rust: [
    "createCar",
    "resetRace",
    "stepCarDynamics",
    "emitTireEffects",
    "resolveBarrierCollision",
    "advanceCheckpoints",
    "updateCarPhysics",
  ],
  C: ["buildTrack", "buildScenery", "resolveCarCollisions", "updateRankings"],
  Assembly: [
    "drawStartFinishGantry",
    "addSkid",
    "spawnParticle",
    "playCountdownBeep",
    "playLapChime",
    "ordinal",
  ],
};

const FAST_ARITH_OPS = { "-": "sub", "*": "mul", "/": "div" };

const FOREIGN_EMITTERS = {
  C: {
    jump: (b) => `goto B${b};`,
    arith: (op) => `{ double rhs = pop_number(); push_number(pop_number() ${op} rhs); }`,
    step: (oi, arg, onErr) => `status = step(${oi}, ${arg}); if (status == 2) { ${onErr} }`,
    ret: () => "return;",
    branch: (kind, target) => `if (status ${kind === "z" ? "== 0" : "!= 0"}) { goto B${target}; }`,
    wrap(sym, blocks) {
      const rendered = blocks
        .map((lines, i) => `B${i}:\n  ${lines.join("\n  ")}`)
        .join("\n");
      return `void ${sym}(void) {\n  int status = 0;\n${rendered}\n}\n`;
    },
  },
  Rust: {
    jump: (b) => `pc = ${b}; continue;`,
    arith: (op) => `{ let rhs = pop_number(); push_number(pop_number() ${op} rhs); }`,
    step: (oi, arg, onErr) => `status = step(${oi}, ${arg}); if status == 2 { ${onErr} }`,
    ret: () => "return;",
    branch: (kind, target) => `if status ${kind === "z" ? "== 0" : "!= 0"} { pc = ${target}; continue; }`,
    wrap(sym, blocks) {
      const rendered = blocks
        .map((lines, i) => `${i} => {\n  ${lines.join("\n  ")}\n},`)
        .join("\n");
      return (
        `#[no_mangle]\npub unsafe extern "C" fn ${sym}() {\n` +
        `  let mut pc: i32 = 0; let mut status: i32;\n` +
        `  loop { match pc {\n${rendered}\n  _ => return,\n  } }\n}\n`
      );
    },
  },
  Assembly: {
    jump: (b) => `(local.set $pc (i32.const ${b})) (br $again)`,
    arith: (_op, watOp) =>
      `(local.set $rhs (call $pop_number)) (call $push_number (f64.${watOp} (call $pop_number) (local.get $rhs)))`,
    step: (oi, arg, onErr) =>
      `(local.set $status (call $step (i32.const ${oi}) (i32.const ${arg}))) (if (i32.eq (local.get $status) (i32.const 2)) (then ${onErr}))`,
    ret: () => "(return)",
    branch: (kind, target) => {
      const cond = kind === "z" ? "(i32.eqz (local.get $status))" : "(local.get $status)";
      return `(if ${cond} (then (local.set $pc (i32.const ${target})) (br $again)))`;
    },
    wrap(sym, blocks) {
      const open = blocks.map((_, i) => `(block $b${blocks.length - 1 - i}`).join("\n");
      const dispatch = `(br_table ${blocks.map((_, i) => `$b${i}`).join(" ")} $done (local.get $pc))`;
      const rendered = blocks.map((lines) => `)\n  ${lines.join("\n  ")}`).join("\n");
      return (
        `(func $${sym} (export "${sym}") (local $pc i32) (local $status i32) (local $rhs f64)\n` +
        `(block $done (loop $again\n${open}\n${dispatch}\n${rendered}\n)))\n`
      );
    },
  },
};

function symbolOf(fn) {
  return `r${fn.id}_${fn.name}`;
}

function liftToTsOp(abi, inst, h) {
  const reg = (k) => `v${k}`;
  const top = (k = 0) => reg(h - k - 1);
  const addr = `f.e${".p!".repeat(inst.arg >>> 10)}.v[${inst.arg & 1023}]`;
  const key = JSON.stringify(abi.pool[inst.arg]);
  let rhs;
  let delta = 0;
  let base = h;

  switch (inst.op) {
    case "K":
      rhs = key;
      delta = 1;
      break;
    case "U":
      rhs = "undefined";
      delta = 1;
      break;
    case "THIS":
      rhs = "f.self";
      delta = 1;
      break;
    case "L":
      rhs = addr;
      delta = 1;
      break;
    case "S":
      return [`${addr} = ${top()};`, 0];
    case "G":
      rhs = `(globalThis as Record<string, Cell>)[${key}]`;
      delta = 1;
      break;
    case "POP":
      return ["", -1];
    case "DUP":
      rhs = top();
      delta = 1;
      break;
    case "DUP2":
      return [`${reg(h)} = ${top(1)}; ${reg(h + 1)} = ${top()};`, 2];
    case "GET":
      base = h - 2;
      rhs = `${top(1)}[${top()}]`;
      delta = -1;
      break;
    case "GETK":
      base = h - 1;
      rhs = `${top()}[${key}]`;
      break;
    case "SET":
      return [`${top(2)}[${top(1)}] = ${top()}; ${top(2)} = ${top()};`, -2];
    case "SETK":
      return [`${top(1)}[${key}] = ${top()}; ${top(1)} = ${top()};`, -1];
    case "OBJ":
      rhs = "{}";
      delta = 1;
      break;
    case "ARRAY": {
      base = h - inst.arg;
      const items = Array.from({ length: inst.arg }, (_, k) => reg(base + k));
      rhs = `[${items.join(", ")}]`;
      delta = 1 - inst.arg;
      break;
    }
    case "CLOS":
      rhs = `closure(${inst.arg}, f.e)`;
      delta = 1;
      break;
    case "CALL":
    case "MCALL":
    case "NEW": {
      const isMethod = inst.op === "MCALL";
      base = h - inst.arg - (isMethod ? 2 : 1);
      const callee = reg(base + (isMethod ? 1 : 0));
      const args = Array.from({ length: inst.arg }, (_, k) =>
        reg(h - inst.arg + k),
      );
      rhs =
        inst.op === "NEW"
          ? `new ${callee}(${args.join(", ")})`
          : isMethod
            ? `${callee}.call(${[reg(base), ...args].join(", ")})`
            : `${callee}(${args.join(", ")})`;
      delta = -(inst.arg + (isMethod ? 1 : 0));
      break;
    }
    case "UNARY":
      base = h - 1;
      rhs = `${abi.pool[inst.arg]}${top()}`;
      break;
    case "BIN":
      base = h - 2;
      rhs = `${top(1)} ${abi.pool[inst.arg]} ${top()}`;
      delta = -1;
      break;
    case "TEST":
      return [`test = !!${top()};`, -1];
    case "RESULT":
      return [`f.out = ${top()};`, -1];
    case "CATCH":
      return [`${addr} = f.error; f.error = undefined; f.failed = false;`, 0];
    default:
      throw new Error(`Unsupported lifted op ${inst.op}`);
  }
  return [`${reg(base)} = ${rhs};`, delta];
}

function generateTS(abi, fn) {
  const blocks = fn.blocks;
  const end = blocks.length - 1;
  const heights = new Map();
  const queue = [[0, 0]];
  const body = [];
  let maxReg = 0;

  while (queue.length) {
    const [bi, inH] = queue.pop();
    if (heights.has(bi)) {
      if (bi !== end) assert.equal(heights.get(bi), inH, `${fn.name} block ${bi}`);
      continue;
    }
    heights.set(bi, inH);
    let h = inH;
    const lines = [];
    let jumped = false;

    for (const inst of blocks[bi].ops) {
      if (inst.op) {
        const [stmt, delta] = liftToTsOp(abi, inst, h);
        h += delta;
        assert(h >= 0);
        maxReg = Math.max(maxReg, h);
        if (inst.err !== end) {
          queue.push([inst.err, 0]);
          if (stmt) {
            lines.push(
              `try { ${stmt} } catch (ex) { f.error = ex; pc = ${inst.err}; continue; }`,
            );
          }
        } else if (stmt) {
          lines.push(stmt);
        }
      } else if (inst.ret) {
        lines.push("return;");
        jumped = true;
      } else if (inst.j === "b") {
        lines.push(`pc = ${inst.to}; continue;`);
        queue.push([inst.to, h]);
        jumped = true;
      } else {
        const cond = inst.j === "z" ? "!test" : "test";
        lines.push(`pc = (${cond}) ? ${inst.to} : ${bi + 1}; continue;`);
        queue.push([inst.to, h], [bi + 1, h]);
        jumped = true;
      }
    }
    if (!jumped) {
      lines.push(`pc = ${bi + 1}; continue;`);
      queue.push([bi + 1, h]);
    }
    body[bi] = `case ${bi}:\n      ${lines.join("\n      ")}`;
  }

  const decls = Array.from({ length: Math.max(maxReg, 1) }, (_, i) => `v${i}: Cell`);
  const sym = symbolOf(fn);
  return (
    `function ${sym}(f: Frame): void {\n` +
    `  let pc = 0, test = false;\n` +
    `  let ${decls.join(", ")};\n` +
    `  for (;;) { switch (pc) {\n    ${body.filter(Boolean).join("\n    ")}\n  } }\n` +
    `}\nhandlers[${fn.id}] = ${sym};\n`
  );
}

function generateForeign(abi, fn, lang) {
  const emit = FOREIGN_EMITTERS[lang];
  const end = fn.blocks.length - 1;
  const blocks = fn.blocks.map((block, bi) => {
    const lines = [];
    let jumped = false;
    for (const inst of block.ops) {
      if (inst.op) {
        const opText = abi.pool[inst.arg];
        if (inst.op === "BIN" && FAST_ARITH_OPS[opText] && inst.err === end) {
          lines.push(emit.arith(opText, FAST_ARITH_OPS[opText]));
        } else {
          const onErr = inst.err === end ? emit.ret() : emit.jump(inst.err);
          lines.push(emit.step(abi.ops.indexOf(inst.op), inst.arg, onErr));
        }
      } else if (inst.ret) {
        lines.push(emit.ret());
        jumped = true;
      } else if (inst.j === "b") {
        lines.push(emit.jump(inst.to));
        jumped = true;
      } else {
        lines.push(emit.branch(inst.j, inst.to), emit.jump(bi + 1));
        jumped = true;
      }
    }
    if (!jumped) lines.push(emit.jump(bi + 1));
    return lines;
  });
  return emit.wrap(symbolOf(fn), blocks);
}

function liftObject(objectFile, outDir, runtimePath = path.join(__dirname, "runtime.ts")) {
  const { abi, funcs, codeBytes } = decode(objectFile);
  assert.deepEqual(abi.ops, OPS, "ABI opcode table mismatch");

  const funcNames = new Set(funcs.map((fn) => fn.name));
  for (const [lang, expected] of Object.entries(TARGET_SETS)) {
    const missing = expected.filter((name) => !funcNames.has(name));
    if (missing.length) {
      throw new Error(
        `TARGET_SETS.${lang} references unknown function(s): ${missing.join(", ")}`,
      );
    }
  }

  const targets = funcs.map(
    (fn) =>
      Object.keys(TARGET_SETS).find((k) => TARGET_SETS[k].includes(fn.name)) ||
      "TypeScript",
  );
  const foreign = { Rust: [], C: [], Assembly: [] };
  const tsBlocks = [];

  for (const fn of funcs) {
    const target = targets[fn.id];
    if (target === "TypeScript") {
      tsBlocks.push(generateTS(abi, fn));
    } else {
      foreign[target].push(generateForeign(abi, fn, target));
    }
  }

  fs.mkdirSync(outDir, { recursive: true });
  const runtimeTemplate = fs.readFileSync(runtimePath, "utf8");
  const opsMarker = "// @OPS_ENUM";
  if (!runtimeTemplate.includes(opsMarker)) {
    throw new Error(`Missing ${opsMarker} placeholder in ${runtimePath}`);
  }
  const opsEnum = `const enum Op {\n${OPS.map((op, i) => `  ${op} = ${i},`).join("\n")}\n}`;
  const runtime = runtimeTemplate.replace(opsMarker, () => opsEnum);
  fs.writeFileSync(
    path.join(outDir, "game.ts"),
    `const ABI: Abi = ${JSON.stringify(abi)};\n` +
      `const targets: Target[] = ${JSON.stringify(targets)};\n` +
      `${runtime}\n${tsBlocks.join("\n")}`,
  );
  fs.writeFileSync(
    path.join(outDir, "game.c"),
    "extern int step(int op, int arg);\n" +
      "extern double pop_number(void);\n" +
      "extern void push_number(double n);\n" +
      foreign.C.join("\n"),
  );
  fs.writeFileSync(
    path.join(outDir, "game.rs"),
    "#![no_std]\n#![allow(unused_assignments, non_snake_case)]\n" +
      "#[panic_handler] fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }\n" +
      '#[link(wasm_import_module = "env")]\n' +
      'extern "C" { fn step(op: i32, arg: i32) -> i32; fn pop_number() -> f64; fn push_number(n: f64); }\n' +
      foreign.Rust.join("\n"),
  );
  fs.writeFileSync(
    path.join(outDir, "game.wat"),
    "(module\n" +
      '(import "env" "step" (func $step (param i32 i32) (result i32)))\n' +
      '(import "env" "pop_number" (func $pop_number (result f64)))\n' +
      '(import "env" "push_number" (func $push_number (param f64)))\n' +
      `${foreign.Assembly.join("\n")})`,
  );

  const map = {
    codeBytes,
    functions: funcs.map((fn) => ({
      id: fn.id,
      symbol: symbolOf(fn),
      name: fn.name,
      bytes: fn.bytes,
      offset: fn.start,
      target: targets[fn.id],
    })),
  };
  fs.writeFileSync(path.join(outDir, "map.json"), JSON.stringify(map));

  const counts = Object.fromEntries(
    [...new Set(targets)].map((k) => [k, targets.filter((t) => t === k).length]),
  );
  return { codeBytes, counts, map };
}

if (require.main === module) {
  const objectFile = process.argv[2];
  if (!objectFile) throw new Error("Usage: node lift.cjs <object.o>");
  const result = liftObject(objectFile, process.cwd());
  console.log(
    `Decoded all ${result.codeBytes} ARM64 text bytes. Functions:`,
    result.counts,
  );
}

module.exports = { liftObject };
