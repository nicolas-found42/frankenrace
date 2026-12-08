"use strict";

const fs = require("node:fs");
const path = require("node:path");
const acorn = require("acorn");
const scopes = require("eslint-scope");
const { OPS } = require("./ops.cjs");

const SUPPORTED_UNARY = new Set(["!", "-"]);
const SUPPORTED_BINARY = new Set([
  "+",
  "-",
  "*",
  "/",
  "%",
  "<",
  "<=",
  ">",
  ">=",
  "===",
  "!==",
]);
const SUPPORTED_LOGICAL = new Set(["||", "&&"]);
const MAX_SLOTS_PER_FRAME = 1024;

function indexFunctions(ast) {
  const funcs = [];
  const ids = new Map();
  const parent = [];
  const nameOf = [];

  function walk(node, owner = -1, hint = "") {
    if (!node || !node.type) return;
    if (
      node.type === "Program" ||
      node.type === "FunctionExpression" ||
      node.type === "FunctionDeclaration"
    ) {
      const id = funcs.length;
      ids.set(node, id);
      funcs.push(node);
      parent.push(owner);
      nameOf.push(node.id?.name || hint || (id === 0 ? "entry" : `callback_${id}`));
      owner = id;
    }
    for (const value of Object.values(node)) {
      if (Array.isArray(value)) {
        for (const child of value) walk(child, owner);
      } else if (value?.type) {
        walk(value, owner, node.type === "Property" ? node.key.name : "");
      }
    }
  }

  walk(ast);
  return { funcs, ids, parent, nameOf };
}

function analyzeScopes(scopeManager, funcs, ids, nameOf) {
  const bindings = new Map();
  const slots = funcs.map(() => []);
  const declarations = funcs.map(() => []);

  for (const scope of scopeManager.scopes) {
    let owner = scope;
    while (owner && owner.type !== "global" && owner.type !== "function") {
      owner = owner.upper;
    }
    const fid = ids.get(owner.block);
    for (const variable of scope.variables) {
      if (!variable.identifiers.length || scope.type === "function-expression-name") {
        continue;
      }
      const slot = slots[fid].length;
      if (slot >= MAX_SLOTS_PER_FRAME) {
        throw new Error(`Function ${nameOf[fid]} exceeds ${MAX_SLOTS_PER_FRAME} slots`);
      }
      slots[fid].push(variable.name);
      for (const idNode of [
        ...variable.identifiers,
        ...variable.references.map((r) => r.identifier),
      ]) {
        bindings.set(idNode, { fid, slot });
      }
      for (const def of variable.defs) {
        if (def.type === "FunctionName") {
          declarations[fid].push([slot, ids.get(def.node)]);
        }
      }
    }
  }

  return { bindings, slots, declarations };
}

