type Cell = any;

interface AbiFunction {
  name: string;
  params: number[];
  locals: string[];
}

interface Abi {
  version: number;
  pool: Cell[];
  ops: string[];
  functions: AbiFunction[];
}

interface Lexical {
  v: Cell[];
  p: Lexical | null;
}

interface Frame {
  e: Lexical;
  self: Cell;
  stack: Cell[];
  out: Cell;
  error: Cell;
  failed: boolean;
}

type Handler = (f: Frame) => void;
type Target = "TypeScript" | "Rust" | "C" | "Assembly";

// @OPS_ENUM

const handlers: Handler[] = [];
let active: Frame;
let onEntry: ((id: number, f: Frame) => void) | undefined;

function closure(id: number, parent: Lexical | null): (...args: Cell[]) => Cell {
  const params = ABI.functions[id].params;
  const isForeign = targets[id] !== "TypeScript";
  return function (this: Cell, ...args: Cell[]): Cell {
    const e: Lexical = { p: parent, v: [] };
    for (let i = 0; i < params.length; i++) {
      e.v[params[i]] = args[i];
    }
    const f: Frame = {
      e,
      self: this,
      stack: [],
      out: undefined,
      error: undefined,
      failed: false,
    };
    if (onEntry) onEntry(id, f);
    if (isForeign) {
      const previous = active;
      active = f;
      try {
        handlers[id](f);
      } finally {
        active = previous;
      }
    } else {
      handlers[id](f);
    }
    if (f.failed) throw f.error;
    return f.out;
  };
}

function scope(e: Lexical, address: number): Cell[] {
  for (let i = address >>> 10; i > 0; i--) {
    e = e.p!;
  }
  return e.v;
}

function binary(op: string, a: Cell, b: Cell): Cell {
  switch (op) {
    case "+":
      return a + b;
    case "-":
      return a - b;
    case "*":
      return a * b;
    case "/":
      return a / b;
    case "%":
      return a % b;
    case "<":
      return a < b;
    case "<=":
      return a <= b;
    case ">":
      return a > b;
    case ">=":
      return a >= b;
    case "===":
      return a === b;
    case "!==":
      return a !== b;
    default:
      throw new Error(`Unknown binary operator ${op}`);
  }
}

function step(op: number, arg: number): number {
  const f = active;
  const s = f.stack;
  try {
    switch (op) {
      case Op.K:
        s.push(ABI.pool[arg]);
        break;
      case Op.U:
        s.push(undefined);
        break;
      case Op.THIS:
        s.push(f.self);
        break;
      case Op.G:
        s.push((globalThis as Record<string, Cell>)[ABI.pool[arg]]);
        break;
      case Op.L:
        s.push(scope(f.e, arg)[arg & 1023]);
        break;
      case Op.S:
        scope(f.e, arg)[arg & 1023] = s[s.length - 1];
        break;
      case Op.POP:
        s.pop();
        break;
      case Op.DUP:
        s.push(s[s.length - 1]);
        break;
      case Op.DUP2:
        s.push(s[s.length - 2], s[s.length - 1]);
        break;
      case Op.GET: {
        const key = s.pop();
        const obj = s.pop();
        s.push(obj[key]);
        break;
      }
      case Op.GETK: {
        const obj = s.pop();
        s.push(obj[ABI.pool[arg]]);
        break;
      }
      case Op.SET: {
        const val = s.pop();
        const key = s.pop();
        s.pop()[key] = val;
        s.push(val);
        break;
      }
      case Op.SETK: {
        const val = s.pop();
        s.pop()[ABI.pool[arg]] = val;
        s.push(val);
        break;
      }
      case Op.OBJ:
        s.push({});
        break;
      case Op.ARRAY:
        s.push(s.splice(s.length - arg, arg));
        break;
      case Op.CLOS:
        s.push(closure(arg, f.e));
        break;
      case Op.CALL:
      case Op.MCALL:
      case Op.NEW: {
        const xs = s.splice(s.length - arg, arg);
        const fn = s.pop();
        if (op === Op.NEW) {
          s.push(Reflect.construct(fn, xs));
        } else {
          s.push(Reflect.apply(fn, op === Op.MCALL ? s.pop() : undefined, xs));
        }
        break;
      }
      case Op.UNARY: {
        const a = s.pop();
        s.push(ABI.pool[arg] === "!" ? !a : -a);
        break;
      }
      case Op.BIN: {
        const b = s.pop();
        const a = s.pop();
        s.push(binary(ABI.pool[arg], a, b));
        break;
      }
      case Op.TEST:
        return s.pop() ? 1 : 0;
      case Op.RESULT:
        f.out = s.pop();
        break;
      case Op.CATCH: {
        const env = scope(f.e, arg);
        env[arg & 1023] = f.error;
        f.failed = false;
        f.error = undefined;
        s.length = 0;
        break;
      }
      default:
        throw new Error(`Invalid runtime operation ${op}`);
    }
    return 0;
  } catch (error) {
    f.error = error;
    f.failed = true;
    return 2;
  }
}

function pop_number(): number {
  return +active.stack.pop();
}

function push_number(n: number): void {
  active.stack.push(n);
}
