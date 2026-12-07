//! Renders every generated file into memory: path → content.

use crate::live::Live;
use crate::{apis, live, registry, versions};
use serde_json::{Value, json};
use snapfzz_shared_core::credits::{Credits, MC_PER_CREDIT};
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::{ApiError, ErrorDef, ErrorType, VERSION, error::check_registry};
use std::collections::BTreeMap;

pub type Files = BTreeMap<String, String>;

pub fn banner_md() -> String {
    format!(
        "<!-- Generated from code by snapfzz-docs {VERSION} (packages/docs). Do not edit: run `bun run docs:build`. -->\n"
    )
}

pub fn pretty(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).unwrap_or_default();
    s.push('\n');
    s
}

/// Every generated file, plus the new version lock (written beside
/// `generated/`, ADR-025), checked against the lock on disk.
pub fn all(old_lock: &Value) -> Result<(Files, Value), String> {
    let mut files = Files::new();
    let regs = registry::error_registries();
    let all_errors: Vec<&'static ErrorDef> =
        regs.iter().flat_map(|(_, r)| r.iter().copied()).collect();
    check_registry(&all_errors)?;
    let live = live::collect()?;
    let lock = versions::lock(&live, old_lock)?;

    errors(&mut files, &regs);
    apis::pages(&mut files, &live);
    crate::local::pages(&mut files);
    files.insert("openapi.json".into(), pretty(&apis::openapi(&live)));
    let local = crate::local::tools();
    let pricing_md = pricing();
    files.insert(
        "llms.txt".into(),
        crate::llms::index(&live, &local, &all_errors),
    );
    files.insert(
        "llms-full.txt".into(),
        crate::llms::full(&live, &local, &all_errors, &pricing_md),
    );
    files.insert("mcp.json".into(), pretty(&apis::mcp(&live)));
    files.insert("search.json".into(), pretty(&crate::search::json(&live)));
    files.insert("pricing.md".into(), pricing_md);
    files.insert("README.md".into(), index(&live, all_errors.len()));
    Ok((files, lock))
}

// ---------- error knowledge base ----------

fn error_json(owner: &str, d: &'static ErrorDef) -> Value {
    json!({
        "code": d.code, "type": d.kind.as_str(), "status": d.status(), "title": d.title,
        "description": d.description, "fix": d.fix, "retryable": d.retryable, "since": d.since,
        "owner": owner, "docs": d.docs_url(),
    })
}

