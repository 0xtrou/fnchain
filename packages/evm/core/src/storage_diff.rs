//! `evm.storage.diff`: compare the storage layouts of two versions of an
//! implementation (solc `storageLayout`) and flag upgrades that move, retype or
//! overwrite existing state.
//!
//! The rules, for each variable of the old layout:
//! - the same label at the same slot and offset with the same type is unchanged;
//! - the same label somewhere else is `moved` (error);
//! - the same position with another type is `type_changed` (error);
//! - the same position and type with another label is `renamed` (warning);
//! - a struct that only gained members at its end is `struct_extended` (warning);
//! - a variable with no match is `deleted` (warning if nothing new uses its
//!   storage, error if something does).
//!
//! A new variable that does not overlap old storage and starts after the last
//! old variable is `appended` (info). One that overlaps old storage is
//! `collision` (error); one in a gap left by a removed variable is `gap_reuse`
//! (warning).

use crate::errors;
use alloy_primitives::U256;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;
use std::collections::BTreeMap;

pub const MAX_VARIABLES: usize = 4096;
const MAX_DEPTH: usize = 16;

/// A number that solc writes as a string or as a JSON integer.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Num {
    Text(String),
    Int(u64),
}

impl Num {
    fn get(&self, what: &str) -> ApiResult<U256> {
        let parsed = match self {
            Num::Int(n) => Some(U256::from(*n)),
            Num::Text(s) => U256::from_str_radix(s, 10).ok(),
        };
        parsed.ok_or_else(|| {
            ApiError::new(
                &errors::INVALID_STORAGE_LAYOUT,
                format!("{what} is not a non-negative integer."),
            )
        })
    }
}

/// One variable of a layout (or one member of a struct).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Variable {
    pub label: String,
    /// Byte offset inside the slot.
    pub offset: Num,
    pub slot: Num,
    /// Key into `types`.
    #[serde(rename = "type")]
    pub type_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TypeInfo {
    pub encoding: String,
    pub label: String,
    pub number_of_bytes: Num,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub base: Option<String>,
    #[serde(default)]
    pub members: Option<Vec<Variable>>,
}

/// solc's `storageLayout` output for one contract.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Layout {
    pub storage: Vec<Variable>,
    #[serde(default)]
    pub types: BTreeMap<String, TypeInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiffInput {
    /// Layout of the implementation that is live.
    pub old: Layout,
    /// Layout of the implementation you want to upgrade to.
    pub new: Layout,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Place {
    pub label: String,
    /// Slot as a decimal string.
    pub slot: String,
    pub offset: u64,
    /// Readable type, for example `mapping(address => uint256)`.
    pub r#type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Finding {
    /// `error`, `warning` or `info`.
    pub severity: String,
    /// `moved`, `type_changed`, `deleted`, `collision`, `renamed`, `struct_extended`, `gap_reuse` or `appended`.
    pub kind: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old: Option<Place>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new: Option<Place>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DiffOutput {
    /// True if no finding is an error: existing state keeps its meaning.
    pub compatible: bool,
    pub findings: Vec<Finding>,
    pub old_variables: usize,
    pub new_variables: usize,
    pub summary: String,
}

/// A variable resolved against its layout.
struct Slotted<'a> {
    var: &'a Variable,
    slot: U256,
    offset: u64,
    start: U256,
    end: U256,
    canon: String,
    readable: String,
}

fn invalid(msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::INVALID_STORAGE_LAYOUT, msg)
}

fn type_of<'a>(l: &'a Layout, id: &str) -> ApiResult<&'a TypeInfo> {
    l.types
        .get(id)
        .ok_or_else(|| invalid(format!("Type `{id}` is used but not in `types`.")))
}

/// A description of the type that ignores AST ids and struct names but keeps
/// everything that changes how the bytes are read.
fn canon(l: &Layout, id: &str, depth: usize) -> ApiResult<String> {
    if depth > MAX_DEPTH {
        return Ok("…".into());
    }
    let t = type_of(l, id)?;
    let size = t.number_of_bytes.get("numberOfBytes")?;
    Ok(match t.encoding.as_str() {
        "mapping" => {
            let (k, v) = (
                t.key
                    .as_deref()
                    .ok_or_else(|| invalid("A mapping type has no `key`."))?,
                t.value
                    .as_deref()
                    .ok_or_else(|| invalid("A mapping type has no `value`."))?,
            );
            format!(
                "mapping({}=>{})",
                canon(l, k, depth + 1)?,
                canon(l, v, depth + 1)?
            )
        }
        "dynamic_array" => {
            let b = t
                .base
                .as_deref()
                .ok_or_else(|| invalid("An array type has no `base`."))?;
            format!("{}[]", canon(l, b, depth + 1)?)
        }
        _ if t.members.is_some() => {
            let mut parts = Vec::new();
            for m in t.members.iter().flatten() {
                parts.push(format!(
                    "{}:{}:{}",
                    m.slot.get("member slot")?,
                    m.offset.get("member offset")?,
                    canon(l, &m.type_id, depth + 1)?
                ));
            }
            format!("struct{{{}}}", parts.join(","))
        }
        _ if t.base.is_some() => {
            let b = t.base.as_deref().unwrap_or_default();
            format!("{}[{size}B]", canon(l, b, depth + 1)?)
        }
        _ => {
            // A contract or interface reference is an address on the wire.
            let label = if t.label.starts_with("contract ") {
                "address"
            } else {
                t.label.as_str()
            };
            format!("{label}/{size}")
        }
    })
}

