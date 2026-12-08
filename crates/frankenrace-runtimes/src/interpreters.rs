//! Native Rust evaluators & simulators for Verilog (Yosys gate netlist),
//! Prolog (`steward.pl`), Logo (`circuit.logo`), Piet (`nova.png`),
//! Rockstar (`podium.rock`), MATLAB (`suspension.m`), R (`coach.R`),
//! and COBOL (`classification.cob` fallback).

use serde_json::Value;
use std::collections::{HashMap, HashSet};

// --- Verilog (Yosys JSON gate netlist simulator) ---

#[derive(Debug, Clone)]
enum WireRef {
    Const(u8),
    Net(usize),
}

#[derive(Debug, Clone)]
struct GateCell {
    kind: String,
    a: Vec<WireRef>,
    b: Vec<WireRef>,
    s: Vec<WireRef>,
    y: Vec<usize>,
}

#[derive(Debug, Clone)]
struct DffCell {
    d: Vec<WireRef>,
    q: Vec<usize>,
    en: Option<Vec<WireRef>>,
    srst: Option<Vec<WireRef>>,
    srst_value: u32,
}

#[derive(Debug, Clone)]
pub struct GantrySim {
    clk_bits: Vec<usize>,
    reset_bits: Vec<usize>,
    red_bits: Vec<WireRef>,
    green_bits: Vec<WireRef>,
    ordered: Vec<GateCell>,
    flips: Vec<DffCell>,
    bits: Vec<u8>,
}

