//! Identifiers. Randomness is passed in, so this module stays pure; Workers get
//! bytes from `crypto.getRandomValues` (getrandom).

const B62: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Base62 of a big-endian byte string, fixed width for the input length.
pub fn base62(bytes: &[u8]) -> String {
    let mut num: Vec<u8> = bytes.to_vec();
    let width = ((bytes.len() * 8) as f64 / 62f64.log2()).ceil() as usize;
    let mut out = Vec::with_capacity(width);
    for _ in 0..width {
        let mut rem: u32 = 0;
        for byte in num.iter_mut() {
            let acc = (rem << 8) | *byte as u32;
            *byte = (acc / 62) as u8;
            rem = acc % 62;
        }
        out.push(B62[rem as usize]);
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// `prefix_` + base62 of the random bytes. `id("key", &[..16])`.
pub fn id(prefix: &str, random: &[u8]) -> String {
    format!("{prefix}_{}", base62(random))
}

/// UUIDv7 (RFC 9562) from a millisecond timestamp and 10 random bytes.
pub fn uuid_v7(ms: i64, random: &[u8; 10]) -> String {
    let mut b = [0u8; 16];
    let ts = (ms as u64).to_be_bytes();
    b[..6].copy_from_slice(&ts[2..8]);
    b[6..].copy_from_slice(random);
    b[6] = (b[6] & 0x0f) | 0x70;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex::encode(b);
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}

/// Request id: `req_` + UUIDv7 without dashes. Doubles as the raw event id.
pub fn request_id(ms: i64, random: &[u8; 10]) -> String {
    format!("req_{}", uuid_v7(ms, random).replace('-', ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base62_width() {
        assert_eq!(base62(&[0u8; 32]).len(), 43);
        assert_eq!(base62(&[255u8; 32]).len(), 43);
        assert_eq!(base62(&[0, 61]), "00z");
    }

    #[test]
    fn uuid_v7_layout() {
        let u = uuid_v7(0x0190_0000_0000, &[0xff; 10]);
        assert_eq!(&u[14..15], "7");
        assert!(matches!(&u[19..20], "8" | "9" | "a" | "b"));
        assert_eq!(request_id(1, &[0; 10]).len(), 36);
    }
}
