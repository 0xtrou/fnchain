//! Renders every generated file into memory: path → content.

use crate::registry;
use gbx_shared_core::catalog::Catalog;
use gbx_shared_core::pricing::Pricing;
use gbx_shared_core::spec::ApiSpec;
use gbx_shared_core::{ApiError, ErrorDef, ErrorType, VERSION, error::check_registry};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub type Files = BTreeMap<String, String>;

fn banner_md() -> String {
    format!(
        "<!-- Generated from code by gbx-docs {VERSION} (packages/docs). Do not edit: run `bun run docs:build`. -->\n"
    )
}

fn pretty(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).unwrap_or_default();
    s.push('\n');
    s
}

pub fn all() -> Result<Files, String> {
    let mut files = Files::new();
    let regs = registry::error_registries();
    let all_errors: Vec<&'static ErrorDef> =
        regs.iter().flat_map(|(_, r)| r.iter().copied()).collect();
    check_registry(&all_errors)?;
    let specs = registry::api_specs();
    check_specs(&specs)?;

    errors(&mut files, &regs);
    apis(&mut files, &specs);
    files.insert("openapi.json".into(), pretty(&openapi(&specs)));
    files.insert("llms.txt".into(), llms(&specs));
    files.insert("mcp.json".into(), pretty(&mcp(&specs)));
    files.insert("pricing.md".into(), pricing());
    files.insert("README.md".into(), index(&specs, all_errors.len()));
    Ok(files)
}

