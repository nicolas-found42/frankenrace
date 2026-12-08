export function makeGantry(net) {
  const cells = Object.values(net.cells);
  const flip = cells.filter((c) => c.type === "$dff");
  const inputs = {};
  const outputs = {};
  const bits = [];

  const read = (ids) =>
    ids.reduce(
      (v, id, i) =>
        v + (typeof id === "string" ? Number(id) : bits[id] || 0) * 2 ** i,
      0,
    );
  const write = (ids, v) => {
    ids.forEach((id, i) => {
      bits[id] = (v >>> i) & 1;
    });
  };

  const operations = {
    $eq: (a, b) => +(a === b),
    $lt: (a, b) => +(a < b),
    $ge: (a, b) => +(a >= b),
    $add: (a, b) => a + b,
    $logic_and: (a, b) => +(!!a && !!b),
    $mux: (a, b, s) => (s ? b : a),
  };

  for (const [key, port] of Object.entries(net.ports)) {
    (port.direction === "input" ? inputs : outputs)[key] = port.bits;
  }

  const pending = cells.filter((c) => c.type !== "$dff");
  const ordered = [];
  const known = new Set([
    ...Object.values(inputs).flat(),
    ...flip.flatMap((c) => c.connections.Q),
  ]);

  while (pending.length) {
    const idx = pending.findIndex((c) =>
      Object.entries(c.connections).every(
        ([name, ids]) =>
          name === "Y" ||
          ids.every((id) => typeof id === "string" || known.has(id)),
      ),
    );
    if (idx < 0) throw new Error("Unresolved gantry net");
    const cell = pending.splice(idx, 1)[0];
    if (!operations[cell.type]) throw new Error(`Unknown gate ${cell.type}`);
    ordered.push(cell);
    for (const id of cell.connections.Y) known.add(id);
  }

  function settle() {
    for (const cell of ordered) {
      const conn = cell.connections;
      write(
        conn.Y,
        operations[cell.type](read(conn.A), read(conn.B), conn.S ? read(conn.S) : 0),
      );
    }
  }

  return function clock(reset) {
    write(inputs.reset, +reset);
    write(inputs.clk, 0);
    settle();
    const latched = flip.map((c) => read(c.connections.D));
    write(inputs.clk, 1);
    flip.forEach((c, i) => write(c.connections.Q, latched[i]));
    settle();
    return { red: read(outputs.red), green: !!read(outputs.green) };
  };
}

export function makePiet(image, onExecute) {
  const w = image.width;
  const h = image.height;
  const canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  ctx.drawImage(image, 0, 0);
  const raw = ctx.getImageData(0, 0, w, h).data;

  const hues = [
    [255, 0, 0],
    [255, 255, 0],
    [0, 255, 0],
    [0, 255, 255],
    [0, 0, 255],
    [255, 0, 255],
  ];
  const palette = new Map();
  hues.forEach((rgb, hue) => {
    for (let light = 0; light < 3; light++) {
      const px = rgb.map((v) =>
        light === 0 ? (v ? 255 : 192) : light === 1 ? v : v ? 192 : 0,
      );
      palette.set(px.join(","), [hue, light]);
    }
  });

  const pixels = Array.from(
    { length: w * h },
    (_, i) => palette.get(`${raw[i * 4]},${raw[i * 4 + 1]},${raw[i * 4 + 2]}`) || null,
  );
  const dirs = [
    [1, 0],
    [0, 1],
    [-1, 0],
    [0, -1],
  ];
  const lookup = new Map();

  function neighbor(i, dir) {
    const x = (i % w) + dirs[dir][0];
    const y = Math.floor(i / w) + dirs[dir][1];
    return x < 0 || x >= w || y < 0 || y >= h ? -1 : y * w + x;
  }

  for (let i = 0; i < pixels.length; i++) {
    if (!pixels[i] || lookup.has(i)) continue;
    const block = { color: pixels[i], cells: [i], exit: [] };
    lookup.set(i, block);
    for (const p of block.cells) {
      for (let k = 0; k < 4; k++) {
        const n = neighbor(p, k);
        if (n >= 0 && pixels[n] === block.color && !lookup.has(n)) {
          lookup.set(n, block);
          block.cells.push(n);
        }
      }
    }
    for (let dir = 0; dir < 4; dir++) {
      for (let cc = 0; cc < 2; cc++) {
        const [dx, dy] = dirs[dir];
        const side = cc ? 1 : -1;
        const score = (p) => {
          const x = p % w;
          const y = Math.floor(p / w);
          return (x * dx + y * dy) * (2 * w + 2 * h) + side * (-x * dy + y * dx);
        };
        const end = block.cells.reduce((a, b) => (score(a) > score(b) ? a : b));
        block.exit[dir * 2 + cc] = neighbor(end, dir);
      }
    }
  }

  const cache = new Map();

  function evaluate(input) {
    const stack = [];
    const out = [];
    let ip = 0;
    let dir = 0;
    let cc = 0;
    let cursor = 0;

    const pop = () => {
      if (!stack.length) throw new Error("Piet stack underflow");
      return stack.pop();
    };

    for (let steps = 0; steps < 160; steps++) {
      const from = lookup.get(ip);
      let next;
      for (let tries = 0; tries < 8; tries++) {
        next = lookup.get(from.exit[dir * 2 + cc]);
        if (next) break;
        if (tries % 2 === 0) cc ^= 1;
        else dir = (dir + 1) % 4;
      }
      if (!next) {
        if (out.length !== 1) throw new Error("Piet output count");
        return out[0];
      }
      const op =
        ((next.color[0] - from.color[0] + 6) % 6) * 3 +
        ((next.color[1] - from.color[1] + 3) % 3);
      if (op === 1) {
        stack.push(from.cells.length);
      } else if (op === 14) {
        stack.push(input[cursor++]);
      } else if (op === 8) {
        stack.push(+!pop());
      } else if (op === 9 || op === 4 || op === 5) {
        const b = pop();
        const a = pop();
        stack.push(op === 9 ? +(a > b) : op === 4 ? a - b : a * b);
      } else if (op === 16) {
        out.push(pop());
      } else {
        throw new Error(`Unsupported livery command ${op}`);
      }
      ip = next.cells[0];
    }
    throw new Error("Livery exceeded instruction limit");
  }

  return function run(input) {
    const key = `${input[0]},${input[1]}`;
    if (!cache.has(key)) {
      cache.set(key, evaluate(input));
      if (onExecute) onExecute();
    }
    return cache.get(key);
  };
}

