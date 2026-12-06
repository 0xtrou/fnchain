//! Merkle-Patricia trie proof verification (Yellow Paper appendix D).
//!
//! A proof is the list of RLP nodes from the root down to the key, as returned
//! by `eth_getProof`. `lookup` walks it with the key's nibbles, checks that each
//! node hashes to the reference its parent holds, and says whether the key holds
//! a value or provably holds none. Pure: no node, no clock.

use alloy_primitives::{B256, keccak256};
use alloy_rlp::Header;

/// Keccak-256 of the RLP of an empty string: the root of an empty trie.
pub const EMPTY_ROOT: B256 = B256::new([
    0x56, 0xe8, 0x1f, 0x17, 0x1b, 0xcc, 0x55, 0xa6, 0xff, 0x83, 0x45, 0xe6, 0x92, 0xc0, 0xf8, 0x6e,
    0x5b, 0x48, 0xe0, 0x1b, 0x99, 0x6c, 0xad, 0xc0, 0x01, 0x62, 0x2f, 0xb5, 0xe3, 0x63, 0xb4, 0x21,
]);

/// What a proof shows about a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// The key holds this value (the payload of the leaf, still RLP-encoded by the trie's user).
    Found(Vec<u8>),
    /// The key is provably not in the trie.
    Absent,
}

/// One RLP item of a node: its full encoding, its payload, and whether it is a list.
struct Item<'a> {
    raw: &'a [u8],
    payload: &'a [u8],
    list: bool,
}

/// Split an RLP list into its items. `None` if `node` is not exactly one list.
fn items(node: &[u8]) -> Option<Vec<Item<'_>>> {
    let mut buf = node;
    let h = Header::decode(&mut buf).ok()?;
    if !h.list || buf.len() != h.payload_length {
        return None;
    }
    let mut out = Vec::new();
    while !buf.is_empty() {
        let start = buf;
        let mut probe = buf;
        let ih = Header::decode(&mut probe).ok()?;
        let head = start.len() - probe.len();
        let total = head.checked_add(ih.payload_length)?;
        if total > start.len() {
            return None;
        }
        out.push(Item {
            raw: &start[..total],
            payload: &start[head..total],
            list: ih.list,
        });
        buf = &start[total..];
    }
    Some(out)
}

/// The nibbles of `key`, high nibble first.
pub fn nibbles(key: &[u8]) -> Vec<u8> {
    key.iter().flat_map(|b| [b >> 4, b & 0x0f]).collect()
}

/// Hex-prefix decode: (is_leaf, nibbles).
fn hex_prefix(path: &[u8]) -> Option<(bool, Vec<u8>)> {
    let first = *path.first()?;
    let flag = first >> 4;
    if flag > 3 {
        return None;
    }
    let mut out = Vec::new();
    if flag & 1 == 1 {
        out.push(first & 0x0f);
    } else if first & 0x0f != 0 {
        return None;
    }
    out.extend(nibbles(&path[1..]));
    Some((flag >= 2, out))
}

/// How a parent refers to a child.
enum Reference<'a> {
    /// The child is a separate proof node with this hash.
    Hash(B256),
    /// The child is shorter than 32 bytes and sits inside its parent.
    Inline(&'a [u8]),
    /// There is no child.
    Empty,
}

fn reference<'a>(item: &Item<'a>) -> Result<Reference<'a>, String> {
    if item.list {
        return Ok(Reference::Inline(item.raw));
    }
    match item.payload.len() {
        0 => Ok(Reference::Empty),
        32 => Ok(Reference::Hash(B256::from_slice(item.payload))),
        _ => Err("a child reference is neither empty, a hash nor an inline node".into()),
    }
}