impl GantrySim {
    pub fn from_yosys_json(json_text: &str) -> Result<Self, String> {
        let root: Value = serde_json::from_str(json_text).map_err(|e| e.to_string())?;
        let module = &root["modules"]["gantry"];
        let ports = module["ports"]
            .as_object()
            .ok_or("Missing ports in gantry netlist")?;
        let cells = module["cells"]
            .as_object()
            .ok_or("Missing cells in gantry netlist")?;

        let mut max_net = 0usize;
        let parse_wires = |arr: &Value, max_n: &mut usize| -> Vec<WireRef> {
            arr.as_array()
                .map(|xs| {
                    xs.iter()
                        .map(|v| {
                            if let Some(s) = v.as_str() {
                                WireRef::Const(u8::from(s == "1"))
                            } else {
                                let id = v.as_u64().unwrap_or(0) as usize;
                                *max_n = (*max_n).max(id);
                                WireRef::Net(id)
                            }
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let parse_nets = |arr: &Value, max_n: &mut usize| -> Vec<usize> {
            arr.as_array()
                .map(|xs| {
                    xs.iter()
                        .filter_map(|v| v.as_u64().map(|n| n as usize))
                        .inspect(|&id| *max_n = (*max_n).max(id))
                        .collect()
                })
                .unwrap_or_default()
        };

        let clk_bits = parse_nets(&ports["clk"]["bits"], &mut max_net);
        let reset_bits = parse_nets(&ports["reset"]["bits"], &mut max_net);
        let red_bits = parse_wires(&ports["red"]["bits"], &mut max_net);
        let green_bits = parse_wires(&ports["green"]["bits"], &mut max_net);

        let mut flips = Vec::new();
        let mut pending = Vec::new();
        for cell in cells.values() {
            let kind = cell["type"].as_str().unwrap_or("").to_string();
            let conn = &cell["connections"];
            if matches!(kind.as_str(), "$dff" | "$sdff" | "$dffe" | "$sdffe") {
                let srst_value = cell["parameters"]["SRST_VALUE"]
                    .as_str()
                    .and_then(|s| u32::from_str_radix(s, 2).ok())
                    .unwrap_or(0);
                flips.push(DffCell {
                    d: parse_wires(&conn["D"], &mut max_net),
                    q: parse_nets(&conn["Q"], &mut max_net),
                    en: conn.get("EN").map(|v| parse_wires(v, &mut max_net)),
                    srst: conn.get("SRST").map(|v| parse_wires(v, &mut max_net)),
                    srst_value,
                });
            } else {
                pending.push(GateCell {
                    kind,
                    a: parse_wires(&conn["A"], &mut max_net),
                    b: parse_wires(&conn["B"], &mut max_net),
                    s: parse_wires(&conn["S"], &mut max_net),
                    y: parse_nets(&conn["Y"], &mut max_net),
                });
            }
        }

        let mut known: HashSet<usize> = HashSet::new();
        known.extend(&clk_bits);
        known.extend(&reset_bits);
        for dff in &flips {
            known.extend(&dff.q);
        }

        let mut ordered = Vec::with_capacity(pending.len());
        while !pending.is_empty() {
            let ready = pending.iter().position(|c| {
                c.a.iter()
                    .chain(c.b.iter())
                    .chain(c.s.iter())
                    .all(|w| match w {
                        WireRef::Const(_) => true,
                        WireRef::Net(id) => known.contains(id),
                    })
            });
            let idx = ready.ok_or("Unresolved combinational loop in gantry netlist")?;
            let cell = pending.remove(idx);
            for &id in &cell.y {
                known.insert(id);
            }
            ordered.push(cell);
        }

        Ok(Self {
            clk_bits,
            reset_bits,
            red_bits,
            green_bits,
            ordered,
            flips,
            bits: vec![0u8; max_net + 1],
        })
    }

    fn read_wires(&self, ws: &[WireRef]) -> u32 {
        let mut v = 0u32;
        for (i, w) in ws.iter().enumerate() {
            let b = match *w {
                WireRef::Const(c) => c,
                WireRef::Net(id) => self.bits[id],
            };
            v |= u32::from(b & 1) << i;
        }
        v
    }

    fn write_nets(&mut self, nets: &[usize], v: u32) {
        for (i, &id) in nets.iter().enumerate() {
            self.bits[id] = ((v >> i) & 1) as u8;
        }
    }

    fn settle(&mut self) {
        for i in 0..self.ordered.len() {
            let cell = self.ordered[i].clone();
            let a = self.read_wires(&cell.a);
            let b = self.read_wires(&cell.b);
            let s = self.read_wires(&cell.s);
            let y = match cell.kind.as_str() {
                "$eq" => u32::from(a == b),
                "$ne" => u32::from(a != b),
                "$lt" => u32::from(a < b),
                "$le" => u32::from(a <= b),
                "$gt" => u32::from(a > b),
                "$ge" => u32::from(a >= b),
                "$add" => a.wrapping_add(b),
                "$and" => a & b,
                "$or" => a | b,
                "$not" => !a,
                "$logic_and" => u32::from(a != 0 && b != 0),
                "$logic_or" => u32::from(a != 0 || b != 0),
                "$logic_not" => u32::from(a == 0),
                "$mux" => if s != 0 { b } else { a },
                other => panic!("Unsupported Yosys gate {other}"),
            };
            self.write_nets(&cell.y, y);
        }
    }

    pub fn clock(&mut self, reset: bool) -> (i32, bool) {
        let reset_bits = self.reset_bits.clone();
        let clk_bits = self.clk_bits.clone();
        self.write_nets(&reset_bits, u32::from(reset));
        self.write_nets(&clk_bits, 0);
        self.settle();
        let latched: Vec<u32> = self
            .flips
            .iter()
            .map(|f| {
                if let Some(srst) = &f.srst
                    && self.read_wires(srst) != 0
                {
                    return f.srst_value;
                }
                if let Some(en) = &f.en
                    && self.read_wires(en) == 0
                {
                    let cur: Vec<WireRef> = f.q.iter().copied().map(WireRef::Net).collect();
                    return self.read_wires(&cur);
                }
                self.read_wires(&f.d)
            })
            .collect();
        self.write_nets(&clk_bits, 1);
        for (i, val) in latched.into_iter().enumerate() {
            let q = self.flips[i].q.clone();
            self.write_nets(&q, val);
        }
        self.settle();
        let red = self.read_wires(&self.red_bits) as i32;
        let green = self.read_wires(&self.green_bits) != 0;
        (red, green)
    }
}

// --- Prolog (`languages/prolog/steward.pl` SLD rule evaluator) ---

#[derive(Debug, Clone)]
enum PrologArg {
    Var(String),
    Wild,
    Int(i32),
    Atom(String),
}

#[derive(Debug, Clone)]
struct PrologClause {
    args: Vec<PrologArg>,
    guard: Option<(String, String, String)>, // (lhs, op, rhs)
}

#[derive(Debug, Clone)]
pub struct PrologSteward {
    clauses: Vec<PrologClause>,
}

impl PrologSteward {
    pub fn parse(source: &str) -> Result<Self, String> {
        let mut clauses = Vec::new();
        for raw in source.split('.') {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('%') {
                continue;
            }
            let (head, body) = match line.split_once(":-") {
                Some((h, b)) => (h.trim(), Some(b.trim())),
                None => (line, None),
            };
            let inner = head
                .strip_prefix("ruling(")
                .and_then(|s| s.strip_suffix(')'))
                .ok_or_else(|| format!("Unsupported Prolog head: {head}"))?;
            let args: Vec<PrologArg> = inner
                .split(',')
                .map(|tok| {
                    let t = tok.trim();
                    if t == "_" {
                        PrologArg::Wild
                    } else if let Ok(n) = t.parse::<i32>() {
                        PrologArg::Int(n)
                    } else if t.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                        PrologArg::Var(t.to_string())
                    } else {
                        PrologArg::Atom(t.to_string())
                    }
                })
                .collect();
            let guard = if let Some(b) = body {
                let parts: Vec<&str> = b.split_whitespace().collect();
                if parts.len() != 3 {
                    return Err(format!("Unsupported Prolog body: {b}"));
                }
                Some((parts[0].into(), parts[1].into(), parts[2].into()))
            } else {
                None
            };
            clauses.push(PrologClause { args, guard });
        }
        Ok(Self { clauses })
    }

    pub fn adjudicate(&self, expected: i32, seen: i32, direction: &str) -> Result<String, String> {
        for c in &self.clauses {
            if c.args.len() != 4 {
                continue;
            }
            let mut env: HashMap<&str, i32> = HashMap::new();
            let ok0 = match &c.args[0] {
                PrologArg::Wild => true,
                PrologArg::Int(n) => *n == expected,
                PrologArg::Var(v) => {
                    env.insert(v, expected);
                    true
                }
                PrologArg::Atom(_) => false,
            };
            let ok1 = match &c.args[1] {
                PrologArg::Wild => true,
                PrologArg::Int(n) => *n == seen,
                PrologArg::Var(v) => {
                    env.insert(v, seen);
                    true
                }
                PrologArg::Atom(_) => false,
            };
            let ok2 = match &c.args[2] {
                PrologArg::Wild => true,
                PrologArg::Atom(a) => a == direction,
                _ => false,
            };
            if !(ok0 && ok1 && ok2) {
                continue;
            }
            if let Some((lhs, op, rhs)) = &c.guard {
                let lv = *env.get(lhs.as_str()).ok_or("Unbound Prolog var")?;
                let rv = *env.get(rhs.as_str()).ok_or("Unbound Prolog var")?;
                let pass = match op.as_str() {
                    "=:=" => lv == rv,
                    "=\\=" => lv != rv,
                    _ => return Err(format!("Unsupported Prolog op {op}")),
                };
                if !pass {
                    continue;
                }
            }
            if let PrologArg::Atom(decision) = &c.args[3] {
                return Ok(decision.clone());
            }
        }
        Err("Prolog steward could not resolve crossing".into())
    }
}

// --- Logo (`languages/logo/circuit.logo` turtle tracer) ---

pub type LogoSegment = ([f64; 2], [f64; 2]);

pub fn trace_logo(code: &str, points: &[[f64; 2]]) -> Result<Vec<LogoSegment>, String> {
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in code.to_uppercase().chars() {
        if ch == '[' || ch == ']' {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            words.push(ch.to_string());
        } else if ch.is_whitespace() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    if words.len() < 3 || words[0] != "TO" || words[1] != "CIRCUIT" {
        return Err("Logo procedure missing".into());
    }
    let input_var = words[2].clone();
    let mut stream = words[3..].to_vec();
    let mut lines = Vec::new();
    let mut pen = false;
    let mut pos = [0.0, 0.0];

    enum LogoVal {
        Num(usize),
        Pt([f64; 2]),
        List(Vec<[f64; 2]>),
    }

    fn eval_logo(
        stream: &mut Vec<String>,
        input_var: &str,
        points: &[[f64; 2]],
        rep: usize,
    ) -> Result<LogoVal, String> {
        let w = stream.remove(0);
        if w == input_var {
            return Ok(LogoVal::List(points.to_vec()));
        }
        match w.as_str() {
            "REPCOUNT" => Ok(LogoVal::Num(rep)),
            "COUNT" => match eval_logo(stream, input_var, points, rep)? {
                LogoVal::List(l) => Ok(LogoVal::Num(l.len())),
                _ => Err("COUNT expects list".into()),
            },
            "FIRST" => match eval_logo(stream, input_var, points, rep)? {
                LogoVal::List(l) => Ok(LogoVal::Pt(l[0])),
                _ => Err("FIRST expects list".into()),
            },
            "ITEM" => {
                let idx = match eval_logo(stream, input_var, points, rep)? {
                    LogoVal::Num(n) => n,
                    _ => return Err("ITEM index expects number".into()),
                };
                match eval_logo(stream, input_var, points, rep)? {
                    LogoVal::List(l) => Ok(LogoVal::Pt(l[idx - 1])),
                    _ => Err("ITEM target expects list".into()),
                }
            }
            other => Err(format!("Unknown Logo reporter {other}")),
        }
    }

    fn exec_logo(
        stream: &mut Vec<String>,
        input_var: &str,
        points: &[[f64; 2]],
        rep: usize,
        pen: &mut bool,
        pos: &mut [f64; 2],
        lines: &mut Vec<([f64; 2], [f64; 2])>,
    ) -> Result<(), String> {
        while !stream.is_empty() {
            let op = stream.remove(0);
            match op.as_str() {
                "END" => return Ok(()),
                "PENUP" => *pen = false,
                "PENDOWN" => *pen = true,
                "SETPOS" => match eval_logo(stream, input_var, points, rep)? {
                    LogoVal::Pt(pt) => {
                        if *pen {
                            lines.push((*pos, pt));
                        }
                        *pos = pt;
                    }
                    _ => return Err("SETPOS expects point".into()),
                },
                "REPEAT" => {
                    let count = match eval_logo(stream, input_var, points, rep)? {
                        LogoVal::Num(n) => n,
                        _ => return Err("REPEAT expects count".into()),
                    };
                    if stream.remove(0) != "[" {
                        return Err("Logo block missing '['".into());
                    }
                    let end = stream
                        .iter()
                        .position(|s| s == "]")
                        .ok_or("Logo block missing ']'")?;
                    let body: Vec<String> = stream.drain(..end).collect();
                    stream.remove(0); // ']'
                    for r in 1..=count {
                        let mut iter_body = body.clone();
                        exec_logo(&mut iter_body, input_var, points, r, pen, pos, lines)?;
                    }
                }
                other => return Err(format!("Unknown Logo instruction {other}")),
            }
        }
        Ok(())
    }

    exec_logo(
        &mut stream,
        &input_var,
        points,
        0,
        &mut pen,
        &mut pos,
        &mut lines,
    )?;
    Ok(lines)
}

// --- Piet (`languages/piet/nova.png` image VM) ---

#[derive(Debug, Clone)]
struct PietBlock {
    hue: i32,
    light: i32,
    size: i32,
    exit: [i32; 8],
}

#[derive(Debug, Clone)]
pub struct PietVm {
    blocks: Vec<PietBlock>,
    cell_to_block: Vec<Option<usize>>,
    cache: HashMap<(i32, i32), i32>,
}

impl PietVm {
    pub fn from_png_bytes(png: &[u8]) -> Result<Self, String> {
        let img = image::load_from_memory(png)
            .map_err(|e| format!("Failed decoding Piet PNG: {e}"))?
            .to_rgba8();
        let (w, h) = (img.width() as i32, img.height() as i32);

        let hues = [
            [255u8, 0, 0],
            [255, 255, 0],
            [0, 255, 0],
            [0, 255, 255],
            [0, 0, 255],
            [255, 0, 255],
        ];
        let mut palette: HashMap<[u8; 3], (i32, i32)> = HashMap::new();
        for (hue, rgb) in hues.iter().enumerate() {
            for light in 0..3 {
                let px = rgb.map(|v| match light {
                    0 => if v != 0 { 255 } else { 192 },
                    1 => v,
                    _ => if v != 0 { 192 } else { 0 },
                });
                palette.insert(px, (hue as i32, light));
            }
        }

        let pixels: Vec<Option<(i32, i32)>> = img
            .pixels()
            .map(|p| palette.get(&[p[0], p[1], p[2]]).copied())
            .collect();
        let dirs = [(1i32, 0i32), (0, 1), (-1, 0), (0, -1)];
        let neighbor = |i: i32, d: usize| -> i32 {
            let x = (i % w) + dirs[d].0;
            let y = (i / w) + dirs[d].1;
            if x < 0 || x >= w || y < 0 || y >= h {
                -1
            } else {
                y * w + x
            }
        };

        let mut cell_to_block = vec![None; (w * h) as usize];
        let mut blocks = Vec::new();
        for start in 0..(w * h) {
            let Some(color) = pixels[start as usize] else {
                continue;
            };
            if cell_to_block[start as usize].is_some() {
                continue;
            }
            let bid = blocks.len();
            let mut cells = vec![start];
            cell_to_block[start as usize] = Some(bid);
            let mut cursor = 0;
            while cursor < cells.len() {
                let p = cells[cursor];
                cursor += 1;
                for d in 0..4 {
                    let n = neighbor(p, d);
                    if n >= 0
                        && pixels[n as usize] == Some(color)
                        && cell_to_block[n as usize].is_none()
                    {
                        cell_to_block[n as usize] = Some(bid);
                        cells.push(n);
                    }
                }
            }
            let mut exit = [-1i32; 8];
            for d in 0..4 {
                for cc in 0..2 {
                    let (dx, dy) = dirs[d];
                    let side = if cc != 0 { 1 } else { -1 };
                    let end = *cells
                        .iter()
                        .max_by_key(|&&p| {
                            let x = p % w;
                            let y = p / w;
                            (x * dx + y * dy) * (2 * w + 2 * h) + side * (-x * dy + y * dx)
                        })
                        .unwrap();
                    exit[d * 2 + cc] = neighbor(end, d);
                }
            }
            blocks.push(PietBlock {
                hue: color.0,
                light: color.1,
                size: cells.len() as i32,
                exit,
            });
        }

        Ok(Self {
            blocks,
            cell_to_block,
            cache: HashMap::new(),
        })
    }

    pub fn decide(&mut self, near: i32, lat_diff: i32) -> Result<(i32, bool), String> {
        if let Some(&v) = self.cache.get(&(near, lat_diff)) {
            return Ok((v, false));
        }
        let val = self.eval([near, lat_diff])?;
        self.cache.insert((near, lat_diff), val);
        Ok((val, true))
    }

    fn eval(&self, input: [i32; 2]) -> Result<i32, String> {
        let mut stack: Vec<i32> = Vec::new();
        let mut out: Vec<i32> = Vec::new();
        let mut ip = self.cell_to_block[0].ok_or("Piet entry pixel is blank")?;
        let mut dir = 0usize;
        let mut cc = 0usize;
        let mut cursor = 0usize;

        for _ in 0..160 {
            let from = &self.blocks[ip];
            let mut next_bid = None;
            for tries in 0..8 {
                let cell = from.exit[dir * 2 + cc];
                if cell >= 0
                    && let Some(bid) = self.cell_to_block[cell as usize]
                {
                    next_bid = Some(bid);
                    break;
                }
                if tries % 2 == 0 {
                    cc ^= 1;
                } else {
                    dir = (dir + 1) % 4;
                }
            }
            let Some(nbid) = next_bid else {
                if out.len() != 1 {
                    return Err("Piet output count mismatch".into());
                }
                return Ok(out[0]);
            };
            let next = &self.blocks[nbid];
            let op = ((next.hue - from.hue + 6) % 6) * 3 + ((next.light - from.light + 3) % 3);
            match op {
                1 => stack.push(from.size),
                14 => {
                    stack.push(input[cursor]);
                    cursor += 1;
                }
                8 => {
                    let v = stack.pop().ok_or("Piet stack underflow")?;
                    stack.push(i32::from(v == 0));
                }
                9 | 4 | 5 => {
                    let b = stack.pop().ok_or("Piet stack underflow")?;
                    let a = stack.pop().ok_or("Piet stack underflow")?;
                    stack.push(match op {
                        9 => i32::from(a > b),
                        4 => a - b,
                        _ => a * b,
                    });
                }
                16 => out.push(stack.pop().ok_or("Piet stack underflow")?),
                _ => return Err(format!("Unsupported Piet command {op}")),
            }
            ip = nbid;
        }
        Err("Piet exceeded instruction limit".into())
    }
}

// --- Rockstar (`languages/rockstar/podium.rock` poetic number interpreter) ---

pub fn eval_rockstar(source: &str) -> Result<Vec<i32>, String> {
    let mut vars: HashMap<String, i32> = HashMap::new();
    let mut notes = Vec::new();
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_lowercase();
        if let Some(rest) = lower.strip_prefix("shout ") {
            let key = rest.trim();
            let val = *vars
                .get(key)
                .ok_or_else(|| format!("Undefined Rockstar variable: {key}"))?;
            notes.push(val);
            continue;
        }
        if let Some((lhs, rhs)) = lower.split_once(" is ") {
            let digits: String = rhs
                .split_whitespace()
                .map(|word| {
                    let letters = word.chars().filter(|c| c.is_ascii_alphabetic()).count();
                    char::from_digit((letters % 10) as u32, 10).unwrap()
                })
                .collect();
            let val: i32 = digits
                .parse()
                .map_err(|e| format!("Invalid Rockstar poetic literal '{rhs}': {e}"))?;
            vars.insert(lhs.trim().to_string(), val);
        }
    }
    if notes.is_empty() || notes.iter().any(|&n| !(0..=127).contains(&n)) {
        return Err("Invalid Rockstar MIDI score".into());
    }
    Ok(notes)
}

// --- MATLAB (`languages/matlab/suspension.m` anonymous function evaluator) ---

#[derive(Debug, Clone)]
pub struct MatlabSuspension {
    pub kerb_decay: f64,
    pub kerb_freq: f64,
    pub roll_scale: f64,
    pub roll_divisor: f64,
}

impl MatlabSuspension {
    pub fn parse(source: &str) -> Result<Self, String> {
        let mut kerb_decay = None;
        let mut kerb_freq = None;
        let mut roll_scale = None;
        let mut roll_divisor = None;
        for raw in source.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('%') {
                continue;
            }
            if line.starts_with("kerb") {
                // kerb = @(t, amplitude) amplitude * exp(-8*t) * sin(29*t);
                if let Some(after) = line.split("exp(-").nth(1)
                    && let Some(num) = after.split("*t").next()
                {
                    kerb_decay = num.trim().parse::<f64>().ok();
                }
                if let Some(after) = line.split("sin(").nth(1)
                    && let Some(num) = after.split("*t").next()
                {
                    kerb_freq = num.trim().parse::<f64>().ok();
                }
            } else if line.starts_with("roll") {
                // roll = @(lateral) 1.8 * tanh(lateral / 420);
                if let Some(after) = line.split(')').nth(1)
                    && let Some(num) = after.split('*').next()
                {
                    roll_scale = num.trim().parse::<f64>().ok();
                }
                if let Some(after) = line.split('/').nth(1)
                    && let Some(num) = after.split(')').next()
                {
                    roll_divisor = num.trim().parse::<f64>().ok();
                }
            }
        }
        Ok(Self {
            kerb_decay: kerb_decay.ok_or("Missing kerb decay in suspension.m")?,
            kerb_freq: kerb_freq.ok_or("Missing kerb freq in suspension.m")?,
            roll_scale: roll_scale.ok_or("Missing roll scale in suspension.m")?,
            roll_divisor: roll_divisor.ok_or("Missing roll divisor in suspension.m")?,
        })
    }

    pub fn kerb(&self, t: f64, amplitude: f64) -> f64 {
        amplitude * (-self.kerb_decay * t).exp() * (self.kerb_freq * t).sin()
    }

    pub fn roll(&self, lateral: f64) -> f64 {
        self.roll_scale * (lateral / self.roll_divisor).tanh()
    }
}

// --- R (`languages/r/coach.R` empirical median & MAD evaluator) ---

pub fn eval_r_consistency(values: &[f64]) -> (usize, f64, f64) {
    let n = values.len();
    if n < 2 {
        return (n, 0.0, 0.0);
    }
    let rank_value = |xs: &[f64], k: usize| -> f64 {
        let mut result = 0.0;
        for &xi in xs {
            let below = xs.iter().filter(|&&xj| xj < xi).count();
            let at_or_below = xs.iter().filter(|&&xj| xj <= xi).count();
            if below < k && at_or_below >= k {
                result = xi;
            }
        }
        result
    };
    let middle = |xs: &[f64]| -> f64 {
        let m = xs.len();
        0.5 * (rank_value(xs, m.div_ceil(2)) + rank_value(xs, (m + 2) / 2))
    };
    let m = middle(values);
    let abs_dev: Vec<f64> = values.iter().map(|&v| (v - m).abs()).collect();
    let spread = middle(&abs_dev);
    (n, m, spread)
}

// --- COBOL (`languages/cobol/classification.cob` fallback formatter) ---

pub fn eval_cobol_row(rank: i32, driver: &str, total_cs: i64, best_cs: i64) -> String {
    let t_whole = total_cs / 100;
    let t_cs = total_cs % 100;
    let t_min = t_whole / 60;
    let t_sec = t_whole % 60;
    let b_whole = best_cs / 100;
    let b_cs = best_cs % 100;
    let b_min = b_whole / 60;
    let b_sec = b_whole % 60;
    let mut name = driver.to_string();
    while name.len() < 6 {
        name.push(' ');
    }
    name.truncate(6);
    format!(
        "{}  {}  {:03}:{:02}.{:02}  {:03}:{:02}.{:02}",
        rank % 10,
        name,
        t_min % 1000,
        t_sec % 100,
        t_cs % 100,
        b_min % 1000,
        b_sec % 100,
        b_cs % 100
    )
}
