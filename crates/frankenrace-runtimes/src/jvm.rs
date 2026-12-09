//! Native in-process JVM `.class` file parser & bytecode interpreter.
//! Executes the real `javac` (`Strategy.class`), `kotlinc` (`ControlsKt.class`),
//! and `scalac` (`Director$.class`) bytecode directly in Rust with zero JVM startup cost.

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone)]
enum CpEntry {
    Empty,
    Utf8(String),
    Integer(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    Class(u16),
    StringRef(u16),
    FieldRef(u16, u16),
    MethodRef(u16, u16),
    InterfaceMethodRef(u16, u16),
    NameAndType(u16, u16),
    Other,
}

#[derive(Debug, Clone)]
struct MethodInfo {
    name: String,
    descriptor: String,
    code: Vec<u8>,
    max_locals: usize,
}

#[derive(Debug, Clone)]
struct ClassFile {
    name: String,
    cp: Vec<CpEntry>,
    methods: Vec<MethodInfo>,
}

impl ClassFile {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        let mut p = 0usize;
        let magic = read_u32(bytes, &mut p)?;
        if magic != 0xCAFE_BABE {
            return Err(format!("Invalid class magic 0x{magic:08x}"));
        }
        let _minor = read_u16(bytes, &mut p)?;
        let _major = read_u16(bytes, &mut p)?;
        let cp_count = read_u16(bytes, &mut p)? as usize;
        let mut cp = vec![CpEntry::Empty; cp_count];
        let mut idx = 1usize;
        while idx < cp_count {
            let tag = read_u8(bytes, &mut p)?;
            match tag {
                1 => {
                    let len = read_u16(bytes, &mut p)? as usize;
                    let s = String::from_utf8_lossy(slice(bytes, &mut p, len)?).into_owned();
                    cp[idx] = CpEntry::Utf8(s);
                }
                3 => cp[idx] = CpEntry::Integer(read_u32(bytes, &mut p)? as i32),
                4 => cp[idx] = CpEntry::Float(f32::from_bits(read_u32(bytes, &mut p)?)),
                5 => {
                    let hi = u64::from(read_u32(bytes, &mut p)?);
                    let lo = u64::from(read_u32(bytes, &mut p)?);
                    cp[idx] = CpEntry::Long(((hi << 32) | lo) as i64);
                    idx += 1;
                }
                6 => {
                    let hi = u64::from(read_u32(bytes, &mut p)?);
                    let lo = u64::from(read_u32(bytes, &mut p)?);
                    cp[idx] = CpEntry::Double(f64::from_bits((hi << 32) | lo));
                    idx += 1;
                }
                7 => cp[idx] = CpEntry::Class(read_u16(bytes, &mut p)?),
                8 => cp[idx] = CpEntry::StringRef(read_u16(bytes, &mut p)?),
                9 => cp[idx] = CpEntry::FieldRef(read_u16(bytes, &mut p)?, read_u16(bytes, &mut p)?),
                10 => {
                    cp[idx] = CpEntry::MethodRef(read_u16(bytes, &mut p)?, read_u16(bytes, &mut p)?)
                }
                11 => {
                    cp[idx] = CpEntry::InterfaceMethodRef(
                        read_u16(bytes, &mut p)?,
                        read_u16(bytes, &mut p)?,
                    )
                }
                12 => {
                    cp[idx] =
                        CpEntry::NameAndType(read_u16(bytes, &mut p)?, read_u16(bytes, &mut p)?)
                }
                15 => {
                    let _ = slice(bytes, &mut p, 3)?;
                    cp[idx] = CpEntry::Other;
                }
                16 | 19 | 20 => {
                    let _ = read_u16(bytes, &mut p)?;
                    cp[idx] = CpEntry::Other;
                }
                17 | 18 => {
                    let _ = slice(bytes, &mut p, 4)?;
                    cp[idx] = CpEntry::Other;
                }
                _ => return Err(format!("Unsupported constant pool tag {tag}")),
            }
            idx += 1;
        }

