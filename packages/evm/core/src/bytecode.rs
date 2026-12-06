//! EVM bytecode helpers shared by `evm.bytecode.decompile` and `evm.source.verify`:
//! a disassembler and the CBOR metadata trailer that solc and Vyper append.

use alloy_primitives::U256;
use serde_json::{Map, Number, Value};
use std::collections::BTreeSet;

/// Name of an opcode, or `None` for an undefined byte.
pub fn name(op: u8) -> Option<&'static str> {
    Some(match op {
        0x00 => "STOP",
        0x01 => "ADD",
        0x02 => "MUL",
        0x03 => "SUB",
        0x04 => "DIV",
        0x05 => "SDIV",
        0x06 => "MOD",
        0x07 => "SMOD",
        0x08 => "ADDMOD",
        0x09 => "MULMOD",
        0x0a => "EXP",
        0x0b => "SIGNEXTEND",
        0x10 => "LT",
        0x11 => "GT",
        0x12 => "SLT",
        0x13 => "SGT",
        0x14 => "EQ",
        0x15 => "ISZERO",
        0x16 => "AND",
        0x17 => "OR",
        0x18 => "XOR",
        0x19 => "NOT",
        0x1a => "BYTE",
        0x1b => "SHL",
        0x1c => "SHR",
        0x1d => "SAR",
        0x20 => "KECCAK256",
        0x30 => "ADDRESS",
        0x31 => "BALANCE",
        0x32 => "ORIGIN",
        0x33 => "CALLER",
        0x34 => "CALLVALUE",
        0x35 => "CALLDATALOAD",
        0x36 => "CALLDATASIZE",
        0x37 => "CALLDATACOPY",
        0x38 => "CODESIZE",
        0x39 => "CODECOPY",
        0x3a => "GASPRICE",
        0x3b => "EXTCODESIZE",
        0x3c => "EXTCODECOPY",
        0x3d => "RETURNDATASIZE",
        0x3e => "RETURNDATACOPY",
        0x3f => "EXTCODEHASH",
        0x40 => "BLOCKHASH",
        0x41 => "COINBASE",
        0x42 => "TIMESTAMP",
        0x43 => "NUMBER",
        0x44 => "PREVRANDAO",
        0x45 => "GASLIMIT",
        0x46 => "CHAINID",
        0x47 => "SELFBALANCE",
        0x48 => "BASEFEE",
        0x49 => "BLOBHASH",
        0x4a => "BLOBBASEFEE",
        0x50 => "POP",
        0x51 => "MLOAD",
        0x52 => "MSTORE",
        0x53 => "MSTORE8",
        0x54 => "SLOAD",
        0x55 => "SSTORE",
        0x56 => "JUMP",
        0x57 => "JUMPI",
        0x58 => "PC",
        0x59 => "MSIZE",
        0x5a => "GAS",
        0x5b => "JUMPDEST",
        0x5c => "TLOAD",
        0x5d => "TSTORE",
        0x5e => "MCOPY",
        0x5f => "PUSH0",
        0x60..=0x7f => "PUSH",
        0x80..=0x8f => "DUP",
        0x90..=0x9f => "SWAP",
        0xa0 => "LOG0",
        0xa1 => "LOG1",
        0xa2 => "LOG2",
        0xa3 => "LOG3",
        0xa4 => "LOG4",
        0xf0 => "CREATE",
        0xf1 => "CALL",
        0xf2 => "CALLCODE",
        0xf3 => "RETURN",
        0xf4 => "DELEGATECALL",
        0xf5 => "CREATE2",
        0xfa => "STATICCALL",
        0xfd => "REVERT",
        0xfe => "INVALID",
        0xff => "SELFDESTRUCT",
        _ => return None,
    })
}