fn resolve(l: &Layout) -> ApiResult<Vec<Slotted<'_>>> {
    if l.storage.len() > MAX_VARIABLES || l.types.len() > MAX_VARIABLES {
        return Err(invalid(format!(
            "A layout has at most {MAX_VARIABLES} variables and types."
        )));
    }
    let mut out = Vec::with_capacity(l.storage.len());
    for v in &l.storage {
        let t = type_of(l, &v.type_id)?;
        let slot = v.slot.get("slot")?;
        let offset = v.offset.get("offset")?;
        if offset >= U256::from(32) {
            return Err(invalid(format!(
                "`{}` has an offset of 32 or more.",
                v.label
            )));
        }
        let offset = offset.to::<u64>();
        let start = slot
            .checked_mul(U256::from(32))
            .and_then(|s| s.checked_add(U256::from(offset)))
            .ok_or_else(|| {
                invalid(format!(
                    "`{}` has a slot that does not fit in 256 bits.",
                    v.label
                ))
            })?;
        let size = t.number_of_bytes.get("numberOfBytes")?;
        out.push(Slotted {
            var: v,
            slot,
            offset,
            start,
            end: start.saturating_add(size),
            canon: canon(l, &v.type_id, 0)?,
            readable: t.label.clone(),
        });
    }
    Ok(out)
}

fn place(s: &Slotted) -> Place {
    Place {
        label: s.var.label.clone(),
        slot: s.slot.to_string(),
        offset: s.offset,
        r#type: s.readable.clone(),
    }
}

fn overlaps(a: &Slotted, b: &Slotted) -> bool {
    a.start < b.end && b.start < a.end
}

/// True if `new` is `old` with members added at the end of a struct.
fn extends(old: &str, new: &str) -> bool {
    let strip = |s: &str| {
        s.strip_prefix("struct{")
            .and_then(|r| r.strip_suffix('}'))
            .map(str::to_owned)
    };
    match (strip(old), strip(new)) {
        (Some(o), Some(n)) => !o.is_empty() && n.len() > o.len() && n.starts_with(&format!("{o},")),
        _ => false,
    }
}

fn finding(
    severity: &str,
    kind: &str,
    message: String,
    old: Option<&Slotted>,
    new: Option<&Slotted>,
) -> Finding {
    Finding {
        severity: severity.into(),
        kind: kind.into(),
        message,
        old: old.map(place),
        new: new.map(place),
    }
}

