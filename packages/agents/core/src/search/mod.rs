//! Full-text search over every live API and local tool (ADR-012 §4, ADR-022):
//! one implementation for MCP `list_resources`, `GET /v1/search` and the CLI.
//!
//! - Documents: `packages/docs/generated/search.json`, written by `fnchain-docs`
//!   from the engines and the catalog (id, name, summary, description, tags,
//!   chain aliases, schema fields, examples, error codes, versions).
//! - Matching: case, accent and punctuation folded; light stemming; prefixes;
//!   one typo on words of five letters or more. A query word matches a document
//!   when any field holds it, so multi-word queries match across fields.
//! - Ranking: BM25F with field boosts (id and name, then summary and tags,
//!   then description, then schema fields), times the share of query words
//!   found. Ties break on the id, so results are deterministic.
//! - Nothing is dropped: every document that matches a word is counted in
//!   `total` and reachable with `offset`; an empty or `*` query lists all; no
//!   match gives suggestions and a hint.

pub mod build;
pub mod text;
pub mod vocab;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Compiled in: `fnchain-docs` writes it, `docs:check` keeps it equal to the code.
const SEARCH_JSON: &str = include_str!("../../../../docs/generated/search.json");

pub const DEFAULT_LIMIT: usize = 20;
pub const MAX_LIMIT: usize = 100;

/// The searchable text of a document, by field.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Fields {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: String,
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub examples: String,
    #[serde(default)]
    pub errors: String,
    #[serde(default)]
    pub versions: String,
}

/// Field boosts, in the order of [`Fields::all`].
const BOOSTS: [f64; 9] = [5.0, 4.0, 3.0, 1.5, 2.0, 0.6, 0.4, 0.4, 0.3];

impl Fields {
    fn all(&self) -> [&str; 9] {
        [
            &self.id,
            &self.name,
            &self.summary,
            &self.description,
            &self.tags,
            &self.schema,
            &self.examples,
            &self.errors,
            &self.versions,
        ]
    }
}

/// One searchable thing: a live API (`kind: "api"`) or a local CLI tool (`"local"`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Doc {
    pub id: String,
    pub kind: String,
    pub chain: String,
    /// `stable`, `beta`, … for an API (its default version); `local` for a tool.
    pub status: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Credits per call of the default version; `None` when quoted or free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credits: Option<String>,
    pub docs: String,
    pub fields: Fields,
}

impl Doc {
    /// `evm.tx` for `evm.tx.decode`.
    pub fn resource(&self) -> &str {
        self.id
            .rsplit_once('.')
            .map_or(self.id.as_str(), |(r, _)| r)
    }
}

#[derive(Debug, Deserialize)]
struct File {
    #[serde(default)]
    docs: Vec<Doc>,
}

/// Per-document statistics of one field.
struct FieldStats {
    /// stem → count, per document.
    tf: Vec<HashMap<String, u32>>,
    len: Vec<f64>,
    avg: f64,
}

pub struct Index {
    pub docs: Vec<Doc>,
    fields: Vec<FieldStats>,
    /// stem → number of documents holding it in any field.
    df: BTreeMap<String, usize>,
    /// stem → the first word seen for it, to show as a suggestion.
    surface: BTreeMap<String, String>,
}

/// What to look for.
#[derive(Debug, Clone, Default)]
pub struct Query<'a> {
    pub text: &'a str,
    /// A chain id or alias (`evm`, `ethereum`); `None` for all.
    pub chain: Option<&'a str>,
    /// `api` or `local`; `None` for both.
    pub kind: Option<&'a str>,
    pub offset: usize,
    pub limit: usize,
}

pub struct Hit<'a> {
    pub doc: &'a Doc,
    pub score: f64,
    /// The query words this document matched.
    pub matched: Vec<String>,
}

pub struct Found<'a> {
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    /// The page asked for.
    pub hits: Vec<Hit<'a>>,
    /// Every match, best first (the page is a slice of it).
    pub all: Vec<Hit<'a>>,
    /// With no match: close words from the index.
    pub suggestions: Vec<String>,
    pub hint: Option<String>,
}

const K1: f64 = 1.2;
const B: f64 = 0.75;

/// How a query word reached an index word.
const EXACT: f64 = 1.0;
const PREFIX: f64 = 0.75;
const FUZZY: f64 = 0.6;