function compileFunction(fnNode, id, ctx) {
  const { ids, parent, bindings, declarations, assembly, constant, nextLabel } = ctx;
  const end = nextLabel();
  let onError = end;
  let loop = null;

  const at = (lbl) => assembly.push(`${lbl}:`);
  const go = (lbl) => assembly.push(`b ${lbl}`);

  function emit(op, arg = 0) {
    const oi = OPS.indexOf(op);
    if (oi < 0 || !Number.isInteger(arg) || arg < 0 || arg > 65535) {
      throw new Error(`Invalid instruction ${op} ${arg}`);
    }
    assembly.push(
      "mov x0,x19",
      `mov w1,#${oi}`,
      `mov w2,#${arg}`,
      "blr x20",
      "cmp w0,#2",
      `b.eq ${onError}`,
    );
  }

  const kc = (op, value) => emit(op, constant(value));

  function ref(idNode) {
    const item = bindings.get(idNode);
    if (!item) return null;
    let hops = 0;
    let own = id;
    while (own !== item.fid) {
      own = parent[own];
      if (own < 0) throw new Error(`Unresolved binding ${idNode.name}`);
      hops++;
    }
    return hops * MAX_SLOTS_PER_FRAME + item.slot;
  }

  function getMember(node) {
    if (node.computed) {
      expr(node.property);
      emit("GET");
    } else {
      kc("GETK", node.property.name);
    }
  }

  function store(target, operator, emitRhs) {
    if (operator !== "=") {
      const binOp = operator.slice(0, -1);
      if (!SUPPORTED_BINARY.has(binOp)) {
        throw new Error(`Unsupported assignment operator ${operator}`);
      }
    }
    if (target.type === "Identifier") {
      const addr = ref(target);
      if (addr === null) throw new Error(`Unresolved target ${target.name}`);
      if (operator !== "=") emit("L", addr);
      emitRhs();
      if (operator !== "=") kc("BIN", operator.slice(0, -1));
      emit("S", addr);
      return;
    }
    if (target.type !== "MemberExpression") {
      throw new Error(`Unsupported assignment target ${target.type}`);
    }
    expr(target.object);
    if (target.computed) expr(target.property);
    if (operator !== "=") {
      emit(target.computed ? "DUP2" : "DUP");
      if (target.computed) emit("GET");
      else kc("GETK", target.property.name);
    }
    emitRhs();
    if (operator !== "=") kc("BIN", operator.slice(0, -1));
    if (target.computed) emit("SET");
    else kc("SETK", target.property.name);
  }

  function testJump(lbl, jumpIfTrue) {
    emit("TEST");
    assembly.push(`${jumpIfTrue ? "cbnz" : "cbz"} w0,${lbl}`);
  }

  function emitDiscarded(node) {
    if (node.type === "UpdateExpression") {
      store(
        node.argument,
        node.operator === "++" ? "+=" : "-=",
        () => kc("K", 1),
      );
      emit("POP");
      return;
    }
    expr(node);
    emit("POP");
  }

  function expr(node) {
    switch (node.type) {
      case "Literal":
        if (node.regex || node.bigint !== undefined) {
          throw new Error("Unsupported literal type (RegExp or BigInt)");
        }
        return kc("K", node.value);
      case "Identifier": {
        const addr = ref(node);
        return addr === null ? kc("G", node.name) : emit("L", addr);
      }
      case "ThisExpression":
        return emit("THIS");
      case "FunctionExpression":
        return emit("CLOS", ids.get(node));
      case "ObjectExpression":
        emit("OBJ");
        for (const prop of node.properties) {
          if (prop.type !== "Property" || prop.computed) {
            throw new Error(`Unsupported object property ${prop.type}`);
          }
          emit("DUP");
          expr(prop.value);
          kc("SETK", prop.key.name ?? prop.key.value);
          emit("POP");
        }
        return;
      case "ArrayExpression":
        for (const elem of node.elements) {
          if (!elem || elem.type === "SpreadElement") {
            throw new Error("Unsupported sparse or spread array element");
          }
          expr(elem);
        }
        return emit("ARRAY", node.elements.length);
      case "MemberExpression":
        expr(node.object);
        return getMember(node);
      case "CallExpression":
      case "NewExpression": {
        const isMethod =
          node.type === "CallExpression" &&
          node.callee.type === "MemberExpression";
        if (isMethod) {
          expr(node.callee.object);
          emit("DUP");
          getMember(node.callee);
        } else {
          expr(node.callee);
        }
        for (const arg of node.arguments) {
          if (arg.type === "SpreadElement") {
            throw new Error("Unsupported spread argument");
          }
          expr(arg);
        }
        const callOp = isMethod
          ? "MCALL"
          : node.type === "NewExpression"
            ? "NEW"
            : "CALL";
        return emit(callOp, node.arguments.length);
      }
      case "AssignmentExpression":
        return store(node.left, node.operator, () => expr(node.right));
      case "UpdateExpression":
        if (!node.prefix) {
          throw new Error(
            "Postfix update expression is only supported in statement position",
          );
        }
        return store(
          node.argument,
          node.operator === "++" ? "+=" : "-=",
          () => kc("K", 1),
        );
      case "UnaryExpression":
        if (!SUPPORTED_UNARY.has(node.operator)) {
          throw new Error(`Unsupported unary operator ${node.operator}`);
        }
        expr(node.argument);
        return kc("UNARY", node.operator);
      case "BinaryExpression":
        if (!SUPPORTED_BINARY.has(node.operator)) {
          throw new Error(`Unsupported binary operator ${node.operator}`);
        }
        expr(node.left);
        expr(node.right);
        return kc("BIN", node.operator);
      case "LogicalExpression": {
        if (!SUPPORTED_LOGICAL.has(node.operator)) {
          throw new Error(`Unsupported logical operator ${node.operator}`);
        }
        const done = nextLabel();
        expr(node.left);
        emit("DUP");
        testJump(done, node.operator === "||");
        emit("POP");
        expr(node.right);
        at(done);
        return;
      }
      case "ConditionalExpression": {
        const no = nextLabel();
        const done = nextLabel();
        expr(node.test);
        testJump(no, false);
        expr(node.consequent);
        go(done);
        at(no);
        expr(node.alternate);
        at(done);
        return;
      }
      default:
        throw new Error(`Unsupported expression ${node.type}`);
    }
  }

  function stmt(node) {
    switch (node.type) {
      case "Program":
      case "BlockStatement":
        for (const child of node.body) stmt(child);
        return;
      case "FunctionDeclaration":
        return;
      case "ExpressionStatement":
        if (node.directive) return;
        emitDiscarded(node.expression);
        return;
      case "VariableDeclaration":
        for (const decl of node.declarations) {
          if (decl.id.type !== "Identifier") {
            throw new Error(`Unsupported binding pattern ${decl.id.type}`);
          }
          if (decl.init) expr(decl.init);
          else emit("U");
          emit("S", ref(decl.id));
          emit("POP");
        }
        return;
      case "ReturnStatement":
        if (node.argument) {
          expr(node.argument);
          emit("RESULT");
        }
        go(end);
        return;
      case "IfStatement": {
        const no = nextLabel();
        const done = node.alternate ? nextLabel() : no;
        expr(node.test);
        testJump(no, false);
        stmt(node.consequent);
        if (node.alternate) {
          go(done);
          at(no);
          stmt(node.alternate);
        }
        at(done);
        return;
      }
      case "ForStatement":
      case "WhileStatement": {
        const start = nextLabel();
        const inc = nextLabel();
        const done = nextLabel();
        const outer = loop;
        loop = { inc, done };
        if (node.init) {
          if (node.init.type === "VariableDeclaration") stmt(node.init);
          else emitDiscarded(node.init);
        }
        at(start);
        if (node.test) {
          expr(node.test);
          testJump(done, false);
        }
        stmt(node.body);
        at(inc);
        if (node.update) emitDiscarded(node.update);
        go(start);
        at(done);
        loop = outer;
        return;
      }
      case "BreakStatement":
        if (node.label) throw new Error("Labeled break is not supported");
        if (!loop) throw new Error("BreakStatement outside loop");
        go(loop.done);
        return;
      case "ContinueStatement":
        if (node.label) throw new Error("Labeled continue is not supported");
        if (!loop) throw new Error("ContinueStatement outside loop");
        go(loop.inc);
        return;
      case "TryStatement": {
        if (
          node.finalizer ||
          !node.handler ||
          !node.handler.param ||
          node.handler.param.type !== "Identifier"
        ) {
          throw new Error("Only try/catch(identifier) without finally is supported");
        }
        const handler = nextLabel();
        const done = nextLabel();
        const outer = onError;
        onError = handler;
        stmt(node.block);
        onError = outer;
        go(done);
        at(handler);
        emit("CATCH", ref(node.handler.param));
        stmt(node.handler.body);
        at(done);
        return;
      }
      default:
        throw new Error(`Unsupported statement ${node.type}`);
    }
  }

  assembly.push(
    `.globl _racer_fn_${id}`,
    `_racer_fn_${id}:`,
    "stp x29,x30,[sp,#-32]!",
    "stp x19,x20,[sp,#16]",
    "mov x29,sp",
    "mov x19,x0",
    "mov x20,x1",
  );
  for (const [slot, child] of declarations[id]) {
    emit("CLOS", child);
    emit("S", slot);
    emit("POP");
  }
  stmt(fnNode.type === "Program" ? fnNode : fnNode.body);
  at(end);
  assembly.push("ldp x19,x20,[sp,#16]", "ldp x29,x30,[sp],#32", "ret");
}