pub fn diff(input: DiffInput) -> ApiResult<DiffOutput> {
    let old = resolve(&input.old)?;
    let new = resolve(&input.new)?;
    let mut findings = Vec::new();
    let mut matched = vec![false; new.len()];
    for o in &old {
        let same_label = new.iter().position(|n| n.var.label == o.var.label);
        // A variable that keeps its label elsewhere is matched by label, so it
        // cannot also stand in for a different old variable at its new position.
        let same_place = new
            .iter()
            .position(|n| n.start == o.start && !old.iter().any(|x| x.var.label == n.var.label));
        let name = &o.var.label;
        match (same_label, same_place) {
            (Some(i), _) if new[i].start != o.start => {
                matched[i] = true;
                findings.push(finding(
                    "error",
                    "moved",
                    format!(
                        "`{name}` moved from slot {} offset {} to slot {} offset {}. The proxy still holds its value at the old position, and the new code reads other data there.",
                        o.slot, o.offset, new[i].slot, new[i].offset
                    ),
                    Some(o),
                    Some(&new[i]),
                ));
                if new[i].canon != o.canon && !extends(&o.canon, &new[i].canon) {
                    findings.push(finding(
                        "error",
                        "type_changed",
                        format!("`{name}` changed from `{}` to `{}`. Stored values would be read with the wrong layout.", o.readable, new[i].readable),
                        Some(o),
                        Some(&new[i]),
                    ));
                }
            }
            (Some(i), _) | (None, Some(i)) => {
                let n = &new[i];
                matched[i] = true;
                let renamed = n.var.label != o.var.label;
                if n.canon == o.canon {
                    if renamed {
                        findings.push(finding(
                            "warning",
                            "renamed",
                            format!("`{name}` is now `{}` at the same position and type. The value is kept; check that the meaning is the same.", n.var.label),
                            Some(o),
                            Some(n),
                        ));
                    }
                } else if extends(&o.canon, &n.canon) {
                    findings.push(finding(
                        "warning",
                        "struct_extended",
                        format!("The struct `{name}` gained members at its end. This is safe only if the struct is not an array element or a mapping value, because the next item would overlap."),
                        Some(o),
                        Some(n),
                    ));
                } else {
                    findings.push(finding(
                        "error",
                        "type_changed",
                        format!("`{name}` changed from `{}` to `{}`. Stored values would be read with the wrong layout.", o.readable, n.readable),
                        Some(o),
                        Some(n),
                    ));
                }
            }
            (None, None) => {
                let taken = new.iter().any(|n| overlaps(o, n));
                let (sev, text) = if taken {
                    (
                        "error",
                        "was removed and its storage is used by another variable, so that variable reads the old value.",
                    )
                } else {
                    (
                        "warning",
                        "was removed. Its storage keeps the old value and must never be reused for another variable.",
                    )
                };
                findings.push(finding(
                    sev,
                    "deleted",
                    format!("`{name}` {text}"),
                    Some(o),
                    None,
                ));
            }
        }
    }
    let old_end = old.iter().map(|o| o.end).max().unwrap_or(U256::ZERO);
    for (i, n) in new.iter().enumerate() {
        if matched[i] {
            continue;
        }
        let name = &n.var.label;
        let hit = old.iter().find(|o| overlaps(o, n));
        let f = match hit {
            Some(o) => finding(
                "error",
                "collision",
                format!(
                    "`{name}` is placed over the storage of `{}`, which still holds data.",
                    o.var.label
                ),
                Some(o),
                Some(n),
            ),
            None if n.start >= old_end => finding(
                "info",
                "appended",
                format!("`{name}` is new and placed after all existing storage."),
                None,
                Some(n),
            ),
            None => finding(
                "warning",
                "gap_reuse",
                format!(
                    "`{name}` uses storage that no old variable occupies, for example the space of a removed variable. It may hold stale data."
                ),
                None,
                Some(n),
            ),
        };
        findings.push(f);
    }
    let errors = findings.iter().filter(|f| f.severity == "error").count();
    let warnings = findings.iter().filter(|f| f.severity == "warning").count();
    let summary = if errors == 0 {
        format!(
            "Compatible: {} old variable(s) keep their storage; {warnings} warning(s).",
            old.len()
        )
    } else {
        format!(
            "Not compatible: {errors} error(s) and {warnings} warning(s). Do not upgrade without fixing the errors."
        )
    };
    Ok(DiffOutput {
        compatible: errors == 0,
        findings,
        old_variables: old.len(),
        new_variables: new.len(),
        summary,
    })
}