/// Walk `proof` from `root` along `key` (the trie key: for the state trie, the
/// keccak of the address; for a storage trie, the keccak of the slot).
///
/// `Err` means the proof is not a valid proof for this root: a node does not
/// hash to its reference, a node is malformed, the proof ends early, or it has
/// nodes the walk did not use.
pub fn lookup(root: B256, key: &[u8], proof: &[Vec<u8>]) -> Result<Lookup, String> {
    if proof.is_empty() {
        return if root == EMPTY_ROOT {
            Ok(Lookup::Absent)
        } else {
            Err("the proof is empty but the root is not the empty trie".into())
        };
    }
    let path = nibbles(key);
    let mut at = 0usize;
    let mut used = 0usize;
    let mut next = Reference::Hash(root);
    loop {
        let node: &[u8] = match next {
            Reference::Empty => return finish(used, proof.len(), Lookup::Absent),
            Reference::Hash(h) => {
                let node = proof
                    .get(used)
                    .ok_or("the proof ends before the key does")?;
                used += 1;
                if keccak256(node) != h {
                    return Err(format!(
                        "proof node {} does not hash to its reference",
                        used - 1
                    ));
                }
                node
            }
            Reference::Inline(raw) => raw,
        };
        let parts = items(node).ok_or("a proof node is not an RLP list")?;
        match parts.len() {
            17 => {
                if at == path.len() {
                    let v = &parts[16];
                    let out = if v.payload.is_empty() {
                        Lookup::Absent
                    } else {
                        Lookup::Found(v.payload.to_vec())
                    };
                    return finish(used, proof.len(), out);
                }
                next = reference(&parts[path[at] as usize])?;
                at += 1;
            }
            2 => {
                let (leaf, p) = hex_prefix(parts[0].payload).ok_or("a node has a bad path")?;
                let rest = &path[at..];
                if leaf {
                    let out = if rest == p.as_slice() {
                        Lookup::Found(parts[1].payload.to_vec())
                    } else {
                        Lookup::Absent
                    };
                    return finish(used, proof.len(), out);
                }
                if p.is_empty() {
                    return Err("an extension node has an empty path".into());
                }
                if !rest.starts_with(&p) {
                    return finish(used, proof.len(), Lookup::Absent);
                }
                at += p.len();
                next = reference(&parts[1])?;
            }
            n => return Err(format!("a node has {n} items, not 2 or 17")),
        }
    }
}

fn finish(used: usize, total: usize, out: Lookup) -> Result<Lookup, String> {
    if used == total {
        Ok(out)
    } else {
        Err("the proof has nodes the path does not use".into())
    }
}

/// The fields of an account leaf: `[nonce, balance, storageRoot, codeHash]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountLeaf {
    pub nonce: u64,
    pub balance: alloy_primitives::U256,
    pub storage_root: B256,
    pub code_hash: B256,
}

pub fn decode_account(value: &[u8]) -> Result<AccountLeaf, String> {
    let p = items(value).ok_or("the account is not an RLP list")?;
    if p.len() != 4 || p.iter().any(|i| i.list) {
        return Err("the account must be a list of 4 byte strings".into());
    }
    let num = |i: &Item<'_>, max: usize| -> Result<Vec<u8>, String> {
        if i.payload.len() > max || i.payload.first() == Some(&0) {
            return Err("an account number is too long or has leading zeros".into());
        }
        Ok(i.payload.to_vec())
    };
    let nonce = num(&p[0], 8)?;
    let balance = num(&p[1], 32)?;
    if p[2].payload.len() != 32 || p[3].payload.len() != 32 {
        return Err("storageRoot and codeHash must be 32 bytes".into());
    }
    Ok(AccountLeaf {
        nonce: nonce.iter().fold(0u64, |a, b| (a << 8) | u64::from(*b)),
        balance: alloy_primitives::U256::from_be_slice(&balance),
        storage_root: B256::from_slice(p[2].payload),
        code_hash: B256::from_slice(p[3].payload),
    })
}