        let _access = read_u16(bytes, &mut p)?;
        let this_class = read_u16(bytes, &mut p)?;
        let _super_class = read_u16(bytes, &mut p)?;
        let ifaces = read_u16(bytes, &mut p)? as usize;
        let _ = slice(bytes, &mut p, ifaces * 2)?;

        // Skip fields
        let fields_count = read_u16(bytes, &mut p)? as usize;
        for _ in 0..fields_count {
            let _ = slice(bytes, &mut p, 6)?;
            skip_attributes(bytes, &mut p)?;
        }

        // Parse methods
        let methods_count = read_u16(bytes, &mut p)? as usize;
        let mut methods = Vec::with_capacity(methods_count);
        for _ in 0..methods_count {
            let _acc = read_u16(bytes, &mut p)?;
            let name_idx = read_u16(bytes, &mut p)?;
            let desc_idx = read_u16(bytes, &mut p)?;
            let name = cp_utf8(&cp, name_idx)?;
            let descriptor = cp_utf8(&cp, desc_idx)?;
            let attr_count = read_u16(bytes, &mut p)? as usize;
            let mut code = Vec::new();
            let mut max_locals = 16usize;
            for _ in 0..attr_count {
                let attr_name = cp_utf8(&cp, read_u16(bytes, &mut p)?)?;
                let attr_len = read_u32(bytes, &mut p)? as usize;
                let attr_data = slice(bytes, &mut p, attr_len)?;
                if attr_name == "Code" {
                    let mut ap = 0usize;
                    let _max_stack = read_u16(attr_data, &mut ap)?;
                    max_locals = read_u16(attr_data, &mut ap)? as usize;
                    let code_len = read_u32(attr_data, &mut ap)? as usize;
                    code = slice(attr_data, &mut ap, code_len)?.to_vec();
                }
            }
            methods.push(MethodInfo {
                name,
                descriptor,
                code,
                max_locals,
            });
        }

        let name = cp_class(&cp, this_class)?;
        Ok(Self { name, cp, methods })
    }

    fn method(&self, name: &str, desc: Option<&str>) -> Option<&MethodInfo> {
        self.methods
            .iter()
            .find(|m| m.name == name && desc.is_none_or(|d| m.descriptor == d))
    }
}

#[derive(Debug, Clone)]
pub enum JvmVal {
    Null,
    Int(i32),
    Long(i64),
    Double(f64),
    Str(String),
    DoubleArray(Vec<f64>),
    StrArray(Vec<String>),
    Singleton(String),
}