/// `evm.storage.diff` 1.0.0.
pub fn diff_v1() -> Api {
    Api::builder::<DiffInput, DiffOutput>("evm.storage.diff", "1.0.0")
        .summary("Compare two storage layouts")
        .description("Compares the solc `storageLayout` of the live implementation with the one you want to upgrade to, by byte position, and reports variables that moved, changed type, were removed or collide with new ones, plus renames, struct growth and safely appended variables. `compatible` is false if any finding is an error. It reads layouts only: it does not compile, so it needs no container; get layouts from `evm.source.compile` or solc.")
        .errors(&[&errors::INVALID_STORAGE_LAYOUT])
        .vectors(include_str!("../../vectors/evm.storage.diff.v1.json"))
        .handler(diff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn layout(vars: &[(&str, u64, u64, &str)]) -> Layout {
        let types = json!({
            "t_address": { "encoding": "inplace", "label": "address", "numberOfBytes": "20" },
            "t_uint128": { "encoding": "inplace", "label": "uint128", "numberOfBytes": "16" },
            "t_uint256": { "encoding": "inplace", "label": "uint256", "numberOfBytes": "32" },
            "t_bool": { "encoding": "inplace", "label": "bool", "numberOfBytes": "1" },
            "t_contract(IToken)1": { "encoding": "inplace", "label": "contract IToken", "numberOfBytes": "20" },
        });
        let storage: Vec<_> = vars
            .iter()
            .map(
                |(l, s, o, t)| json!({ "label": l, "slot": s.to_string(), "offset": o, "type": t }),
            )
            .collect();
        serde_json::from_value(json!({ "storage": storage, "types": types })).unwrap()
    }

    fn run(old: Layout, new: Layout) -> DiffOutput {
        diff(DiffInput { old, new }).unwrap()
    }

    fn kinds(o: &DiffOutput) -> Vec<&str> {
        o.findings.iter().map(|f| f.kind.as_str()).collect()
    }

    #[test]
    fn append_only_is_compatible() {
        let old = layout(&[("a", 0, 0, "t_address"), ("b", 1, 0, "t_uint256")]);
        let new = layout(&[
            ("a", 0, 0, "t_address"),
            ("b", 1, 0, "t_uint256"),
            ("c", 2, 0, "t_bool"),
        ]);
        let o = run(old, new);
        assert!(o.compatible);
        assert_eq!(kinds(&o), vec!["appended"]);
    }

    #[test]
    fn inserting_in_the_middle_moves_the_rest() {
        let old = layout(&[("a", 0, 0, "t_address"), ("b", 1, 0, "t_uint256")]);
        let new = layout(&[
            ("a", 0, 0, "t_address"),
            ("x", 1, 0, "t_uint256"),
            ("b", 2, 0, "t_uint256"),
        ]);
        let o = run(old, new);
        assert!(!o.compatible);
        assert_eq!(kinds(&o), vec!["moved", "collision"]);
    }

    #[test]
    fn same_size_retype_is_still_an_error() {
        let old = layout(&[("a", 0, 0, "t_address")]);
        let new = layout(&[("a", 0, 0, "t_uint256")]);
        assert_eq!(kinds(&run(old, new)), vec!["type_changed"]);
    }

    #[test]
    fn contract_to_address_and_rename_are_not_errors() {
        let old = layout(&[("token", 0, 0, "t_contract(IToken)1")]);
        let new = layout(&[("asset", 0, 0, "t_address")]);
        let o = run(old, new);
        assert!(o.compatible);
        assert_eq!(kinds(&o), vec!["renamed"]);
    }

    #[test]
    fn packing_offsets_count() {
        let old = layout(&[("a", 0, 0, "t_uint128"), ("b", 0, 16, "t_uint128")]);
        let new = layout(&[("b", 0, 0, "t_uint128"), ("a", 0, 16, "t_uint128")]);
        let o = run(old, new);
        assert!(!o.compatible);
        assert_eq!(kinds(&o), vec!["moved", "moved"]);
    }

    #[test]
    fn removing_the_last_variable_warns_and_a_gap_is_flagged() {
        let old = layout(&[("a", 0, 0, "t_address"), ("b", 1, 0, "t_uint256")]);
        let o = run(old.clone(), layout(&[("a", 0, 0, "t_address")]));
        assert!(o.compatible);
        assert_eq!(kinds(&o), vec!["deleted"]);
        // b removed, c placed in b's old slot: collision-free only because c has b's exact slot
        let o = run(
            old,
            layout(&[("a", 0, 0, "t_address"), ("c", 1, 0, "t_bool")]),
        );
        assert!(!o.compatible, "{:?}", o.findings);
    }

    #[test]
    fn bad_layouts_are_rejected() {
        let mut l = layout(&[("a", 0, 0, "t_address")]);
        l.storage[0].type_id = "t_missing".into();
        let e = diff(DiffInput {
            old: l.clone(),
            new: l,
        })
        .unwrap_err();
        assert_eq!(e.code(), "evm.invalid_storage_layout");
        let mut l = layout(&[("a", 0, 0, "t_address")]);
        l.storage[0].offset = Num::Int(40);
        assert!(
            diff(DiffInput {
                old: l.clone(),
                new: l
            })
            .is_err()
        );
        let mut l = layout(&[("a", 0, 0, "t_address")]);
        l.storage[0].slot = Num::Text("-1".into());
        assert!(
            diff(DiffInput {
                old: l.clone(),
                new: l
            })
            .is_err()
        );
    }

    #[test]
    fn struct_growth_at_the_end_is_a_warning() {
        let mk = |members: serde_json::Value, size: &str| -> Layout {
            serde_json::from_value(json!({
                "storage": [{ "label": "p", "slot": "0", "offset": 0, "type": "t_struct(P)1_storage" }],
                "types": {
                    "t_uint256": { "encoding": "inplace", "label": "uint256", "numberOfBytes": "32" },
                    "t_struct(P)1_storage": { "encoding": "inplace", "label": "struct C.P", "numberOfBytes": size, "members": members },
                }
            })).unwrap()
        };
        let one = json!([{ "label": "x", "slot": "0", "offset": 0, "type": "t_uint256" }]);
        let two = json!([
            { "label": "x", "slot": "0", "offset": 0, "type": "t_uint256" },
            { "label": "y", "slot": "1", "offset": 0, "type": "t_uint256" }]);
        let o = run(mk(one, "32"), mk(two, "64"));
        assert_eq!(kinds(&o), vec!["struct_extended"]);
        assert!(o.compatible);
    }
}