export function traceLogo(code, points) {
  const words = code.toUpperCase().match(/\[|\]|[^\s[\]]+/g);
  if (words.shift() !== "TO" || words.shift() !== "CIRCUIT") {
    throw new Error("Logo procedure missing");
  }
  const input = words.shift();
  const lines = [];
  let pen = false;
  let position = [0, 0];
  let rep = 0;

  function evaluate(stream) {
    const word = stream.shift();
    if (word === input) return points;
    if (word === "REPCOUNT") return rep;
    if (word === "COUNT") return evaluate(stream).length;
    if (word === "FIRST") return evaluate(stream)[0];
    if (word === "ITEM") {
      const index = evaluate(stream);
      return evaluate(stream)[index - 1];
    }
    throw new Error(`Unknown Logo reporter ${word}`);
  }

  function execute(stream) {
    while (stream.length) {
      const op = stream.shift();
      if (op === "END") return;
      if (op === "PENUP") {
        pen = false;
        continue;
      }
      if (op === "PENDOWN") {
        pen = true;
        continue;
      }
      if (op === "SETPOS") {
        const point = evaluate(stream);
        if (pen) lines.push([position, point]);
        position = point;
        continue;
      }
      if (op === "REPEAT") {
        const count = evaluate(stream);
        if (stream.shift() !== "[") throw new Error("Logo block");
        const end = stream.indexOf("]");
        if (end < 0) throw new Error("Logo block end");
        const body = stream.splice(0, end);
        stream.shift();
        const previous = rep;
        for (rep = 1; rep <= count; rep++) execute(body.slice());
        rep = previous;
        continue;
      }
      throw new Error(`Unknown Logo instruction ${op}`);
    }
  }

  execute(words);
  return lines;
}

export function cobolReport(source) {
  const fields = new Map();
  for (const [, name, kind, n, repeated] of source.matchAll(
    /01\s+([\w-]+)\s+PIC\s+([9X])(?:\((\d+)\)|([9X]*))/gi,
  )) {
    fields.set(name, { kind, width: n ? +n : 1 + repeated.length });
  }
  const phrases = source
    .split(/PROCEDURE DIVISION\./i)[1]
    .trim()
    .split(/\.\s*(?=\w|$)/)
    .filter(Boolean);
  const program = phrases.map((line) => {
    const tokens = line.match(/"[^"]*"|[\w-]+/g);
    if (!["ACCEPT", "DIVIDE", "DISPLAY", "STOP"].includes(tokens[0])) {
      throw new Error(`Unsupported COBOL phrase: ${line}`);
    }
    return tokens;
  });

  return function run(input) {
    let next = 0;
    const values = new Map();
    const output = [];

    const assign = (name, value) => {
      const field = fields.get(name);
      if (!field) throw new Error(`Unknown COBOL field ${name}`);
      const formatted =
        field.kind === "X"
          ? String(value).padEnd(field.width).slice(0, field.width)
          : String(Math.trunc(Number(value)))
              .padStart(field.width, "0")
              .slice(-field.width);
      values.set(name, formatted);
    };

    for (const t of program) {
      if (t[0] === "ACCEPT") {
        assign(t[1], input[next++]);
      } else if (t[0] === "DIVIDE") {
        const value = Number(values.get(t[1]));
        const divisor = Number(t[3]);
        assign(t[5], Math.floor(value / divisor));
        assign(t[7], value % divisor);
      } else if (t[0] === "DISPLAY") {
        output.push(
          t
            .slice(1)
            .map((k) => (k.startsWith('"') ? k.slice(1, -1) : values.get(k)))
            .join(""),
        );
      } else if (t[0] === "STOP") {
        break;
      }
    }
    return output.join("\n");
  };
}
