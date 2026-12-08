"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");

const MACHO_64_MAGIC = 0xfeedfacf;
const CPU_TYPE_ARM64 = 0x0100000c;
const LC_SEGMENT_64 = 0x19;
const PROLOGUE = [0xa9be7bfd, 0xa90153f3, 0x910003fd, 0xaa0003f3, 0xaa0103f4];
const EPILOGUE = [0xa94153f3, 0xa8c27bfd, 0xd65f03c0];
const MOV_X0_X19 = 0xaa1303e0;
const MOVZ_W1_MASK = 0xffe0001f;
const MOVZ_W1_OP = 0x52800001;
const MOVZ_W2_OP = 0x52800002;
const BLR_X20 = 0xd63f0280;
const CMP_W0_2 = 0x7100081f;
const BEQ_MASK = 0xff00001f;
const BEQ_OP = 0x54000000;

function signExtend(value, bits) {
  return (value << (32 - bits)) >> (32 - bits);
}

function readSections(image) {
  assert.equal(image.readUInt32LE(0), MACHO_64_MAGIC);
  assert.equal(image.readUInt32LE(4), CPU_TYPE_ARM64);
  const sections = {};
  const cmdCount = image.readUInt32LE(16);
  let offset = 32;
  for (let i = 0; i < cmdCount; i++) {
    if (image.readUInt32LE(offset) === LC_SEGMENT_64) {
      const sectionCount = image.readUInt32LE(offset + 64);
      for (let k = 0; k < sectionCount; k++) {
        const base = offset + 72 + k * 80;
        const name = image.toString("ascii", base, base + 16).split("\0")[0];
        const addr = image.readUInt32LE(base + 48);
        const size = Number(image.readBigUInt64LE(base + 40));
        sections[name] = image.subarray(addr, addr + size);
      }
    }
    offset += image.readUInt32LE(offset + 4);
  }
  return sections;
}

function decode(file) {
  const sections = readSections(fs.readFileSync(file));
  const abi = JSON.parse(sections.__gameabi);
  const code = sections.__text;
  const word = (i) => code.readUInt32LE(i * 4);

  let pc = 0;
  const funcs = [];
  while (pc * 4 < code.length) {
    const start = pc;
    for (const expected of PROLOGUE) {
      assert.equal(word(pc++), expected);
    }
    const seq = [];
    while (word(pc) !== EPILOGUE[0]) {
      const at = pc;
      const insn = word(pc++);
      if (insn === MOV_X0_X19) {
        const op = word(pc++);
        const arg = word(pc++);
        assert.equal((op & MOVZ_W1_MASK) >>> 0, MOVZ_W1_OP);
        assert.equal((arg & MOVZ_W1_MASK) >>> 0, MOVZ_W2_OP);
        assert.equal(word(pc++), BLR_X20);
        assert.equal(word(pc++), CMP_W0_2);
        const branch = word(pc);
        assert.equal((branch & BEQ_MASK) >>> 0, BEQ_OP);
        const opIndex = (op >>> 5) & 65535;
        assert(opIndex < abi.ops.length, `Opcode index ${opIndex} out of range`);
        seq.push({
          at,
          op: abi.ops[opIndex],
          arg: (arg >>> 5) & 65535,
          err: pc + signExtend((branch >>> 5) & 0x7ffff, 19),
        });
        pc++;
      } else if (insn >>> 26 === 5) {
        seq.push({ at, j: "b", to: at + signExtend(insn & 0x3ffffff, 26) });
      } else if (
        (insn >>> 24 === 0x34 || insn >>> 24 === 0x35) &&
        (insn & 31) === 0
      ) {
        seq.push({
          at,
          j: insn >>> 24 === 0x34 ? "z" : "nz",
          to: at + signExtend((insn >>> 5) & 0x7ffff, 19),
        });
      } else {
        throw new Error(
          `Unexpected ARM64 instruction at ${at * 4}: ${insn.toString(16)}`,
        );
      }
    }
    const end = pc;
    for (const expected of EPILOGUE) {
      assert.equal(word(pc++), expected);
    }

    const targets = new Set([start + PROLOGUE.length, end]);
    for (const inst of seq) {
      if (inst.j) {
        targets.add(inst.to);
        targets.add(inst.at + 1);
      }
      if (inst.op) targets.add(inst.err);
    }
    seq.push({ at: end, ret: true });

    const blocks = [];
    let current;
    for (const inst of seq) {
      if (targets.has(inst.at)) {
        current = { at: inst.at, ops: [] };
        blocks.push(current);
      }
      current.ops.push(inst);
    }
    const index = new Map(blocks.map((b, i) => [b.at, i]));
    for (const block of blocks) {
      for (const inst of block.ops) {
        if (inst.to !== undefined) {
          assert(index.has(inst.to));
          inst.to = index.get(inst.to);
        }
        if (inst.err !== undefined) {
          assert(index.has(inst.err));
          inst.err = index.get(inst.err);
        }
      }
    }
    funcs.push({
      id: funcs.length,
      ...abi.functions[funcs.length],
      blocks,
      start: start * 4,
      bytes: (pc - start) * 4,
    });
  }

  assert.equal(funcs.length, abi.functions.length);
  return { abi, funcs, codeBytes: code.length };
}

module.exports = decode;