fn check_specs(specs: &[ApiSpec]) -> Result<(), String> {
    let cat = Catalog::get();
    let mut seen = std::collections::BTreeSet::new();
    for s in specs {
        if cat.api(s.id).is_none() {
            return Err(format!(
                "spec {} is not in packages/catalog/apis.json (catalog first, ADR-010)",
                s.id
            ));
        }
        if !seen.insert(s.id) {
            return Err(format!("spec {} is declared twice", s.id));
        }
        if s.examples.is_empty() {
            return Err(format!("spec {} has no golden vectors (FR-API-4)", s.id));
        }
    }
    Ok(())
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
        "# Error codes\n\n{}\nEvery error has a broad `type`, which sets the HTTP status, and an exact `code`. Branch on `code`. Failed calls never cost credits (FR-CR-2).\n\n",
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
        "# `{code}`\n\n{banner}\n**{title}.**\n\n{desc}\n\n## What to do\n\n{fix}\n\n## Details\n\n| | |\n|---|---|\n| Type | `{ty}` |\n| HTTP status | {status} |\n| Retry unchanged | {retry} |\n| Credits charged | none |\n| Raised by | {owner} |\n| Since | {since} |\n\n## Example\n\n```json\n{ex}```\n",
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

fn apis(files: &mut Files, specs: &[ApiSpec]) {
    let cat = Catalog::get();
    let pricing = Pricing::get();
    let mut idx = format!("# Live APIs\n\n{}\n", banner_md());
    if specs.is_empty() {
        idx.push_str("No API is live yet.\n");
    } else {
        idx.push_str("| API | Endpoint | Tier | Credits |\n|---|---|---|---|\n");
    }
    for s in specs {
        let Some(api) = cat.api(s.id) else { continue };
        let credits = pricing
            .tier_credits(&api.credit_tier)
            .map_or("quoted".to_string(), |c| c.to_string());
        let path = api.paths().join(", ");
        idx.push_str(&format!(
            "| [`{id}`]({id}.md) | `{m} {path}` | {tier} | {credits} |\n",
            id = s.id,
            m = api.method(),
            tier = api.credit_tier
        ));
        let mut page = format!(
            "# `{id}`\n\n{banner}\n{summary}.\n\n{desc}\n\n| | |\n|---|---|\n| Endpoint | `{m} {path}` |\n| Tier | `{tier}` ({credits} credits per successful call) |\n| Chain | {chain} |\n\n",
            id = s.id,
            banner = banner_md(),
            summary = s.summary,
            desc = s.description,
            m = api.method(),
            tier = api.credit_tier,
            chain = api.chain,
        );
        page.push_str(&format!(
            "## Input\n\n```json\n{}```\n\n",
            pretty(&s.input_schema)
        ));
        page.push_str(&format!(
            "## Output\n\n```json\n{}```\n\n",
            pretty(&s.output_schema)
        ));
        page.push_str("## Examples\n\nEach example is a golden vector: CI and the release gate run it against the code.\n\n");
        for ex in &s.examples {
            page.push_str(&format!(
                "### {}\n\nInput:\n\n```json\n{}```\n\nOutput:\n\n```json\n{}```\n\n",
                ex.name,
                pretty(&ex.input),
                pretty(&ex.output)
            ));
        }
        if !s.errors.is_empty() {
            page.push_str("## Errors\n\nBesides the [platform errors](../errors/README.md):\n\n");
            for e in &s.errors {
                page.push_str(&format!(
                    "- [`{c}`](../errors/{c}.md): {t}\n",
                    c = e.code,
                    t = e.title
                ));
            }
        }
        files.insert(format!("apis/{}.md", s.id), page);
    }
    files.insert("apis/README.md".into(), idx);
}

fn openapi(specs: &[ApiSpec]) -> Value {
    let cat = Catalog::get();
    let pricing = Pricing::get();
    let mut paths = Map::new();
    let mut schemas = Map::new();
    schemas.insert(
        "Error".into(),
        json!({
            "type": "object", "required": ["error"],
            "properties": { "error": { "type": "object",
                "required": ["type", "code", "message", "fix", "docs", "retryable"],
                "properties": {
                    "type": { "type": "string", "enum": ErrorType::ALL.iter().map(|t| t.as_str()).collect::<Vec<_>>() },
                    "code": { "type": "string", "description": "Stable error code. See the error knowledge base." },
                    "message": { "type": "string" }, "field": { "type": "string" },
                    "fix": { "type": "string" }, "docs": { "type": "string", "format": "uri" },
                    "retryable": { "type": "boolean" }, "request_id": { "type": "string" }
                }, "additionalProperties": true } }
        }),
    );
    for s in specs {
        let Some(api) = cat.api(s.id) else { continue };
        let credits = pricing.tier_credits(&api.credit_tier);
        for p in api.paths() {
            let path = if p.contains("{chain}") {
                p.replace("{chain}", &api.chain)
            } else {
                p
            };
            let op = json!({
                "operationId": s.id, "summary": s.summary, "description": s.description,
                "tags": [api.chain.clone()],
                "x-credit-tier": api.credit_tier, "x-credits": credits,
                "requestBody": { "required": true, "content": { "application/json": {
                    "schema": s.input_schema,
                    "examples": examples(s, true) } } },
                "responses": {
                    "200": { "description": "Success. Charged at the tier price.",
                        "headers": {
                            "X-Request-Id": { "schema": { "type": "string" } },
                            "X-Credits-Used": { "schema": { "type": "integer" } },
                            "X-Credits-Remaining": { "schema": { "type": "integer" } } },
                        "content": { "application/json": { "schema": s.output_schema, "examples": examples(s, false) } } },
                    "default": { "description": "Error. Never charged.",
                        "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } }
                }
            });
            paths.insert(path, json!({ api.method().to_lowercase(): op }));
        }
    }
    json!({
        "openapi": "3.1.0",
        "info": { "title": "Gumpbox API", "version": VERSION,
            "description": "Generated from code by gbx-docs. Do not edit." },
        "servers": [{ "url": "https://api.gumpbox.com" }],
        "security": [{ "bearer": [] }],
        "paths": paths,
        "components": { "schemas": schemas,
            "securitySchemes": { "bearer": { "type": "http", "scheme": "bearer", "description": "gbx_live_… or gbx_test_… key" } } }
    })
}

fn examples(s: &ApiSpec, input: bool) -> Value {
    let mut m = Map::new();
    for ex in &s.examples {
        let v = if input {
            ex.input.clone()
        } else {
            ex.output.clone()
        };
        m.insert(ex.name.clone(), json!({ "value": v }));
    }
    Value::Object(m)
}

fn llms(specs: &[ApiSpec]) -> String {
    let cat = Catalog::get();
    let mut s = format!(
        "# Gumpbox API\n\n> Crypto APIs for agents and developers: decode, build, quote, verify and render. Version {VERSION}. Generated from code.\n\nAuth: `Authorization: Bearer gbx_live_…`. Failed calls cost no credits. Errors: https://gumpbox.com/docs/errors/\n\n## Live APIs\n\n"
    );
    if specs.is_empty() {
        s.push_str("No API is live yet.\n");
    }
    for spec in specs {
        if let Some(api) = cat.api(spec.id) {
            s.push_str(&format!(
                "- [{id}](https://gumpbox.com/docs/apis/{id}.md): `{m} {p}`. {sum}.\n",
                id = spec.id,
                m = api.method(),
                p = api.paths().join(", "),
                sum = spec.summary
            ));
        }
    }
    s
}

// ---------- MCP data (ADR-022) ----------

/// Resources and actions for the MCP server's four tools. Resource =
/// `<chain>.<area>`, action = the last part of the API id.
fn mcp(specs: &[ApiSpec]) -> Value {
    let cat = Catalog::get();
    let pricing = Pricing::get();
    let mut by_res: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for s in specs {
        let Some(api) = cat.api(s.id) else { continue };
        let Some((resource, action)) = s.id.rsplit_once('.') else {
            continue;
        };
        let example = s.examples.first().map_or(
            Value::Null,
            |e| json!({ "input": e.input, "output": e.output }),
        );
        by_res.entry(resource.to_string()).or_default().push(json!({
            "name": action, "api_id": s.id, "summary": s.summary, "description": s.description,
            "tier": api.credit_tier, "credits": pricing.tier_credits(&api.credit_tier),
            "method": api.method(), "path": api.paths().first().cloned().unwrap_or_default(),
            "input_schema": s.input_schema, "output_schema": s.output_schema, "example": example,
            "errors": s.errors.iter().map(|e| e.code).collect::<Vec<_>>(),
        }));
    }
    let resources: Vec<Value> = by_res
        .into_iter()
        .map(|(name, actions)| {
            let names: Vec<&str> = actions.iter().filter_map(|a| a["name"].as_str()).collect();
            let description = format!("{}: {}", name, names.join(", "));
            json!({ "name": name, "description": description, "actions": actions })
        })
        .collect();
    json!({ "version": VERSION, "resources": resources })
}

// ---------- pricing ----------

fn pricing() -> String {
    let p = Pricing::get();
    let mut s = format!(
        "# Pricing reference\n\n{}\nFrom `packages/pricing/*.json` (version `{}`).\n\n## Plans\n\n| | ",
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
    let row = |label: &str, f: &dyn Fn(&gbx_shared_core::pricing::Plan) -> String| {
        format!(
            "| {label} | {} |\n",
            p.plans.iter().map(f).collect::<Vec<_>>().join(" | ")
        )
    };
    s.push_str(&row("Price / month", &|x| {
        format!("${}", x.price_usd_month)
    }));
    s.push_str(&row("Credits / month", &|x| group(x.credits_month)));
    s.push_str(&row("Overage / 1M credits", &|x| {
        format!("${}", x.overage_usd_per_million_credits)
    }));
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
        group(p.test_mode.credits_month),
        p.test_mode.rate_limit_rps,
        p.test_mode.tiers_allowed.join(", ")
    ));
    for t in &p.tiers {
        s.push_str(&format!(
            "| {} | {} |\n",
            t.label,
            t.credits.map_or("quoted".into(), group)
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

fn index(specs: &[ApiSpec], errors: usize) -> String {
    format!(
        "# Generated reference (version {VERSION})\n\n{}\nEverything in this folder is generated from code. The release gate runs `bun run docs:check` and blocks a merge into main when a file here differs from what the code produces.\n\n| File | Source |\n|---|---|\n| [`errors/`](errors/README.md), `errors.json` | `errors!` registries ({errors} codes) |\n| [`apis/`](apis/README.md), `openapi.json`, `llms.txt`, `mcp.json` | `ApiSpec` in each domain core ({} live APIs) + catalog |\n| [`pricing.md`](pricing.md) | `packages/pricing/*.json` |\n",
        banner_md(),
        specs.len()
    )
}
