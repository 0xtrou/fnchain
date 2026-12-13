//! The transfer graph: nodes from addresses, merged edges, hop layers and the
//! order of nodes inside each layer. Amounts are summed exactly as scaled integers.

use crate::errors::INVALID_TRANSFERS;
use fnchain_shared_core::ApiError;
use std::collections::BTreeMap;

pub const MAX_TRANSFERS: usize = 200;
pub const MAX_NODES: usize = 60;
pub const MAX_LAYERS: usize = 8;

pub struct Node {
    pub address: String,
    pub name: Option<String>,
    pub chain: Option<String>,
    pub bridge: bool,
    /// Per asset: (received, sent), scaled by 10^18.
    pub assets: BTreeMap<String, (i128, i128)>,
    pub usd_in: f64,
    pub usd_out: f64,
    pub layer: usize,
}

pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub asset: String,
    pub amount: i128,
    pub usd: Option<f64>,
    pub value: f64,
    pub bridge: bool,
}

pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Node indexes per layer, in drawing order.
    pub columns: Vec<Vec<usize>>,
    pub usd_mode: bool,
    /// Transfers left out because they close a cycle.
    pub skipped: usize,
}

pub fn invalid(msg: impl Into<String>) -> ApiError {
    ApiError::new(&INVALID_TRANSFERS, msg).with_field("transfers")
}

/// Layer of every node (longest path from a source) and which edges are kept.
/// An edge that closes a cycle is dropped.
fn layer_nodes(n: usize, edges: &[(usize, usize)]) -> (Vec<usize>, Vec<bool>) {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, (a, _)) in edges.iter().enumerate() {
        out[*a].push(i);
    }
    // 0 = new, 1 = on the stack, 2 = done. An edge into a node on the stack is a back edge.
    let mut state = vec![0u8; n];
    let mut keep = vec![true; edges.len()];
    for root in 0..n {
        if state[root] != 0 {
            continue;
        }
        let mut stack = vec![(root, 0usize)];
        state[root] = 1;
        while let Some(&mut (v, ref mut k)) = stack.last_mut() {
            if *k < out[v].len() {
                let e = out[v][*k];
                *k += 1;
                let w = edges[e].1;
                match state[w] {
                    0 => {
                        state[w] = 1;
                        stack.push((w, 0));
                    }
                    1 => keep[e] = false,
                    _ => {}
                }
            } else {
                state[v] = 2;
                stack.pop();
            }
        }
    }
    let mut indeg = vec![0usize; n];
    for (i, (_, b)) in edges.iter().enumerate() {
        if keep[i] {
            indeg[*b] += 1;
        }
    }
    let mut layer = vec![0usize; n];
    let mut ready: Vec<usize> = (0..n).filter(|v| indeg[*v] == 0).collect();
    while let Some(v) = ready.pop() {
        for &e in &out[v] {
            if !keep[e] {
                continue;
            }
            let w = edges[e].1;
            layer[w] = layer[w].max(layer[v] + 1);
            indeg[w] -= 1;
            if indeg[w] == 0 {
                ready.push(w);
            }
        }
    }
    (layer, keep)
}

impl Graph {
    pub fn build(
        mut nodes: Vec<Node>,
        mut edges: Vec<Edge>,
        usd_mode: bool,
    ) -> Result<Graph, ApiError> {
        let pairs: Vec<(usize, usize)> = edges.iter().map(|e| (e.from, e.to)).collect();
        let (layer, keep) = layer_nodes(nodes.len(), &pairs);
        let skipped = keep.iter().filter(|k| !**k).count();
        let mut it = keep.iter();
        edges.retain(|_| *it.next().unwrap_or(&true));
        for (n, l) in nodes.iter_mut().zip(&layer) {
            n.layer = *l;
        }
        let depth = nodes.iter().map(|n| n.layer).max().unwrap_or(0) + 1;
        if depth > MAX_LAYERS {
            return Err(invalid(format!(
                "The transfers make a path of {depth} hops; at most {MAX_LAYERS} layers can be drawn."
            )));
        }
        let mut columns: Vec<Vec<usize>> = vec![Vec::new(); depth];
        for (i, n) in nodes.iter().enumerate() {
            columns[n.layer].push(i);
        }
        // Order each column by the average position of its neighbours, a few sweeps each way.
        let mut pos = vec![0.0f64; nodes.len()];
        let place = |columns: &Vec<Vec<usize>>, pos: &mut Vec<f64>| {
            for col in columns {
                for (i, v) in col.iter().enumerate() {
                    pos[*v] = (i as f64 + 0.5) / col.len() as f64;
                }
            }
        };
        place(&columns, &mut pos);
        for sweep in 0..4 {
            let forward = sweep % 2 == 0;
            let order: Vec<usize> = if forward {
                (1..depth).collect()
            } else {
                (0..depth.saturating_sub(1)).rev().collect()
            };
            for c in order {
                let mut keyed: Vec<(i64, usize)> = columns[c]
                    .iter()
                    .map(|&v| {
                        let ns: Vec<f64> = edges
                            .iter()
                            .filter_map(|e| match (forward, e.to == v, e.from == v) {
                                (true, true, _) => Some(pos[e.from]),
                                (false, _, true) => Some(pos[e.to]),
                                _ => None,
                            })
                            .collect();
                        let b = if ns.is_empty() {
                            pos[v]
                        } else {
                            ns.iter().sum::<f64>() / ns.len() as f64
                        };
                        ((b * 1_000_000.0) as i64, v)
                    })
                    .collect();
                keyed.sort();
                columns[c] = keyed.into_iter().map(|(_, v)| v).collect();
                place(&columns, &mut pos);
            }
        }
        Ok(Graph {
            nodes,
            edges,
            columns,
            usd_mode,
            skipped,
        })
    }

    /// Sum of `value` leaving the sources (nodes nothing flows into).
    pub fn total(&self) -> f64 {
        self.edges
            .iter()
            .filter(|e| !self.edges.iter().any(|x| x.to == e.from))
            .map(|e| e.value)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_follow_the_longest_path_and_cycles_are_cut() {
        // 0 -> 1 -> 2, 0 -> 2, 2 -> 0 (cycle)
        let (layer, keep) = layer_nodes(3, &[(0, 1), (1, 2), (0, 2), (2, 0)]);
        assert_eq!(layer, vec![0, 1, 2]);
        assert_eq!(keep, vec![true, true, true, false]);
    }
}