function compileSource(source, outDir) {
  const ast = acorn.parse(source, { ecmaVersion: 2022, ranges: true });
  const scopeManager = scopes.analyze(ast, {
    ecmaVersion: 2022,
    sourceType: "script",
    optimistic: true,
  });

  const { funcs, ids, parent, nameOf } = indexFunctions(ast);
  const { bindings, slots, declarations } = analyzeScopes(
    scopeManager,
    funcs,
    ids,
    nameOf,
  );

  const pool = [];
  const pooled = new Map();
  function constant(value) {
    const key = JSON.stringify(value);
    if (!pooled.has(key)) {
      pooled.set(key, pool.length);
      pool.push(value);
    }
    return pooled.get(key);
  }

  const assembly = [".text", ".p2align 2"];
  let seq = 0;
  const ctx = {
    ids,
    parent,
    bindings,
    declarations,
    assembly,
    constant,
    nextLabel: () => `Lr_${seq++}`,
  };

  for (let id = 0; id < funcs.length; id++) {
    compileFunction(funcs[id], id, ctx);
  }

  const abi = {
    version: 1,
    pool,
    ops: OPS,
    functions: funcs.map((node, i) => ({
      name: nameOf[i],
      params: (node.params || []).map((p) => {
        if (p.type !== "Identifier") {
          throw new Error(`Unsupported parameter pattern ${p.type}`);
        }
        const binding = bindings.get(p);
        if (!binding) throw new Error(`Unbound parameter ${p.name}`);
        return binding.slot;
      }),
      locals: slots[i],
    })),
  };

  fs.mkdirSync(outDir, { recursive: true });
  fs.writeFileSync(path.join(outDir, "abi.json"), JSON.stringify(abi));
  assembly.push(".section __DATA,__gameabi", '.incbin "abi.json"');
  fs.writeFileSync(
    path.join(outDir, "racer-arm64.s"),
    `${assembly.join("\n")}\n`,
  );
  return { functions: funcs.length, constants: pool.length };
}

function compileFiles(files, outDir) {
  const combined = files
    .map((file) => fs.readFileSync(file, "utf8"))
    .join("\n");
  return compileSource(
    `(function () {\n"use strict";\n${combined}\n})();\n`,
    outDir,
  );
}

if (require.main === module) {
  const files = process.argv.slice(2);
  if (!files.length) throw new Error("Usage: node compiler.cjs <file...>");
  const stats = compileFiles(files, process.cwd());
  console.log(
    `Compiled functions: ${stats.functions}, ABI constants: ${stats.constants}`,
  );
}

module.exports = { compileFiles, compileSource };
