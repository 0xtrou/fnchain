//! Control-flow analysis for `evm.bytecode.decompile`: find the function dispatcher and
//! walk each function with a small abstract interpreter.
//!
//! The interpreter keeps a stack of "known constant or unknown" values. That is
//! enough to follow `PUSH dest; JUMP`, internal calls that push a return
//! address, and branches on constants, and to read constant storage slots and
//! event topics. It does not model memory, so a slot computed with KECCAK256
//! (a mapping or dynamic array element) is reported as a dynamic access.

use crate::bytecode::{Instr, disassemble, jumpdests, stack_effect};
use alloy_primitives::U256;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Instructions one function walk may execute before it is cut off.
pub const BUDGET: usize = 60_000;
/// Instructions after a function's entry in which CALLVALUE marks it non-payable.
const GUARD_WINDOW: usize = 14;
const MAX_STACK: usize = 1024;

pub struct Program {
    pub instrs: Vec<Instr>,
    at: HashMap<usize, usize>,
    pub dests: BTreeSet<usize>,
}

impl Program {
    pub fn new(code: &[u8]) -> Self {
        let instrs = disassemble(code);
        let at = instrs.iter().enumerate().map(|(i, x)| (x.pc, i)).collect();
        let dests = jumpdests(&instrs);
        Program { instrs, at, dests }
    }
}

/// A selector found in the dispatcher and the offset of its function body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub selector: [u8; 4],
    pub entry: usize,
}

fn selector_of(i: &Instr) -> Option<[u8; 4]> {
    let v = i.value()?;
    if i.op == 0x5f || v > U256::from(u32::MAX) || !(0x60..=0x63).contains(&i.op) {
        return None;
    }
    Some(v.to::<u32>().to_be_bytes())
}

/// Find `PUSH sel; [DUP|SWAP]; EQ; PUSH dest; JUMPI` (solc) and
/// `PUSH sel; DUP; XOR; PUSH dest; JUMPI` (Vyper, where the body follows the JUMPI).
pub fn dispatcher(p: &Program) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for (i, ins) in p.instrs.iter().enumerate() {
        let Some(selector) = selector_of(ins) else {
            continue;
        };
        let mut j = i + 1;
        while p
            .instrs
            .get(j)
            .is_some_and(|x| (0x80..=0x9f).contains(&x.op))
        {
            j += 1;
        }
        let (Some(cmp), Some(dest), Some(jump)) =
            (p.instrs.get(j), p.instrs.get(j + 1), p.instrs.get(j + 2))
        else {
            continue;
        };
        if jump.op != 0x57 || !dest.is_push() {
            continue;
        }
        // The XOR form jumps away on a mismatch and falls into the body, which
        // is not a JUMPDEST; the EQ form jumps to the body, which is.
        let (entry, is_body) = match (cmp.op, dest.value()) {
            (0x14, Some(d)) if d < U256::from(usize::MAX) => {
                (d.to::<usize>(), p.dests.contains(&d.to::<usize>()))
            }
            (0x18, _) => (jump.pc + 1, p.at.contains_key(&(jump.pc + 1))),
            _ => continue,
        };
        if is_body && !out.iter().any(|e| e.selector == selector) {
            out.push(Entry { selector, entry });
        }
    }
    out
}

/// What a walk from one entry found.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub reads: BTreeSet<U256>,
    pub writes: BTreeSet<U256>,
    pub dynamic_reads: bool,
    pub dynamic_writes: bool,
    pub events: BTreeSet<U256>,
    /// Opcodes of interest that some path reaches: CALL, STATICCALL, DELEGATECALL, CALLCODE, CREATE, CREATE2, SELFDESTRUCT.
    pub ops: BTreeSet<u8>,
    /// CALLVALUE ran right after the entry on some path.
    pub rejects_value: bool,
    /// The step budget ran out before every path ended.
    pub truncated: bool,
}

struct State {
    pc: usize,
    stack: Vec<Option<U256>>,
    steps: usize,
}

fn pop(s: &mut Vec<Option<U256>>) -> Option<U256> {
    s.pop().flatten()
}