fn query_words(text: &str) -> Vec<(String, String)> {
    let all = text::terms(text);
    let kept: Vec<(String, String)> = all
        .iter()
        .filter(|(w, _)| !text::is_stop(w))
        .cloned()
        .collect();
    let mut out = if kept.is_empty() { all } else { kept };
    let mut seen = BTreeSet::new();
    out.retain(|(_, s)| seen.insert(s.clone()));
    out
}

impl Index {
    pub fn new(docs: Vec<Doc>) -> Self {
        let mut fields: Vec<FieldStats> = (0..BOOSTS.len())
            .map(|_| FieldStats {
                tf: Vec::new(),
                len: Vec::new(),
                avg: 0.0,
            })
            .collect();
        let mut df: BTreeMap<String, usize> = BTreeMap::new();
        let mut surface: BTreeMap<String, String> = BTreeMap::new();
        for d in &docs {
            let mut in_doc = BTreeSet::new();
            for (f, txt) in d.fields.all().iter().enumerate() {
                let mut tf: HashMap<String, u32> = HashMap::new();
                let terms = text::terms(txt);
                for (w, s) in &terms {
                    *tf.entry(s.clone()).or_default() += 1;
                    surface.entry(s.clone()).or_insert_with(|| w.clone());
                    in_doc.insert(s.clone());
                }
                fields[f].len.push(terms.len() as f64);
                fields[f].tf.push(tf);
            }
            for s in in_doc {
                *df.entry(s).or_default() += 1;
            }
        }
        for f in &mut fields {
            let n = f.len.len().max(1) as f64;
            f.avg = (f.len.iter().sum::<f64>() / n).max(1.0);
        }
        Index {
            docs,
            fields,
            df,
            surface,
        }
    }

    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        let f: File = serde_json::from_str(json)?;
        Ok(Self::new(f.docs))
    }

    /// The index compiled into the Worker.
    pub fn get() -> &'static Index {
        static I: std::sync::OnceLock<Index> = std::sync::OnceLock::new();
        I.get_or_init(|| Index::parse(SEARCH_JSON).unwrap_or_else(|_| Index::new(Vec::new())))
    }

    /// Index words a query word reaches, with how well.
    fn expand(&self, word: &str, stem: &str) -> Vec<(&str, f64)> {
        let mut out: Vec<(&str, f64)> = Vec::new();
        for t in self.df.keys() {
            let w = if t == stem || t == word {
                EXACT
            } else if word.len() >= 3 && (t.starts_with(word) || t.starts_with(stem)) {
                PREFIX
            } else if word.chars().count() >= 5
                && (text::distance(t, stem, 1) <= 1 || text::distance(t, word, 1) <= 1)
            {
                FUZZY
            } else {
                continue;
            };
            out.push((t.as_str(), w));
        }
        out
    }

    fn idf(&self, term: &str) -> f64 {
        let n = self.docs.len() as f64;
        let df = self.df.get(term).copied().unwrap_or(0) as f64;
        (1.0 + (n - df + 0.5) / (df + 0.5)).ln()
    }

    /// BM25F score of one index word in one document.
    fn score(&self, doc: usize, term: &str) -> f64 {
        let mut tf = 0.0;
        for (f, stats) in self.fields.iter().enumerate() {
            let c = stats.tf[doc].get(term).copied().unwrap_or(0) as f64;
            if c > 0.0 {
                tf += BOOSTS[f] * c / (1.0 - B + B * stats.len[doc] / stats.avg);
            }
        }
        if tf == 0.0 {
            return 0.0;
        }
        self.idf(term) * tf * (K1 + 1.0) / (tf + K1)
    }

    fn keep(&self, d: &Doc, q: &Query) -> bool {
        let chain = q.chain.map(|c| vocab::chain_id(c).unwrap_or("-"));
        chain.is_none_or(|c| d.chain == c) && q.kind.is_none_or(|k| d.kind == k)
    }

    /// Close index words for a query with no match.
    fn suggest(&self, words: &[(String, String)]) -> Vec<String> {
        let mut near: Vec<(usize, &str)> = Vec::new();
        for (w, s) in words {
            let max = if w.len() >= 7 { 3 } else { 2 };
            for t in self.df.keys() {
                let d = text::distance(t, s, max).min(text::distance(t, w, max));
                if d <= max {
                    near.push((d, t.as_str()));
                }
            }
        }
        near.sort();
        let mut out: Vec<String> = Vec::new();
        for (_, t) in near {
            let s = self
                .surface
                .get(t)
                .cloned()
                .unwrap_or_else(|| t.to_string());
            if !out.contains(&s) {
                out.push(s);
            }
            if out.len() == 5 {
                break;
            }
        }
        out
    }

    pub fn search<'a>(&'a self, q: &Query) -> Found<'a> {
        let limit = if q.limit == 0 {
            DEFAULT_LIMIT
        } else {
            q.limit.min(MAX_LIMIT)
        };
        let trimmed = q.text.trim();
        let words = query_words(trimmed);
        let list_all = trimmed.is_empty() || trimmed == "*" || words.is_empty();
        let mut all: Vec<Hit<'a>> = Vec::new();
        if list_all {
            all = self
                .docs
                .iter()
                .filter(|d| self.keep(d, q))
                .map(|doc| Hit {
                    doc,
                    score: 0.0,
                    matched: Vec::new(),
                })
                .collect();
        } else {
            let expanded: Vec<Vec<(&str, f64)>> =
                words.iter().map(|(w, s)| self.expand(w, s)).collect();
            for (i, doc) in self.docs.iter().enumerate() {
                if !self.keep(doc, q) {
                    continue;
                }
                let mut score = 0.0;
                let mut matched = Vec::new();
                for (k, cands) in expanded.iter().enumerate() {
                    let best = cands
                        .iter()
                        .map(|(t, w)| w * self.score(i, t))
                        .fold(0.0, f64::max);
                    if best > 0.0 {
                        score += best;
                        matched.push(words[k].0.clone());
                    }
                }
                if !matched.is_empty() {
                    let coverage = matched.len() as f64 / words.len() as f64;
                    all.push(Hit {
                        doc,
                        score: score * coverage,
                        matched,
                    });
                }
            }
            all.sort_by(|a, b| {
                b.score
                    .total_cmp(&a.score)
                    .then_with(|| a.doc.id.cmp(&b.doc.id))
            });
        }
        let total = all.len();
        let (suggestions, hint) = if total == 0 && !list_all {
            let s = self.suggest(&words);
            let hint = if s.is_empty() {
                format!(
                    "Nothing matches \"{trimmed}\". Use other words, or send an empty query to list everything."
                )
            } else {
                format!(
                    "Nothing matches \"{trimmed}\". Try: {}. An empty query lists everything.",
                    s.join(", ")
                )
            };
            (s, Some(hint))
        } else if total == 0 {
            (
                Vec::new(),
                Some(
                    "Nothing is live for this filter. Remove `chain` to see every API.".to_string(),
                ),
            )
        } else {
            (Vec::new(), None)
        };
        let offset = q.offset.min(total);
        let hits = all
            .iter()
            .skip(offset)
            .take(limit)
            .map(|h| Hit {
                doc: h.doc,
                score: h.score,
                matched: h.matched.clone(),
            })
            .collect();
        Found {
            total,
            offset,
            limit,
            hits,
            all,
            suggestions,
            hint,
        }
    }
}