impl JvmVal {
    pub fn as_int(&self) -> Result<i32, String> {
        match self {
            Self::Int(v) => Ok(*v),
            other => Err(format!("Expected JVM Int, got {other:?}")),
        }
    }
    pub fn as_long(&self) -> Result<i64, String> {
        match self {
            Self::Long(v) => Ok(*v),
            Self::Int(v) => Ok(i64::from(*v)),
            other => Err(format!("Expected JVM Long, got {other:?}")),
        }
    }
    pub fn as_double(&self) -> Result<f64, String> {
        match self {
            Self::Double(v) => Ok(*v),
            other => Err(format!("Expected JVM Double, got {other:?}")),
        }
    }
    pub fn as_str(&self) -> Result<&str, String> {
        match self {
            Self::Str(s) => Ok(s),
            other => Err(format!("Expected JVM String, got {other:?}")),
        }
    }
    pub fn as_double_array(self) -> Result<Vec<f64>, String> {
        match self {
            Self::DoubleArray(v) => Ok(v),
            other => Err(format!("Expected JVM DoubleArray, got {other:?}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct JvmVm {
    classes: HashMap<String, ClassFile>,
}

impl JvmVm {
    pub fn load_dir(dir: &Path) -> Result<Self, String> {
        let mut classes = HashMap::new();
        for rel in [
            "race/ControlsKt.class",
            "race/Strategy.class",
            "race/Director$.class",
            "race/Director.class",
        ] {
            let path = dir.join(rel);
            if path.is_file() {
                let bytes = std::fs::read(&path)
                    .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
                let cf = ClassFile::parse(&bytes)?;
                classes.insert(cf.name.clone(), cf);
            }
        }
        Ok(Self { classes })
    }

    pub fn load_bytes(files: &[&[u8]]) -> Result<Self, String> {
        let mut classes = HashMap::new();
        for bytes in files {
            let cf = ClassFile::parse(bytes)?;
            classes.insert(cf.name.clone(), cf);
        }
        Ok(Self { classes })
    }

    pub fn has_class(&self, name: &str) -> bool {
        self.classes.contains_key(name)
    }

    pub fn invoke_static(
        &self,
        class_name: &str,
        method_name: &str,
        desc: Option<&str>,
        args: Vec<JvmVal>,
    ) -> Result<JvmVal, String> {
        let cf = self
            .classes
            .get(class_name)
            .ok_or_else(|| format!("JVM class not loaded: {class_name}"))?;
        let method = cf
            .method(method_name, desc)
            .ok_or_else(|| format!("JVM method not found: {class_name}.{method_name}"))?;
        self.exec(cf, method, args)
    }

    pub fn invoke_director_highlight(
        &self,
        times: Vec<f64>,
        notes: Vec<String>,
        duration: f64,
    ) -> Result<[f64; 3], String> {
        let res = self.invoke_static(
            "race/Director$",
            "pickHighlight",
            None,
            vec![
                JvmVal::Singleton("race/Director$".into()),
                JvmVal::DoubleArray(times),
                JvmVal::StrArray(notes),
                JvmVal::Double(duration),
            ],
        )?;
        let arr = res.as_double_array()?;
        if arr.len() < 3 {
            return Err("Director.pickHighlight returned < 3 values".into());
        }
        Ok([arr[0], arr[1], arr[2]])
    }

    fn exec(&self, cf: &ClassFile, method: &MethodInfo, args: Vec<JvmVal>) -> Result<JvmVal, String> {
        let mut locals = vec![JvmVal::Null; method.max_locals.max(32)];
        let mut slot = 0usize;
        for arg in args {
            let wide = matches!(arg, JvmVal::Double(_) | JvmVal::Long(_));
            locals[slot] = arg;
            slot += if wide { 2 } else { 1 };
        }
        let mut stack: Vec<JvmVal> = Vec::with_capacity(32);
        let code = &method.code;
        let mut pc: usize = 0;

        while pc < code.len() {
            let op_pc = pc;
            let op = code[pc];
            pc += 1;
            match op {
                0x00 => {} // nop
                0x01 => stack.push(JvmVal::Null),
                0x02..=0x08 => stack.push(JvmVal::Int((op as i32) - 3)), // iconst_m1..5
                0x0e => stack.push(JvmVal::Double(0.0)),
                0x0f => stack.push(JvmVal::Double(1.0)),
                0x10 => {
                    let v = code[pc] as i8;
                    pc += 1;
                    stack.push(JvmVal::Int(i32::from(v)));
                }
                0x11 => {
                    let v = i16::from_be_bytes([code[pc], code[pc + 1]]);
                    pc += 2;
                    stack.push(JvmVal::Int(i32::from(v)));
                }
                0x12 => {
                    let idx = code[pc] as u16;
                    pc += 1;
                    stack.push(cp_load(&cf.cp, idx)?);
                }
                0x13 | 0x14 => {
                    let idx = u16::from_be_bytes([code[pc], code[pc + 1]]);
                    pc += 2;
                    stack.push(cp_load(&cf.cp, idx)?);
                }
                0x15 | 0x18 | 0x19 => {
                    let idx = code[pc] as usize;
                    pc += 1;
                    stack.push(locals[idx].clone());
                }
                0x1a..=0x1d => stack.push(locals[(op - 0x1a) as usize].clone()),
                0x26..=0x29 => stack.push(locals[(op - 0x26) as usize].clone()),
                0x2a..=0x2d => stack.push(locals[(op - 0x2a) as usize].clone()),
                0x31 => {
                    // daload
                    let i = pop_val(&mut stack)?.as_int()? as usize;
                    match pop_val(&mut stack)? {
                        JvmVal::DoubleArray(arr) => stack.push(JvmVal::Double(arr[i])),
                        other => return Err(format!("daload on {other:?}")),
                    }
                }
                0x32 => {
                    // aaload
                    let i = pop_val(&mut stack)?.as_int()? as usize;
                    match pop_val(&mut stack)? {
                        JvmVal::StrArray(arr) => stack.push(JvmVal::Str(arr[i].clone())),
                        other => return Err(format!("aaload on {other:?}")),
                    }
                }
                0x36 | 0x39 | 0x3a => {
                    let idx = code[pc] as usize;
                    pc += 1;
                    locals[idx] = pop_val(&mut stack)?;
                }
                0x3b..=0x3e => locals[(op - 0x3b) as usize] = pop_val(&mut stack)?,
                0x47..=0x4a => locals[(op - 0x47) as usize] = pop_val(&mut stack)?,
                0x4b..=0x4e => locals[(op - 0x4b) as usize] = pop_val(&mut stack)?,
                0x52 => {
                    // dastore (mutates array in-place on stack via Ref pattern: handles dup + dastore)
                    let val = pop_val(&mut stack)?.as_double()?;
                    let idx = pop_val(&mut stack)?.as_int()? as usize;
                    let mut arr = pop_val(&mut stack)?.as_double_array()?;
                    arr[idx] = val;
                    // Update any matching dup'd copy right below on stack (Scala Array literal pattern)
                    if let Some(JvmVal::DoubleArray(top)) = stack.last_mut()
                        && top.len() == arr.len()
                    {
                        top[idx] = val;
                    }
                }
                0x57 => {
                    let _ = pop_val(&mut stack)?;
                }
                0x59 => {
                    let top = stack.last().ok_or("JVM dup underflow")?.clone();
                    stack.push(top);
                }
                0x60 => {
                    let b = pop_val(&mut stack)?.as_int()?;
                    let a = pop_val(&mut stack)?.as_int()?;
                    stack.push(JvmVal::Int(a.wrapping_add(b)));
                }
                0x64 => {
                    let b = pop_val(&mut stack)?.as_int()?;
                    let a = pop_val(&mut stack)?.as_int()?;
                    stack.push(JvmVal::Int(a.wrapping_sub(b)));
                }
                0x63 => {
                    let b = pop_val(&mut stack)?.as_double()?;
                    let a = pop_val(&mut stack)?.as_double()?;
                    stack.push(JvmVal::Double(a + b));
                }
                0x67 => {
                    let b = pop_val(&mut stack)?.as_double()?;
                    let a = pop_val(&mut stack)?.as_double()?;
                    stack.push(JvmVal::Double(a - b));
                }
                0x6b => {
                    let b = pop_val(&mut stack)?.as_double()?;
                    let a = pop_val(&mut stack)?.as_double()?;
                    stack.push(JvmVal::Double(a * b));
                }
                0x6f => {
                    let b = pop_val(&mut stack)?.as_double()?;
                    let a = pop_val(&mut stack)?.as_double()?;
                    stack.push(JvmVal::Double(a / b));
                }
                0x77 => {
                    let a = pop_val(&mut stack)?.as_double()?;
                    stack.push(JvmVal::Double(-a));
                }
                0x78 => {
                    let b = pop_val(&mut stack)?.as_int()?;
                    let a = pop_val(&mut stack)?.as_int()?;
                    stack.push(JvmVal::Int(a.wrapping_shl((b & 0x1f) as u32)));
                }
                0x7e => {
                    let b = pop_val(&mut stack)?.as_int()?;
                    let a = pop_val(&mut stack)?.as_int()?;
                    stack.push(JvmVal::Int(a & b));
                }
                0x80 => {
                    let b = pop_val(&mut stack)?.as_int()?;
                    let a = pop_val(&mut stack)?.as_int()?;
                    stack.push(JvmVal::Int(a | b));
                }
                0x84 => {
                    // iinc
                    let idx = code[pc] as usize;
                    let delta = i32::from(code[pc + 1] as i8);
                    pc += 2;
                    let cur = locals[idx].as_int()?;
                    locals[idx] = JvmVal::Int(cur.wrapping_add(delta));
                }
                0x87 => {
                    let v = pop_val(&mut stack)?.as_int()?;
                    stack.push(JvmVal::Double(f64::from(v)));
                }
                0x88 => {
                    let v = pop_val(&mut stack)?.as_long()?;
                    stack.push(JvmVal::Int(v as i32));
                }
                0x97 | 0x98 => {
                    // dcmpl / dcmpg
                    let b = pop_val(&mut stack)?.as_double()?;
                    let a = pop_val(&mut stack)?.as_double()?;
                    let res = if a.is_nan() || b.is_nan() {
                        if op == 0x98 { 1 } else { -1 }
                    } else if a > b {
                        1
                    } else if a < b {
                        -1
                    } else {
                        0
                    };
                    stack.push(JvmVal::Int(res));
                }
                0x99..=0x9e => {
                    let off = i16::from_be_bytes([code[pc], code[pc + 1]]);
                    pc += 2;
                    let v = pop_val(&mut stack)?.as_int()?;
                    let take = match op {
                        0x99 => v == 0,
                        0x9a => v != 0,
                        0x9b => v < 0,
                        0x9c => v >= 0,
                        0x9d => v > 0,
                        0x9e => v <= 0,
                        _ => unreachable!(),
                    };
                    if take {
                        pc = (op_pc as isize + isize::from(off)) as usize;
                    }
                }
                0x9f..=0xa4 => {
                    let off = i16::from_be_bytes([code[pc], code[pc + 1]]);
                    pc += 2;
                    let b = pop_val(&mut stack)?.as_int()?;
                    let a = pop_val(&mut stack)?.as_int()?;
                    let take = match op {
                        0x9f => a == b,
                        0xa0 => a != b,
                        0xa1 => a < b,
                        0xa2 => a >= b,
                        0xa3 => a > b,
                        0xa4 => a <= b,
                        _ => unreachable!(),
                    };
                    if take {
                        pc = (op_pc as isize + isize::from(off)) as usize;
                    }
                }
                0xa7 => {
                    let off = i16::from_be_bytes([code[pc], code[pc + 1]]);
                    pc = (op_pc as isize + isize::from(off)) as usize;
                }
                0xac | 0xaf | 0xb0 => return pop_val(&mut stack),
                0xb1 => return Ok(JvmVal::Null),
                0xb2 => {
                    // getstatic
                    let idx = u16::from_be_bytes([code[pc], code[pc + 1]]);
                    pc += 2;
                    let (cls, _field, _desc) = cp_member(&cf.cp, idx)?;
                    stack.push(JvmVal::Singleton(cls));
                }
                0xb3 => {
                    // putstatic (ignored)
                    pc += 2;
                    let _ = pop_val(&mut stack)?;
                }
                0xb6..=0xb8 => {
                    // invokevirtual / invokespecial / invokestatic
                    let idx = u16::from_be_bytes([code[pc], code[pc + 1]]);
                    pc += 2;
                    let (cls, mname, desc) = cp_member(&cf.cp, idx)?;
                    let arity = descriptor_arity(&desc);
                    let total_args = if op == 0xb8 { arity } else { arity + 1 };
                    let split = stack
                        .len()
                        .checked_sub(total_args)
                        .ok_or_else(|| format!("JVM call underflow for {cls}.{mname}{desc}"))?;
                    let call_args: Vec<JvmVal> = stack.drain(split..).collect();
                    let ret = self.dispatch_call(&cls, &mname, &desc, call_args)?;
                    if !desc.ends_with(")V") {
                        stack.push(ret);
                    }
                }
                0xbb => {
                    // new
                    let idx = u16::from_be_bytes([code[pc], code[pc + 1]]);
                    pc += 2;
                    let cls = cp_class(&cf.cp, idx)?;
                    stack.push(JvmVal::Singleton(cls));
                }
                0xbc => {
                    // newarray
                    let atype = code[pc];
                    pc += 1;
                    let len = pop_val(&mut stack)?.as_int()? as usize;
                    if atype == 7 {
                        // T_DOUBLE
                        stack.push(JvmVal::DoubleArray(vec![0.0; len]));
                    } else {
                        return Err(format!("Unsupported newarray type {atype}"));
                    }
                }
                0xbe => {
                    // arraylength
                    let len = match pop_val(&mut stack)? {
                        JvmVal::DoubleArray(a) => a.len() as i32,
                        JvmVal::StrArray(a) => a.len() as i32,
                        other => return Err(format!("arraylength on {other:?}")),
                    };
                    stack.push(JvmVal::Int(len));
                }
                _ => {
                    return Err(format!(
                        "Unsupported JVM opcode 0x{op:02x} at pc {op_pc} in {}.{}",
                        cf.name, method.name
                    ));
                }
            }
        }
        Err(format!("JVM method {}.{} fell off end", cf.name, method.name))
    }

    fn dispatch_call(
        &self,
        cls: &str,
        mname: &str,
        desc: &str,
        args: Vec<JvmVal>,
    ) -> Result<JvmVal, String> {
        match (cls, mname) {
            ("java/lang/Math", "abs") => Ok(JvmVal::Double(args[0].as_double()?.abs())),
            ("java/lang/Math", "sqrt") => Ok(JvmVal::Double(args[0].as_double()?.sqrt())),
            ("java/lang/Math", "atan2") => Ok(JvmVal::Double(
                args[0].as_double()?.atan2(args[1].as_double()?),
            )),
            ("java/lang/Math", "sin") => Ok(JvmVal::Double(args[0].as_double()?.sin())),
            ("java/lang/Math", "cos") => Ok(JvmVal::Double(args[0].as_double()?.cos())),
            ("java/lang/Math", "min") => Ok(JvmVal::Double(
                args[0].as_double()?.min(args[1].as_double()?),
            )),
            ("java/lang/Math", "max") => Ok(JvmVal::Double(
                args[0].as_double()?.max(args[1].as_double()?),
            )),
            ("java/lang/Math", "round") => {
                // Java Math.round(double) == floor(x + 0.5)
                let x = args[0].as_double()?;
                Ok(JvmVal::Long((x + 0.5).floor() as i64))
            }
            ("scala/math/package$", "min") => Ok(JvmVal::Double(
                args[1].as_double()?.min(args[2].as_double()?),
            )),
            ("scala/math/package$", "max") => Ok(JvmVal::Double(
                args[1].as_double()?.max(args[2].as_double()?),
            )),
            ("java/lang/String", "contains") => {
                let haystack = args[0].as_str()?;
                let needle = args[1].as_str()?;
                Ok(JvmVal::Int(i32::from(haystack.contains(needle))))
            }
            (_, "<init>") => Ok(JvmVal::Null),
            _ => self.invoke_static(cls, mname, Some(desc), args),
        }
    }
}

fn descriptor_arity(desc: &str) -> usize {
    let params = &desc[1..desc.find(')').unwrap_or(1)];
    let bytes = params.as_bytes();
    let mut i = 0;
    let mut count = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'[' => {
                while i < bytes.len() && bytes[i] == b'[' {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'L' {
                    while i < bytes.len() && bytes[i] != b';' {
                        i += 1;
                    }
                }
                i += 1;
                count += 1;
            }
            b'L' => {
                while i < bytes.len() && bytes[i] != b';' {
                    i += 1;
                }
                i += 1;
                count += 1;
            }
            _ => {
                i += 1;
                count += 1;
            }
        }
    }
    count
}

fn pop_val(stack: &mut Vec<JvmVal>) -> Result<JvmVal, String> {
    stack.pop().ok_or_else(|| "JVM stack underflow".to_string())
}

fn read_u8(b: &[u8], p: &mut usize) -> Result<u8, String> {
    if *p >= b.len() {
        return Err("Unexpected EOF in .class".into());
    }
    let v = b[*p];
    *p += 1;
    Ok(v)
}

fn read_u16(b: &[u8], p: &mut usize) -> Result<u16, String> {
    let s = slice(b, p, 2)?;
    Ok(u16::from_be_bytes([s[0], s[1]]))
}

fn read_u32(b: &[u8], p: &mut usize) -> Result<u32, String> {
    let s = slice(b, p, 4)?;
    Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn slice<'a>(b: &'a [u8], p: &mut usize, len: usize) -> Result<&'a [u8], String> {
    if *p + len > b.len() {
        return Err("Unexpected EOF slicing .class".into());
    }
    let out = &b[*p..*p + len];
    *p += len;
    Ok(out)
}

fn skip_attributes(b: &[u8], p: &mut usize) -> Result<(), String> {
    let count = read_u16(b, p)? as usize;
    for _ in 0..count {
        let _ = read_u16(b, p)?;
        let len = read_u32(b, p)? as usize;
        let _ = slice(b, p, len)?;
    }
    Ok(())
}

fn cp_utf8(cp: &[CpEntry], idx: u16) -> Result<String, String> {
    match cp.get(idx as usize) {
        Some(CpEntry::Utf8(s)) => Ok(s.clone()),
        other => Err(format!("Expected Utf8 at CP#{idx}, got {other:?}")),
    }
}

fn cp_class(cp: &[CpEntry], idx: u16) -> Result<String, String> {
    match cp.get(idx as usize) {
        Some(CpEntry::Class(n)) => cp_utf8(cp, *n),
        other => Err(format!("Expected Class at CP#{idx}, got {other:?}")),
    }
}

fn cp_member(cp: &[CpEntry], idx: u16) -> Result<(String, String, String), String> {
    match cp.get(idx as usize) {
        Some(CpEntry::FieldRef(c, nt))
        | Some(CpEntry::MethodRef(c, nt))
        | Some(CpEntry::InterfaceMethodRef(c, nt)) => {
            let cls = cp_class(cp, *c)?;
            match cp.get(*nt as usize) {
                Some(CpEntry::NameAndType(n, d)) => Ok((cls, cp_utf8(cp, *n)?, cp_utf8(cp, *d)?)),
                other => Err(format!("Expected NameAndType at CP#{nt}, got {other:?}")),
            }
        }
        other => Err(format!("Expected MemberRef at CP#{idx}, got {other:?}")),
    }
}

fn cp_load(cp: &[CpEntry], idx: u16) -> Result<JvmVal, String> {
    match cp.get(idx as usize) {
        Some(CpEntry::Integer(v)) => Ok(JvmVal::Int(*v)),
        Some(CpEntry::Float(v)) => Ok(JvmVal::Double(f64::from(*v))),
        Some(CpEntry::Long(v)) => Ok(JvmVal::Long(*v)),
        Some(CpEntry::Double(v)) => Ok(JvmVal::Double(*v)),
        Some(CpEntry::StringRef(u)) => Ok(JvmVal::Str(cp_utf8(cp, *u)?)),
        other => Err(format!("Unsupported ldc CP#{idx}: {other:?}")),
    }
}
