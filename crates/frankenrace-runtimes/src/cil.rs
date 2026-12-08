//! Native Rust ECMA-335 CIL bytecode evaluator for Roslyn-compiled C# (`Pit.cs`)
//! and Visual Basic .NET (`Points.vb`) method bodies.

use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct CallTarget {
    pub name: String,
    pub arity: usize,
}

#[derive(Debug, Clone)]
pub struct CilEvaluator {
    methods: HashMap<String, Vec<u8>>,
    call_targets: HashMap<u32, CallTarget>,
}

impl CilEvaluator {
    pub fn new(
        methods: HashMap<String, Vec<u8>>,
        call_targets: HashMap<u32, CallTarget>,
    ) -> Self {
        Self {
            methods,
            call_targets,
        }
    }

    pub fn invoke(&self, name: &str, args: &[i32]) -> Result<i32, String> {
        let bytes = self
            .methods
            .get(name)
            .ok_or_else(|| format!("Unknown CIL method {name}"))?;
        let mut stack: Vec<i32> = Vec::with_capacity(16);
        let mut locals = [0i32; 16];
        let mut pc: usize = 0;

        while pc < bytes.len() {
            let op = bytes[pc];
            pc += 1;
            match op {
                0x00 => {} // nop
                0x02..=0x05 => {
                    let idx = (op - 0x02) as usize;
                    stack.push(*args.get(idx).unwrap_or(&0));
                }
                0x06..=0x09 => stack.push(locals[(op - 0x06) as usize]),
                0x0a..=0x0d => locals[(op - 0x0a) as usize] = pop(&mut stack)?,
                0x11 => {
                    let idx = bytes[pc] as usize;
                    pc += 1;
                    stack.push(locals[idx]);
                }
                0x13 => {
                    let idx = bytes[pc] as usize;
                    pc += 1;
                    locals[idx] = pop(&mut stack)?;
                }
                0x15 => stack.push(-1),
                0x16..=0x1e => stack.push((op - 0x16) as i32),
                0x1f => {
                    let v = bytes[pc] as i8;
                    pc += 1;
                    stack.push(i32::from(v));
                }
                0x20 => {
                    let v = i32::from_le_bytes(bytes[pc..pc + 4].try_into().unwrap());
                    pc += 4;
                    stack.push(v);
                }
                0x28 => {
                    let token = u32::from_le_bytes(bytes[pc..pc + 4].try_into().unwrap());
                    pc += 4;
                    let target = self
                        .call_targets
                        .get(&token)
                        .ok_or_else(|| format!("Unexpected CIL call token 0x{token:x}"))?;
                    if stack.len() < target.arity {
                        return Err("CIL stack underflow on call".into());
                    }
                    let split = stack.len() - target.arity;
                    let call_args: Vec<i32> = stack.drain(split..).collect();
                    let res = self.invoke(&target.name, &call_args)?;
                    stack.push(res);
                }
                0x2a => return pop(&mut stack),
                0x2b => {
                    let off = bytes[pc] as i8;
                    pc = (pc as isize + 1 + isize::from(off)) as usize;
                }
                0x2c => {
                    let off = bytes[pc] as i8;
                    pc += 1;
                    if pop(&mut stack)? == 0 {
                        pc = (pc as isize + isize::from(off)) as usize;
                    }
                }
                0x2d => {
                    let off = bytes[pc] as i8;
                    pc += 1;
                    if pop(&mut stack)? != 0 {
                        pc = (pc as isize + isize::from(off)) as usize;
                    }
                }
                0x2e => {
                    let off = bytes[pc] as i8;
                    pc += 1;
                    let rhs = pop(&mut stack)?;
                    let lhs = pop(&mut stack)?;
                    if lhs == rhs {
                        pc = (pc as isize + isize::from(off)) as usize;
                    }
                }
                0x2f => {
                    let off = bytes[pc] as i8;
                    pc += 1;
                    let rhs = pop(&mut stack)?;
                    let lhs = pop(&mut stack)?;
                    if lhs >= rhs {
                        pc = (pc as isize + isize::from(off)) as usize;
                    }
                }
                0x30 => {
                    let off = bytes[pc] as i8;
                    pc += 1;
                    let rhs = pop(&mut stack)?;
                    let lhs = pop(&mut stack)?;
                    if lhs > rhs {
                        pc = (pc as isize + isize::from(off)) as usize;
                    }
                }
                0x31 => {
                    let off = bytes[pc] as i8;
                    pc += 1;
                    let rhs = pop(&mut stack)?;
                    let lhs = pop(&mut stack)?;
                    if lhs <= rhs {
                        pc = (pc as isize + isize::from(off)) as usize;
                    }
                }
                0x32 => {
                    let off = bytes[pc] as i8;
                    pc += 1;
                    let rhs = pop(&mut stack)?;
                    let lhs = pop(&mut stack)?;
                    if lhs < rhs {
                        pc = (pc as isize + isize::from(off)) as usize;
                    }
                }
                0x33 => {
                    let off = bytes[pc] as i8;
                    pc += 1;
                    let rhs = pop(&mut stack)?;
                    let lhs = pop(&mut stack)?;
                    if lhs != rhs {
                        pc = (pc as isize + isize::from(off)) as usize;
                    }
                }
                0x58 => {
                    let rhs = pop(&mut stack)?;
                    let lhs = pop(&mut stack)?;
                    stack.push(lhs.wrapping_add(rhs));
                }
                0x59 | 0xda => {
                    // sub / sub.ovf
                    let rhs = pop(&mut stack)?;
                    let lhs = pop(&mut stack)?;
                    stack.push(lhs.wrapping_sub(rhs));
                }
                0xfe => {
                    let ext = bytes[pc];
                    pc += 1;
                    let rhs = pop(&mut stack)?;
                    let lhs = pop(&mut stack)?;
                    let val = match ext {
                        0x01 => i32::from(lhs == rhs),
                        0x02 => i32::from(lhs > rhs),
                        0x03 => i32::from((lhs as u32) > (rhs as u32)),
                        0x04 => i32::from(lhs < rhs),
                        0x05 => i32::from((lhs as u32) < (rhs as u32)),
                        _ => return Err(format!("Unsupported CIL 0xfe 0x{ext:02x}")),
                    };
                    stack.push(val);
                }
                _ => return Err(format!("Unsupported CIL opcode 0x{op:02x} in {name}")),
            }
        }
        Err(format!("CIL method {name} ended without ret"))
    }
}

fn pop(stack: &mut Vec<i32>) -> Result<i32, String> {
    stack.pop().ok_or_else(|| "CIL stack underflow".to_string())
}