fn round(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

impl Hit<'_> {
    pub fn to_json(&self) -> Value {
        let d = self.doc;
        let mut v = json!({ "id": d.id, "kind": d.kind, "chain": d.chain, "status": d.status,
            "summary": d.summary, "docs": d.docs, "score": round(self.score), "matched": self.matched });
        for (k, x) in [
            ("endpoint", &d.endpoint),
            ("command", &d.command),
            ("credits", &d.credits),
        ] {
            if let Some(x) = x {
                v[k] = json!(x);
            }
        }
        v
    }
}

impl Found<'_> {
    pub fn next_offset(&self) -> Option<usize> {
        let end = self.offset + self.hits.len();
        (end < self.total).then_some(end)
    }

    /// The paging fields every search answer carries, with a note when paged.
    pub fn paging(&self) -> Value {
        let mut v = json!({ "total": self.total, "offset": self.offset, "limit": self.limit,
            "next_offset": self.next_offset() });
        if let Some(n) = self.next_offset() {
            v["note"] = json!(format!(
                "Showing {} to {} of {}. Send offset {n} for more.",
                self.offset + 1,
                n,
                self.total
            ));
        }
        if !self.suggestions.is_empty() {
            v["suggestions"] = json!(self.suggestions);
        }
        if let Some(h) = &self.hint {
            v["hint"] = json!(h);
        }
        v
    }

    /// The body of `GET /v1/search`.
    pub fn to_json(&self, query: &str, chain: Option<&str>) -> Value {
        let mut v = self.paging();
        v["query"] = json!(query);
        v["chain"] = json!(chain);
        v["results"] = json!(self.hits.iter().map(Hit::to_json).collect::<Vec<_>>());
        v
    }
}