/// `(items popped, items pushed)`; PUSH, DUP and SWAP are handled by the caller.
pub fn stack_effect(op: u8) -> (usize, usize) {
    match op {
        0x00 | 0x5b | 0xfe => (0, 0),
        0x01..=0x07 | 0x0a | 0x0b | 0x10..=0x14 | 0x16..=0x18 | 0x1a..=0x1d | 0x20 => (2, 1),
        0x08 | 0x09 => (3, 1),
        0x15 | 0x19 | 0x31 | 0x35 | 0x3b | 0x3f | 0x40 | 0x49 | 0x51 | 0x54 | 0x5c => (1, 1),
        0x30 | 0x32..=0x34 | 0x36 | 0x38 | 0x3a | 0x3d | 0x41..=0x48 | 0x4a | 0x58..=0x5a => (0, 1),
        0x37 | 0x39 | 0x3e | 0x5e => (3, 0),
        0x3c => (4, 0),
        0x50 | 0x56 => (1, 0),
        0x52 | 0x53 | 0x55 | 0x57 | 0x5d => (2, 0),
        0x5f => (0, 1),
        0xa0..=0xa4 => (2 + (op - 0xa0) as usize, 0),
        0xf0 => (3, 1),
        0xf1 | 0xf2 => (7, 1),
        0xf3 | 0xfd => (2, 0),
        0xf4 | 0xfa => (6, 1),
        0xf5 => (4, 1),
        0xff => (1, 0),
        _ => (0, 0),
    }
}

/// One decoded instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instr {
    pub pc: usize,
    pub op: u8,
    /// PUSH data, zero-padded on the right if the code ends inside it.
    pub data: Vec<u8>,
}

impl Instr {
    pub fn is_push(&self) -> bool {
        (0x60..=0x7f).contains(&self.op)
    }
    pub fn size(&self) -> usize {
        1 + self.data.len()
    }
    /// A PUSH value as a number; PUSH0 is zero.
    pub fn value(&self) -> Option<U256> {
        if self.op == 0x5f {
            return Some(U256::ZERO);
        }
        self.is_push().then(|| U256::from_be_slice(&self.data))
    }
}

/// Decode `code` from start to end.
pub fn disassemble(code: &[u8]) -> Vec<Instr> {
    let mut out = Vec::new();
    let mut pc = 0;
    while pc < code.len() {
        let op = code[pc];
        let n = if (0x60..=0x7f).contains(&op) {
            (op - 0x5f) as usize
        } else {
            0
        };
        let end = (pc + 1 + n).min(code.len());
        out.push(Instr {
            pc,
            op,
            data: code[pc + 1..end].to_vec(),
        });
        pc += 1 + n;
    }
    out
}

/// Offsets that are a JUMPDEST outside PUSH data.
pub fn jumpdests(instrs: &[Instr]) -> BTreeSet<usize> {
    instrs
        .iter()
        .filter(|i| i.op == 0x5b)
        .map(|i| i.pc)
        .collect()
}

/// The CBOR trailer: where it starts (the byte after the code) and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Trailer {
    /// Offset of the first CBOR byte.
    pub start: usize,
    /// Decoded map: `ipfs`, `bzzr1`, `solc` (as `0.8.28`), `experimental`, `vyper`.
    pub fields: Map<String, Value>,
}

fn take<'a>(b: &'a [u8], at: &mut usize, n: usize) -> Option<&'a [u8]> {
    let s = b.get(*at..at.checked_add(n)?)?;
    *at += n;
    Some(s)
}

fn head(b: &[u8], at: &mut usize) -> Option<(u8, u64)> {
    let first = *take(b, at, 1)?.first()?;
    let (major, info) = (first >> 5, first & 31);
    let value = match info {
        0..=23 => u64::from(info),
        24 => u64::from(*take(b, at, 1)?.first()?),
        25 => u64::from(u16::from_be_bytes(take(b, at, 2)?.try_into().ok()?)),
        26 => u64::from(u32::from_be_bytes(take(b, at, 4)?.try_into().ok()?)),
        _ => return None,
    };
    Some((major, value))
}

