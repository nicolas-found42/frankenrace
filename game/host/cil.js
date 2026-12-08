// Unified ECMA-335 CIL evaluator for the Roslyn-compiled C# and VB.NET methods.
export function createCilEvaluator(methods, callTargets = {}) {
  const views = Object.fromEntries(
    Object.entries(methods).map(([name, bytes]) => [
      name,
      {
        bytes,
        view: new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength),
      },
    ]),
  );

  function invoke(name, args) {
    const entry = views[name];
    if (!entry) throw new Error(`Unknown CIL method ${name}`);
    const { bytes, view } = entry;
    const stack = [];
    const locals = [0];
    let pc = 0;

    while (pc < bytes.length) {
      const op = bytes[pc++];
      if (op >= 0x02 && op <= 0x05) {
        stack.push(args[op - 2] | 0);
        continue;
      }
      if (op >= 0x16 && op <= 0x1e) {
        stack.push(op - 0x16);
        continue;
      }
      switch (op) {
        case 0x06:
          stack.push(locals[0]);
          break;
        case 0x0a:
          locals[0] = stack.pop();
          break;
        case 0x1f:
          stack.push(view.getInt8(pc++));
          break;
        case 0x20:
          stack.push(view.getInt32(pc, true));
          pc += 4;
          break;
        case 0x28: {
          const token = view.getUint32(pc, true);
          pc += 4;
          const target = callTargets[token];
          if (!target) {
            throw new Error(`Unexpected CIL call token 0x${token.toString(16)}`);
          }
          const callArgs = stack.splice(stack.length - target.arity, target.arity);
          stack.push(invoke(target.name, callArgs));
          break;
        }
        case 0x2a:
          return stack.pop();
        case 0x2b: {
          const offset = view.getInt8(pc++);
          pc += offset;
          break;
        }
        case 0x2d: {
          const offset = view.getInt8(pc++);
          if (stack.pop() !== 0) pc += offset;
          break;
        }
        case 0x2f: {
          const offset = view.getInt8(pc++);
          const rhs = stack.pop();
          if (stack.pop() >= rhs) pc += offset;
          break;
        }
        case 0x33: {
          const offset = view.getInt8(pc++);
          const rhs = stack.pop();
          if (stack.pop() !== rhs) pc += offset;
          break;
        }
        case 0x59: {
          const rhs = stack.pop();
          stack.push(stack.pop() - rhs);
          break;
        }
        case 0xfe: {
          const ext = bytes[pc++];
          if (ext !== 0x03) {
            throw new Error(`Unsupported extended CIL opcode 0xfe 0x${ext.toString(16)}`);
          }
          const rhs = stack.pop() >>> 0;
          const lhs = stack.pop() >>> 0;
          stack.push(Number(lhs > rhs));
          break;
        }
        default:
          throw new Error(`Unsupported CIL opcode 0x${op.toString(16)}`);
      }
    }
    throw new Error(`CIL method ${name} ended without a return`);
  }

  return invoke;
}
