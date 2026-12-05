//! A small CBOR reader, enough for WebAuthn attestation objects and COSE keys.
//! Definite lengths only; nesting is capped.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Major types 0 and 1 as a signed value.
    Int(i128),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<Value>),
    Map(Vec<(Value, Value)>),
    /// Simple values and floats are read and ignored.
    Other,
}

const MAX_DEPTH: usize = 8;

impl Value {
    pub fn map_get_int(&self, key: i128) -> Option<&Value> {
        self.map_find(|k| matches!(k, Value::Int(i) if *i == key))
    }

    pub fn map_get_text(&self, key: &str) -> Option<&Value> {
        self.map_find(|k| matches!(k, Value::Text(t) if t == key))
    }

    fn map_find(&self, f: impl Fn(&Value) -> bool) -> Option<&Value> {
        match self {
            Value::Map(m) => m.iter().find(|(k, _)| f(k)).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i128> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Value::Bytes(b) => Some(b),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(t) => Some(t),
            _ => None,
        }
    }
}

/// Parse one item from the start of `data`; returns it and the bytes it used.
pub fn parse(data: &[u8]) -> Option<(Value, usize)> {
    let mut r = Reader { data, pos: 0 };
    let v = r.item(0)?;
    Some((v, r.pos))
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let end = self.pos.checked_add(n)?;
        let s = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(s)
    }

    fn uint(&mut self, n: usize) -> Option<u64> {
        let b = self.take(n)?;
        Some(b.iter().fold(0u64, |a, x| (a << 8) | *x as u64))
    }

    /// The argument of the initial byte; `None` for indefinite lengths.
    fn arg(&mut self, info: u8) -> Option<u64> {
        match info {
            0..=23 => Some(info as u64),
            24 => self.uint(1),
            25 => self.uint(2),
            26 => self.uint(4),
            27 => self.uint(8),
            _ => None,
        }
    }

    fn item(&mut self, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        let head = *self.take(1)?.first()?;
        let (major, info) = (head >> 5, head & 0x1f);
        if major == 7 {
            let skip = match info {
                0..=23 => 0,
                24 => 1,
                25 => 2,
                26 => 4,
                27 => 8,
                _ => return None,
            };
            self.take(skip)?;
            return Some(Value::Other);
        }
        let n = self.arg(info)?;
        match major {
            0 => Some(Value::Int(n as i128)),
            1 => Some(Value::Int(-1 - n as i128)),
            2 => Some(Value::Bytes(self.take(usize::try_from(n).ok()?)?.to_vec())),
            3 => {
                let b = self.take(usize::try_from(n).ok()?)?;
                Some(Value::Text(String::from_utf8(b.to_vec()).ok()?))
            }
            4 => {
                let n = usize::try_from(n).ok()?;
                if n > self.data.len() {
                    return None;
                }
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(self.item(depth + 1)?);
                }
                Some(Value::Array(v))
            }
            5 => {
                let n = usize::try_from(n).ok()?;
                if n > self.data.len() {
                    return None;
                }
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    let k = self.item(depth + 1)?;
                    let val = self.item(depth + 1)?;
                    v.push((k, val));
                }
                Some(Value::Map(v))
            }
            // Tag: the content follows.
            _ => self.item(depth + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_maps_and_ints() {
        // {1: 2, 3: -7, -1: h'0102', "a": "b"} then a stray byte
        let data = [
            0xa4, 0x01, 0x02, 0x03, 0x26, 0x20, 0x42, 0x01, 0x02, 0x61, b'a', 0x61, b'b', 0xff,
        ];
        let (v, used) = parse(&data).unwrap();
        assert_eq!(used, data.len() - 1);
        assert_eq!(v.map_get_int(1).and_then(Value::as_int), Some(2));
        assert_eq!(v.map_get_int(3).and_then(Value::as_int), Some(-7));
        assert_eq!(
            v.map_get_int(-1).and_then(Value::as_bytes),
            Some(&[1u8, 2][..])
        );
        assert_eq!(v.map_get_text("a").and_then(Value::as_text), Some("b"));
    }

    #[test]
    fn rejects_truncated_and_indefinite() {
        assert!(parse(&[0xa1, 0x01]).is_none());
        assert!(parse(&[0x5f, 0x41, 0x01, 0xff]).is_none());
        assert!(parse(&[0x44, 1, 2]).is_none());
        assert!(parse(&[]).is_none());
    }
}