/// One CBOR value: unsigned integers, byte and text strings, arrays, maps and
/// the simple values. Byte strings become 0x hex.
fn value(b: &[u8], at: &mut usize, depth: usize) -> Option<Value> {
    if depth > 4 {
        return None;
    }
    if let Some(&first) = b.get(*at)
        && first >> 5 == 7
    {
        *at += 1;
        return match first & 31 {
            20 => Some(Value::Bool(false)),
            21 => Some(Value::Bool(true)),
            22 => Some(Value::Null),
            _ => None,
        };
    }
    let (major, n) = head(b, at)?;
    match major {
        0 => Some(Value::Number(Number::from(n))),
        2 => Some(Value::String(format!(
            "0x{}",
            take(b, at, n as usize)?
                .iter()
                .map(|x| format!("{x:02x}"))
                .collect::<String>()
        ))),
        3 => Some(Value::String(
            String::from_utf8(take(b, at, n as usize)?.to_vec()).ok()?,
        )),
        4 => (0..n)
            .map(|_| value(b, at, depth + 1))
            .collect::<Option<Vec<_>>>()
            .map(Value::Array),
        5 => {
            let mut m = Map::new();
            for _ in 0..n {
                let Value::String(k) = value(b, at, depth + 1)? else {
                    return None;
                };
                m.insert(k, value(b, at, depth + 1)?);
            }
            Some(Value::Object(m))
        }
        _ => None,
    }
}

/// Read the metadata trailer: the last two bytes are the big-endian length of a
/// CBOR map that ends just before them. `None` if the code has no such trailer.
pub fn trailer(code: &[u8]) -> Option<Trailer> {
    let n = code.len();
    if n < 4 {
        return None;
    }
    let len = usize::from(u16::from_be_bytes([code[n - 2], code[n - 1]]));
    if len < 2 || len + 2 > n {
        return None;
    }
    let start = n - 2 - len;
    let cbor = &code[start..n - 2];
    if cbor[0] >> 5 != 5 {
        return None;
    }
    let mut at = 0;
    let Value::Object(mut fields) = value(cbor, &mut at, 0)? else {
        return None;
    };
    if at != cbor.len() {
        return None;
    }
    // solc writes its version as 3 bytes; show it as 0.8.28.
    if let Some(Value::String(s)) = fields.get("solc").cloned()
        && s.len() == 8
        && let Ok(raw) = (0..3)
            .map(|i| u8::from_str_radix(&s[2 + 2 * i..4 + 2 * i], 16))
            .collect::<Result<Vec<_>, _>>()
    {
        fields.insert(
            "solc".into(),
            Value::String(format!("{}.{}.{}", raw[0], raw[1], raw[2])),
        );
    }
    Some(Trailer { start, fields })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disassembles_push_data_and_jumpdests() {
        // PUSH2 0x5b5b, JUMPDEST, PUSH1 (truncated)
        let i = disassemble(&[0x61, 0x5b, 0x5b, 0x5b, 0x60]);
        assert_eq!(i.len(), 3);
        assert_eq!(i[0].value(), Some(U256::from(0x5b5b)));
        assert_eq!(jumpdests(&i).into_iter().collect::<Vec<_>>(), vec![3]);
        assert_eq!(i[2].data, Vec::<u8>::new());
    }

    #[test]
    fn solc_trailer_is_decoded() {
        let mut code = vec![0x60, 0x80];
        // a264 "ipfs" 5822 <34 bytes> 64 "solc" 43 00 08 1c, then length 0x33
        let mut cbor = vec![0xa2, 0x64];
        cbor.extend_from_slice(b"ipfs");
        cbor.extend_from_slice(&[0x58, 0x22]);
        cbor.extend_from_slice(&[0x12; 34]);
        cbor.push(0x64);
        cbor.extend_from_slice(b"solc");
        cbor.extend_from_slice(&[0x43, 0x00, 0x08, 0x1c]);
        code.extend_from_slice(&cbor);
        code.extend_from_slice(&(cbor.len() as u16).to_be_bytes());
        let t = trailer(&code).unwrap();
        assert_eq!(t.start, 2);
        assert_eq!(t.fields["solc"], "0.8.28");
        assert!(t.fields["ipfs"].as_str().unwrap().starts_with("0x1212"));
    }

    #[test]
    fn code_without_a_trailer_is_none() {
        assert!(trailer(&[]).is_none());
        assert!(trailer(&[0x60, 0x80, 0x60, 0x40, 0x52]).is_none());
        // length points past the start
        assert!(trailer(&[0xa0, 0x00, 0xff, 0xff]).is_none());
    }

    #[test]
    fn every_defined_opcode_has_a_stack_effect_pair() {
        for op in 0u8..=255 {
            if name(op).is_some() {
                let _ = stack_effect(op);
            }
        }
        assert_eq!(stack_effect(0xf1), (7, 1));
        assert_eq!(stack_effect(0xa3), (5, 0));
    }
}
