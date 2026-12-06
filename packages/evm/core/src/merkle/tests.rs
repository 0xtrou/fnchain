use super::*;
use snapfzz_shared_engine::MemIo;
use std::collections::BTreeMap;

fn addr(n: u64) -> Address {
    Address::from_slice(&keccak256(n.to_be_bytes())[..20])
}

fn rows(n: u64) -> Vec<(Address, U256)> {
    (0..n)
        .map(|i| (addr(i), U256::from(i * 1000 + 1)))
        .collect()
}

fn leaves(rows: &[(Address, U256)]) -> Vec<B256> {
    rows.iter().map(|(a, v)| leaf_hash(a, v)).collect()
}

fn inline(r: &[(Address, U256)]) -> MerkleInput {
    MerkleInput {
        rows: Some(
            r.iter()
                .map(|(a, v)| Row {
                    address: a.to_checksum(None),
                    amount: v.to_string(),
                })
                .collect(),
        ),
        upload_id: None,
    }
}

fn upload(id: &str) -> MerkleInput {
    MerkleInput {
        rows: None,
        upload_id: Some(id.into()),
    }
}

#[test]
fn every_proof_folds_to_the_root_for_every_size() {
    for n in 1..=70u64 {
        let r = rows(n);
        let l = leaves(&r);
        let tree = Tree::build(l.clone());
        for leaf in &l {
            let proof = tree.proof(leaf).expect("leaf is in the tree");
            assert_eq!(root_from_proof(*leaf, &proof), tree.root(), "n={n}");
        }
    }
}

#[test]
fn a_single_leaf_is_its_own_root_with_an_empty_proof() {
    let l = leaves(&rows(1));
    let tree = Tree::build(l.clone());
    assert_eq!(tree.root(), l[0]);
    assert_eq!(tree.proof(&l[0]), Some(vec![]));
}

#[test]
fn a_wrong_proof_or_leaf_does_not_reach_the_root() {
    let r = rows(9);
    let l = leaves(&r);
    let tree = Tree::build(l.clone());
    let mut proof = tree.proof(&l[3]).unwrap();
    // A different amount is a different leaf.
    let forged = leaf_hash(&r[3].0, &(r[3].1 + U256::from(1)));
    assert_ne!(root_from_proof(forged, &proof), tree.root());
    assert!(tree.proof(&forged).is_none());
    proof[0] = B256::repeat_byte(7);
    assert_ne!(root_from_proof(l[3], &proof), tree.root());
}

#[test]
fn the_root_does_not_depend_on_row_order() {
    let r = rows(31);
    let mut shuffled = r.clone();
    shuffled.reverse();
    shuffled.swap(2, 20);
    assert_eq!(
        Tree::build(leaves(&r)).root(),
        Tree::build(leaves(&shuffled)).root()
    );
}

fn csv(r: &[(Address, U256)]) -> String {
    let mut s = String::from("address,amount\n");
    for (a, v) in r {
        s += &format!("{},{v}\n", a.to_checksum(None));
    }
    s
}

fn run_job(input: MerkleInput, io: &MemIo) -> ApiResult<MerkleOutput> {
    futures::executor::block_on(run(input, Ctx::pure(), Rc::new(io.clone())))
}

#[test]
fn an_upload_and_inline_rows_give_the_same_tree_and_file() {
    let r = rows(2_500);
    let io1 = MemIo::new();
    let out1 = run_job(inline(&r), &io1).unwrap();
    // The upload is read in odd-sized chunks: records straddle them.
    let mut up = BTreeMap::new();
    up.insert("u".to_string(), csv(&r).into_bytes());
    let io2 = MemIo::with_uploads(up, 1_001);
    let out2 = run_job(upload("u"), &io2).unwrap();
    assert_eq!(out1.root, out2.root);
    assert_eq!(out1.total_amount, out2.total_amount);
    let (f1, f2) = (io1.file().unwrap(), io2.file().unwrap());
    assert_eq!(f1.bytes, f2.bytes);
    assert_eq!(f1.rows, 2_500);
    assert_eq!(f1.content_type, "application/x-ndjson");
    // Progress only goes up and stays below 100 (the job finishing is 100).
    let p = io2.progress_log();
    assert!(p.windows(2).all(|w| w[0] <= w[1]) && p.last().is_some_and(|l| *l < 100));
}

#[test]
fn the_result_proofs_verify_against_the_reported_root() {
    let r = rows(300);
    let io = MemIo::new();
    let out = run_job(inline(&r), &io).unwrap();
    let root: B256 = out.root.parse().unwrap();
    let file = io.file().unwrap();
    let mut n = 0;
    for (i, line) in String::from_utf8(file.bytes).unwrap().lines().enumerate() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(v["index"], i);
        let a: Address = v["address"].as_str().unwrap().parse().unwrap();
        let amount = U256::from_str_radix(v["amount"].as_str().unwrap(), 10).unwrap();
        assert_eq!((a, amount), r[i]);
        let proof: Vec<B256> = v["proof"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap().parse().unwrap())
            .collect();
        assert_eq!(root_from_proof(leaf_hash(&a, &amount), &proof), root);
        n += 1;
    }
    assert_eq!(n, 300);
}

#[test]
fn a_large_upload_stays_correct() {
    let r = rows(20_000);
    let mut up = BTreeMap::new();
    up.insert("big".to_string(), csv(&r).into_bytes());
    let io = MemIo::with_uploads(up, 64 * 1024);
    let out = run_job(upload("big"), &io).unwrap();
    assert_eq!(out.leaf_count, 20_000);
    assert_eq!(io.file().unwrap().rows, 20_000);
    assert_eq!(
        out.root,
        util::hex0x(Tree::build(leaves(&r)).root().as_slice())
    );
}

#[test]
fn limits_are_enforced_at_submit() {
    let many = MerkleInput {
        rows: Some(
            (0..(MAX_ROWS + 1) as u64)
                .map(|i| Row {
                    address: addr(i).to_checksum(None),
                    amount: "1".into(),
                })
                .collect(),
        ),
        upload_id: None,
    };
    assert_eq!(validate(&many).unwrap_err().code(), "evm.too_many_rows");
    assert_eq!(
        validate(&upload("upl_ok-1")).unwrap().uploads,
        vec!["upl_ok-1".to_string()]
    );
    assert_eq!(
        validate(&upload("../x")).unwrap_err().code(),
        "invalid_input"
    );
}

#[test]
fn a_csv_line_error_names_the_line() {
    let mut up = BTreeMap::new();
    up.insert(
        "u".to_string(),
        b"address,amount\n0x0000000000000000000000000000000000000001,5\nnope\n".to_vec(),
    );
    let io = MemIo::with_uploads(up, 5);
    let e = run_job(upload("u"), &io).unwrap_err();
    assert_eq!(e.code(), "evm.invalid_csv");
    assert_eq!(e.extra.get("row"), Some(&serde_json::json!(3)));
}
