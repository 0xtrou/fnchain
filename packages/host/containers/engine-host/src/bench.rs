//! `snapfzz-engine-host bench [runs]`: wall time of every golden vector, per API.

use snapfzz_shared_engine::time_vectors;

/// `api, vectors, median_ms, max_ms` for every API of every engine, slowest first.
pub fn run(runs: usize) -> String {
    let mut rows = Vec::new();
    for engine in crate::engines() {
        rows.extend(time_vectors(&engine, runs, &|tag| {
            crate::stress::cases(&engine, tag)
        }));
    }
    rows.sort_by(|a, b| b.worst_median_ms.total_cmp(&a.worst_median_ms));
    let mut out = String::from("api\tvectors\tmedian_ms\tworst_case_median_ms\tmax_ms\n");
    for t in rows {
        out.push_str(&format!(
            "{}\t{}\t{:.3}\t{:.3}\t{:.3}\n",
            t.api, t.vectors, t.median_ms, t.worst_median_ms, t.max_ms
        ));
    }
    out
}

/// Every golden and stress vector that needs no recorded node or tool answer, as JSON, for `scripts/engine-timing.ts`:
/// `[{ api, id, major, job, cases: [{ name, input }] }]`.
pub fn dump() -> String {
    let mut out = Vec::new();
    for engine in crate::engines() {
        for api in engine.apis() {
            let tag = api.tag();
            let mut cases = api.examples();
            cases.extend(crate::stress::cases(&engine, &tag));
            let cases: Vec<serde_json::Value> = cases
                .into_iter()
                .filter(|v| v.get("rpc").is_none() && v.get("tools").is_none())
                .filter(|v| v.get("output").is_some() || v.get("error").is_none())
                .map(|v| serde_json::json!({ "name": v["name"], "input": v["input"] }))
                .collect();
            let (id, version) = tag.split_once('@').unwrap_or((&tag, "1.0.0"));
            out.push(serde_json::json!({
                "api": tag, "id": id, "major": version.split('.').next().and_then(|m| m.parse::<u32>().ok()).unwrap_or(1),
                "job": api.is_job(), "cases": cases,
            }));
        }
    }
    serde_json::Value::Array(out).to_string()
}