/// A storage value: the leaf holds the RLP string of the integer without leading zeros.
pub fn decode_storage_value(value: &[u8]) -> Result<alloy_primitives::U256, String> {
    let mut buf = value;
    let h = Header::decode(&mut buf).map_err(|_| "the storage value is not RLP")?;
    if h.list || buf.len() != h.payload_length || h.payload_length > 32 {
        return Err("the storage value must be one byte string of at most 32 bytes".into());
    }
    if buf.first() == Some(&0) {
        return Err("the storage value has leading zeros".into());
    }
    Ok(alloy_primitives::U256::from_be_slice(buf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_primitives::Bytes;
    use alloy_trie::{HashBuilder, Nibbles, proof::ProofRetainer};

    /// A trie over `keys` (values derived from the key), and the proof for `target`.
    fn build(keys: &[[u8; 32]], target: &[u8; 32]) -> (B256, Vec<Vec<u8>>) {
        let mut sorted: Vec<[u8; 32]> = keys.to_vec();
        sorted.sort();
        sorted.dedup();
        let retainer = ProofRetainer::new(vec![Nibbles::unpack(target)]);
        let mut hb = HashBuilder::default().with_proof_retainer(retainer);
        for k in &sorted {
            let value = alloy_rlp::encode(&k[..5 + (k[0] as usize % 20)]);
            hb.add_leaf(Nibbles::unpack(k), &value);
        }
        let root = hb.root();
        let proof = hb
            .take_proof_nodes()
            .matching_nodes_sorted(&Nibbles::unpack(target))
            .into_iter()
            .map(|(_, b): (Nibbles, Bytes)| b.to_vec())
            .collect();
        (root, proof)
    }

    fn key(n: u64) -> [u8; 32] {
        keccak256(n.to_be_bytes()).0
    }

    #[test]
    fn empty_root_constant_is_keccak_of_empty_string() {
        assert_eq!(EMPTY_ROOT, keccak256([0x80]));
    }

    #[test]
    fn inclusion_and_exclusion_agree_with_the_reference_builder() {
        for size in [1u64, 2, 3, 16, 17, 100, 400] {
            let keys: Vec<[u8; 32]> = (0..size).map(key).collect();
            for t in [0, size / 2, size - 1] {
                let (root, proof) = build(&keys, &key(t));
                let got = lookup(root, &key(t), &proof).unwrap();
                let want = alloy_rlp::encode(&key(t)[..5 + (key(t)[0] as usize % 20)]);
                assert_eq!(got, Lookup::Found(want), "size {size} key {t}");
                // A key that is not in the trie.
                let absent = key(10_000 + t);
                let (root, proof) = build(&keys, &absent);
                assert_eq!(lookup(root, &absent, &proof).unwrap(), Lookup::Absent);
            }
        }
    }

    #[test]
    fn tampering_is_refused() {
        let keys: Vec<[u8; 32]> = (0..50).map(key).collect();
        let (root, proof) = build(&keys, &key(7));
        // Flip a byte in each node in turn.
        for i in 0..proof.len() {
            let mut bad = proof.clone();
            let last = bad[i].len() - 1;
            bad[i][last] ^= 1;
            assert!(lookup(root, &key(7), &bad).is_err(), "node {i}");
        }
        // Wrong root, truncated, extended and wrong key.
        assert!(lookup(B256::repeat_byte(1), &key(7), &proof).is_err());
        assert!(lookup(root, &key(7), &proof[..proof.len() - 1]).is_err());
        let mut longer = proof.clone();
        longer.push(proof[0].clone());
        assert!(lookup(root, &key(7), &longer).is_err());
        assert_ne!(
            lookup(root, &key(8), &proof).ok(),
            Some(lookup(root, &key(7), &proof).unwrap())
        );
        assert!(lookup(root, &key(7), &[]).is_err());
        assert_eq!(lookup(EMPTY_ROOT, &key(7), &[]).unwrap(), Lookup::Absent);
    }

    #[test]
    fn garbage_never_panics() {
        let root = B256::repeat_byte(9);
        for node in [
            vec![],
            vec![0xc0],
            vec![0xff; 40],
            vec![0xf8, 0xff],
            vec![0x80],
        ] {
            let _ = lookup(root, &key(1), &[node]);
        }
    }

    #[test]
    fn account_and_storage_decoding() {
        let acct = alloy_rlp::encode(alloy_trie::TrieAccount {
            nonce: 7,
            balance: alloy_primitives::U256::from(5),
            storage_root: B256::repeat_byte(1),
            code_hash: B256::repeat_byte(2),
        });
        let a = decode_account(&acct).unwrap();
        assert_eq!((a.nonce, a.balance.to::<u64>()), (7, 5));
        assert!(decode_account(&[0xc0]).is_err());
        assert_eq!(
            decode_storage_value(&alloy_rlp::encode(alloy_primitives::U256::from(300))).unwrap(),
            alloy_primitives::U256::from(300)
        );
        assert!(decode_storage_value(&[0x82, 0x00, 0x01]).is_err());
    }
}