fn fold(op: u8, a: Option<U256>, b: Option<U256>) -> Option<U256> {
    let (a, b) = (a?, b?);
    let flag = |x: bool| if x { U256::from(1) } else { U256::ZERO };
    Some(match op {
        0x01 => a.wrapping_add(b),
        0x03 => a.wrapping_sub(b),
        0x10 => flag(a < b),
        0x11 => flag(a > b),
        0x14 => flag(a == b),
        0x16 => a & b,
        0x17 => a | b,
        0x18 => a ^ b,
        0x1b => {
            if a >= U256::from(256) {
                U256::ZERO
            } else {
                b << a.to::<usize>()
            }
        }
        0x1c => {
            if a >= U256::from(256) {
                U256::ZERO
            } else {
                b >> a.to::<usize>()
            }
        }
        _ => return None,
    })
}

/// Walk every path from `entry` that the interpreter can follow.
pub fn explore(p: &Program, entry: usize, budget: usize) -> Facts {
    let mut facts = Facts::default();
    let mut seen: HashSet<(usize, Vec<Option<U256>>)> = HashSet::new();
    let mut spent = 0usize;
    let mut work = vec![State {
        pc: entry,
        stack: Vec::new(),
        steps: 0,
    }];
    'paths: while let Some(mut st) = work.pop() {
        loop {
            if spent >= budget {
                facts.truncated = true;
                break 'paths;
            }
            let Some(&idx) = p.at.get(&st.pc) else {
                break;
            };
            let ins = &p.instrs[idx];
            // A state seen before has nothing new to show.
            if ins.op == 0x5b {
                let top: Vec<_> = st.stack.iter().rev().take(8).cloned().collect();
                if !seen.insert((st.pc, top)) {
                    break;
                }
            }
            spent += 1;
            st.steps += 1;
            let op = ins.op;
            let mut next = st.pc + ins.size();
            match op {
                0x5b => {}
                0x5f..=0x7f => st.stack.push(ins.value()),
                0x80..=0x8f => {
                    let n = (op - 0x7f) as usize;
                    let v = st.stack.len().checked_sub(n).and_then(|i| st.stack[i]);
                    st.stack.push(v);
                }
                0x90..=0x9f => {
                    let n = (op - 0x8f) as usize;
                    while st.stack.len() <= n {
                        st.stack.insert(0, None);
                    }
                    let top = st.stack.len() - 1;
                    st.stack.swap(top, top - n);
                }
                0x50 => {
                    pop(&mut st.stack);
                }
                0x00 | 0xf3 | 0xfd | 0xfe => break,
                0xff => {
                    facts.ops.insert(op);
                    break;
                }
                0x56 => match pop(&mut st.stack) {
                    Some(d) if d < U256::from(usize::MAX) && p.dests.contains(&d.to::<usize>()) => {
                        next = d.to::<usize>();
                    }
                    _ => break,
                },
                0x57 => {
                    let dest = pop(&mut st.stack);
                    let cond = pop(&mut st.stack);
                    let target = dest
                        .filter(|d| *d < U256::from(usize::MAX))
                        .map(|d| d.to::<usize>())
                        .filter(|d| p.dests.contains(d));
                    match (cond, target) {
                        // Never taken: fall through.
                        (Some(c), _) if c.is_zero() => {}
                        (Some(_), Some(t)) => next = t,
                        (Some(_), None) => break,
                        // Unknown condition: walk the jump later, fall through now.
                        (None, Some(t)) => work.push(State {
                            pc: t,
                            stack: st.stack.clone(),
                            steps: st.steps,
                        }),
                        (None, None) => {}
                    }
                }
                0x54 => {
                    match pop(&mut st.stack) {
                        Some(k) => facts.reads.insert(k),
                        None => {
                            facts.dynamic_reads = true;
                            false
                        }
                    };
                    st.stack.push(None);
                }
                0x55 => {
                    match pop(&mut st.stack) {
                        Some(k) => facts.writes.insert(k),
                        None => {
                            facts.dynamic_writes = true;
                            false
                        }
                    };
                    pop(&mut st.stack);
                }
                0x34 => {
                    if st.steps <= GUARD_WINDOW {
                        facts.rejects_value = true;
                    }
                    st.stack.push(None);
                }
                0xa0..=0xa4 => {
                    pop(&mut st.stack);
                    pop(&mut st.stack);
                    for i in 0..(op - 0xa0) {
                        let t = pop(&mut st.stack);
                        if i == 0
                            && let Some(t) = t
                        {
                            facts.events.insert(t);
                        }
                    }
                }
                0xf0 | 0xf1 | 0xf2 | 0xf4 | 0xf5 | 0xfa => {
                    facts.ops.insert(op);
                    let (pops, pushes) = stack_effect(op);
                    for _ in 0..pops {
                        pop(&mut st.stack);
                    }
                    for _ in 0..pushes {
                        st.stack.push(None);
                    }
                }
                0x01 | 0x03 | 0x10 | 0x11 | 0x14 | 0x16..=0x18 | 0x1b | 0x1c => {
                    let (a, b) = (pop(&mut st.stack), pop(&mut st.stack));
                    st.stack.push(fold(op, a, b));
                }
                0x15 => {
                    let a = pop(&mut st.stack);
                    st.stack.push(a.map(|x| {
                        if x.is_zero() {
                            U256::from(1)
                        } else {
                            U256::ZERO
                        }
                    }));
                }
                _ => {
                    let (pops, pushes) = stack_effect(op);
                    for _ in 0..pops {
                        pop(&mut st.stack);
                    }
                    for _ in 0..pushes {
                        st.stack.push(None);
                    }
                }
            }
            if st.stack.len() > MAX_STACK {
                break;
            }
            st.pc = next;
        }
    }
    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PUSH1 0x2a PUSH1 0x01 SSTORE STOP, behind a one-function dispatcher.
    fn tiny() -> Vec<u8> {
        vec![
            0x60, 0x00, 0x35, 0x60, 0xe0, 0x1c, // calldata selector
            0x80, 0x63, 0xde, 0xad, 0xbe, 0xef, 0x14, 0x60, 0x12, 0x57, // eq -> 0x12
            0x00, 0x00, // pad
            0x5b, 0x34, 0x15, 0x60, 0x1c, 0x57, 0x60, 0x00, 0x80,
            0xfd, // 0x12: callvalue guard
            0x5b, 0x60, 0x2a, 0x60, 0x01, 0x55, 0x00, // 0x1c ... store 0x2a at slot 1
        ]
    }

    #[test]
    fn finds_the_selector_and_its_entry() {
        let p = Program::new(&tiny());
        let d = dispatcher(&p);
        assert_eq!(
            d,
            vec![Entry {
                selector: [0xde, 0xad, 0xbe, 0xef],
                entry: 0x12
            }]
        );
    }

    #[test]
    fn walks_a_function_and_finds_the_write_and_the_value_guard() {
        let p = Program::new(&tiny());
        let f = explore(&p, 0x12, BUDGET);
        assert_eq!(
            f.writes.into_iter().collect::<Vec<_>>(),
            vec![U256::from(1)]
        );
        assert!(f.rejects_value);
        assert!(!f.dynamic_writes && !f.truncated);
    }

    #[test]
    fn follows_an_internal_call_through_a_pushed_return_address() {
        // PUSH1 ret; PUSH1 fn; JUMP; ret: STOP; fn: PUSH1 7 SLOAD POP JUMP(ret)
        let code = vec![
            0x60, 0x06, 0x60, 0x08, 0x56, 0x00, 0x00, 0x00, // 0..7
            0x5b, 0x60, 0x07, 0x54, 0x50,
            0x56, // fn at 8: sload slot 7; POP; JUMP to the return address under it
        ];
        // The return address 6 is not a JUMPDEST in this tiny program, so the jump ends the path;
        // the read must still be found.
        let p = Program::new(&code);
        let f = explore(&p, 0, BUDGET);
        assert!(f.reads.contains(&U256::from(7)));
    }

    #[test]
    fn unknown_keys_are_dynamic_and_a_loop_ends() {
        // JUMPDEST CALLDATASIZE SLOAD POP PUSH1 0 JUMP: loops forever on the same state
        let code = vec![0x5b, 0x36, 0x54, 0x50, 0x60, 0x00, 0x56];
        let p = Program::new(&code);
        let f = explore(&p, 0, BUDGET);
        assert!(f.dynamic_reads && !f.truncated);
    }

    #[test]
    fn a_tiny_budget_truncates() {
        let p = Program::new(&tiny());
        assert!(explore(&p, 0x12, 2).truncated);
    }
}