fn errors(files: &mut Files, regs: &[(&'static str, &'static [&'static ErrorDef])]) {
    let types: Vec<Value> = ErrorType::ALL
        .iter()
        .map(|t| json!({ "type": t.as_str(), "status": t.status() }))
        .collect();
    let codes: Vec<Value> = regs
        .iter()
        .flat_map(|(o, r)| r.iter().map(move |d| error_json(o, d)))
        .collect();
    files.insert(
        "errors.json".into(),
        pretty(&json!({ "version": VERSION, "shape": "FR-GW-5", "types": types, "codes": codes })),
    );

    let mut idx = format!(
        "# Error codes\n\n{}\nEvery error has a broad `type`, which sets the HTTP status, and an exact `code`. Branch on `code`. Failed calls use no credits (FR-CR-2).\n\n",
        banner_md()
    );
    idx.push_str("```json\n");
    idx.push_str(&pretty(
        &ApiError::invalid("tx", "Field tx must be 0x-prefixed hex.").to_json(Some("req_0190…")),
    ));
    idx.push_str("```\n\n| Code | Type | Status | Retry | Title |\n|---|---|---|---|---|\n");
    for (owner, reg) in regs {
        for d in reg.iter() {
            idx.push_str(&format!(
                "| [`{c}`]({c}.md) | `{t}` | {s} | {r} | {ti} |\n",
                c = d.code,
                t = d.kind.as_str(),
                s = d.status(),
                r = if d.retryable { "yes" } else { "no" },
                ti = d.title
            ));
            files.insert(format!("errors/{}.md", d.code), error_page(owner, d));
        }
    }
    files.insert("errors/README.md".into(), idx);
}

fn error_page(owner: &str, d: &'static ErrorDef) -> String {
    let example = ApiError::of(d).to_json(Some("req_0190…"));
    format!(
        "# `{code}`\n\n{banner}\n**{title}.**\n\n{desc}\n\n## What to do\n\n{fix}\n\n## Details\n\n| | |\n|---|---|\n| Type | `{ty}` |\n| HTTP status | {status} |\n| Retry unchanged | {retry} |\n| Credits used | none |\n| Raised by | {owner} |\n| Since | {since} |\n\n## Example\n\n```json\n{ex}```\n",
        code = d.code,
        banner = banner_md(),
        title = d.title,
        desc = d.description,
        fix = d.fix,
        ty = d.kind.as_str(),
        status = d.status(),
        retry = if d.retryable {
            "yes, with backoff"
        } else {
            "no"
        },
        owner = owner,
        since = d.since,
        ex = pretty(&example),
    )
}

// ---------- API reference ----------

// ---------- pricing ----------

fn pricing() -> String {
    let p = Pricing::get();
    let mut s = format!(
        "# Pricing reference\n\n{}\nFrom `packages/pricing/*.json` (version `{}`). One credit is USD 0.01 at list price; amounts show up to three decimals (`0.001` credit).\n\n## Plans\n\n| | ",
        banner_md(),
        p.version
    );
    s.push_str(
        &p.plans
            .iter()
            .map(|x| x.name.clone())
            .collect::<Vec<_>>()
            .join(" | "),
    );
    s.push_str(" |\n|---|");
    s.push_str(&"---|".repeat(p.plans.len()));
    s.push('\n');
    let row = |label: &str, f: &dyn Fn(&snapfzz_shared_core::pricing::Plan) -> String| {
        format!(
            "| {label} | {} |\n",
            p.plans.iter().map(f).collect::<Vec<_>>().join(" | ")
        )
    };
    s.push_str(&row("Price / month", &|x| {
        format!("${}", x.price_usd_month)
    }));
    s.push_str(&row("Credits / month", &|x| group_credits(x.credits_month)));
    s.push_str(&row("Benefit slots", &|x| x.benefit_slots.to_string()));
    s.push_str(&row("Draws / month", &|x| x.gacha_pulls_month.to_string()));
    s.push_str(&row("Monthly guarantee", &|x| {
        x.gacha_monthly_guarantee
            .clone()
            .unwrap_or_else(|| "none".into())
    }));
    s.push_str(&row("Rate limit", &|x| format!("{} rps", x.rate_limit_rps)));
    s.push_str(&row("Tiers", &|x| x.tiers_allowed.join(", ")));
    s.push_str(&format!(
        "\nYearly: {}% off, +{} benefit slot, ×{} draws. Test keys: {} credits a month, {} rps, tiers {}.\n\n## Credits per call\n\n| Tier | Credits |\n|---|---|\n",
        p.annual.discount_pct(),
        p.annual.extra_benefit_slots,
        p.annual.gacha_pulls_multiplier,
        group_credits(p.test_mode.credits_month),
        p.test_mode.rate_limit_rps,
        p.test_mode.tiers_allowed.join(", ")
    ));
    for t in &p.tiers {
        s.push_str(&format!(
            "| {} | {} |\n",
            t.label,
            t.credits.map_or(
                if t.free { "free (CLI)" } else { "quoted" }.into(),
                group_credits
            )
        ));
    }
    s.push_str("\n## Benefits\n\n| Benefit | Min plan | Available |\n|---|---|---|\n");
    for b in &p.benefits {
        s.push_str(&format!(
            "| {} | {} | {} |\n",
            b.name,
            b.min_plan,
            if b.effect.implemented() {
                "yes"
            } else {
                "not yet"
            }
        ));
    }
    s.push_str("\n## Draw odds\n\n| Rarity | Weight |\n|---|---|\n");
    for r in &p.gacha.rarities {
        s.push_str(&format!("| {} | {}% |\n", r.name, r.weight));
    }
    s.push_str(&format!(
        "\nA legendary is guaranteed after {} draws without one.\n",
        p.gacha.pity.legendary_hard_pity
    ));
    s
}

/// Whole credits with thousands separators; fractions as they are (`0.005`).
pub fn group_credits(c: Credits) -> String {
    if c.is_whole() {
        group(c.mc() / MC_PER_CREDIT)
    } else {
        c.to_string()
    }
}

fn group(n: i64) -> String {
    let d = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn index(live: &[Live], errors: usize) -> String {
    format!(
        "# Generated reference (version {VERSION})\n\n{}\nEverything in this folder is generated from code. The release gate runs `bun run docs:check` and blocks a merge into main when a file here differs from what the code produces.\n\n| File | Source |\n|---|---|\n| [`errors/`](errors/README.md), `errors.json` | `errors!` registries ({errors} codes) |\n| [`apis/`](apis/README.md), `openapi.json`, `mcp.json` | each domain's API engine ({} live APIs, {} live versions) + catalog |\n| `llms.txt`, `llms-full.txt` | engines, catalog, pricing config and error registries ([llmstxt.org](https://llmstxt.org)); the web app serves them with the pages under `apis/`, `local/` and `errors/` as `.md` |\n| `search.json` | the documents of the full-text search for MCP, `GET /v1/search` and the CLI (`snapfzz_agents_core::search`) |\n| [`local/`](local/README.md) | catalog entries that run in the CLI ({} free local tools) |
| [`pricing.md`](pricing.md) | `packages/pricing/*.json` |\n| `../versions.lock.json` | released schemas per major; minor and patch must stay backward compatible |\n",
        banner_md(),
        live.len(),
        live.iter().map(|a| a.versions.len()).sum::<usize>(),
        crate::local::tools().len()
    )
}
