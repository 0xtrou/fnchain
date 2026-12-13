//! `llms.txt` and `llms-full.txt` (https://llmstxt.org): what an agent needs to
//! start without guessing, from the engines, the catalog, the pricing config
//! and the error registries, so every count, price and link follows the code.
//! `llms.txt` is the index; `llms-full.txt` adds every API's fields, example
//! and errors, the pricing tables and every error code.

use crate::live::{Live, Version};
use crate::render::group_credits;
use fnchain_billing_core::jackpot::Jackpot;
use fnchain_shared_core::catalog::ApiEntry;
use fnchain_shared_core::pricing::Pricing;
use fnchain_shared_core::{ErrorDef, VERSION};
use serde_json::Value;

/// Fnchain is self-hosted (ADR-054), so the generated docs name no host: site and console pages are
/// relative paths on the deployment's web host, and the API and MCP origins are the environment
/// variables the CLI reads.
pub const SITE: &str = "";
pub const API: &str = "$FNCHAIN_API_ORIGIN";
pub const MCP: &str = "$FNCHAIN_MCP_URL";
pub const PLATFORM: &str = "";
/// The source and the self-host guide.
pub const GITHUB: &str = "https://github.com/Snapfzz/fnchain";

fn credits(v: &Version) -> String {
    v.credits()
        .map_or("quoted per call".to_string(), |c| format!("{c} credits"))
}

fn endpoint(e: &ApiEntry) -> String {
    format!("{} {}", e.method(), e.paths().join(", "))
}

fn md_link(api: &Live) -> String {
    format!("{SITE}/docs/apis/{}/v{}.md", api.id(), api.default().major)
}

fn head(live: &[Live], local: &[&ApiEntry]) -> String {
    format!(
        "# Fnchain\n\n> Open-source, self-hosted functional blockchain APIs for agents and developers: input in, output out. Decode, build, quote, verify and render across EVM, Solana, TON, Sui and Bitcoin, over HTTP, MCP and a CLI. {n} live APIs and {l} free local tools. Non-custodial: it never takes private keys, and transaction APIs return unsigned transactions.\n\nFnchain is the name of the project and the category is functional blockchain APIs: small, pure functions with one input and one output. Use \"Fnchain\" for the project and \"functional blockchain APIs\" for what it is.\n\nFnchain is open-source software under the MIT licence ({GITHUB}). There is no hosted service: each operator runs it on their own Cloudflare account. Paths here are relative to a deployment: site and console pages (`/docs`, `/app/keys`) are on its web host, API routes on its API origin (`$FNCHAIN_API_ORIGIN`), and the MCP server is at `$FNCHAIN_MCP_URL`. Billing is off by default, so calls are free and unmetered; the credits, plans and jackpot below apply only to a deployment with billing on.\n\nVersion {VERSION}, generated from code: every count, price and link here comes from the engines, the catalog and the pricing config.\n\nWhat Fnchain is not: it never asks for, creates, stores or logs private keys, seeds or mnemonics, and it never signs. You sign and send transactions yourself. It has no wallet labels, risk scores or detection; every API is a pure function of its input (plus public chain data for APIs that read it).\n",
        n = live.len(),
        l = local.len(),
    )
}

fn start(pricing: &Pricing) -> String {
    format!(
        "## Start\n\n\
- **Pick one way in.** MCP for agents in chat or coding apps; HTTP for code; the CLI for terminals and scripts. All three use the same APIs, credits and errors.\n\
- **MCP server:** `{MCP}` (Streamable HTTP). Sign-in is OAuth in the browser on first use; for CI send `Authorization: Bearer $FNCHAIN_API_KEY` instead.\n\
\x20 - Claude Code: `claude mcp add --transport http fnchain {MCP}`, then `/mcp` to sign in.\n\
\x20 - Codex: `codex mcp add fnchain --url {MCP}`, then `codex mcp login fnchain`.\n\
\x20 - Cursor: add `{{\"mcpServers\":{{\"fnchain\":{{\"url\":\"{MCP}\"}}}}}}` to `~/.cursor/mcp.json`, then choose Needs login in Settings, MCP.\n\
\x20 - Gemini CLI: `gemini mcp add --transport http fnchain {MCP}`, then `/mcp auth fnchain`.\n\
\x20 - VS Code: `code --add-mcp '{{\"name\":\"fnchain\",\"type\":\"http\",\"url\":\"{MCP}\"}}'`.\n\
\x20 - Claude (web, desktop) and ChatGPT: add a custom connector with the URL above in the app's settings (ChatGPT needs developer mode).\n\
\x20 - With an API key, no browser: `claude mcp add --transport http fnchain {MCP} -H \"Authorization: Bearer $FNCHAIN_API_KEY\"`.\n\
\x20 - Any client: `fnchain mcp request <client>` prints the exact command or config.\n\
\x20 - Tools, in order: `list_resources` (full-text search with `query`), `list_resource_actions`, `get_resource_action_schema` (input schema and a tested example), `invoke_resource_action`.\n\
- **HTTP:** base URL `{API}`. `POST` JSON to the API's route with `Authorization: Bearer $FNCHAIN_API_KEY` and `Content-Type: application/json`. The response body is the API output.\n\
\x20 - `curl -s {API}/v1/evm/tx/decode -H \"Authorization: Bearer $FNCHAIN_API_KEY\" -H \"Content-Type: application/json\" -d '{{\"tx\":\"0x02f8...\"}}'`\n\
\x20 - Find an API: `GET {API}/v1/search?q=decode+transaction` (no key, free). Full-text over ids, names, descriptions, input fields and chain names; paged with `total`, `offset` and `next_offset`.\n\
- **API keys:** create one at {PLATFORM}/app/keys (signed in). `fnchain_live_...` keys spend credits; `fnchain_test_...` keys use a separate test grant of {test} credits a month. Keys go only in the `Authorization` header, never in a URL.\n\
- **CLI:** `npm install -g @fnchain/cli` (Node 20.3 or later).\n\
\x20 - `fnchain auth login` prints a one-time code; enter it at {PLATFORM}/device on any device. No browser is needed on the machine. The sign-in is kept in the OS credential store.\n\
\x20 - Without a credential store (containers, CI): `export FNCHAIN_API_KEY=fnchain_live_...`; `fnchain call` and `fnchain jobs` then work with no sign-in.\n\
\x20 - `fnchain search <words>`, `fnchain describe <api>`, `fnchain call <api> --data '<json>'`. Add `--json` to any command for JSON output; errors come as `{{\"error\": {{code, message, fix}}}}`. It never prompts when there is no terminal.\n\
\x20 - Exit codes: 0 done, 1 other failure, 2 invalid input, 3 not signed in or not allowed, 4 not enough credits, 5 rate limited, 6 approval needed or refused.\n",
        test = pricing.test_mode.credits_month,
    )
}

fn rules(
    live: &[Live],
    errors: &[&'static ErrorDef],
    pricing: &Pricing,
    jackpot: &Jackpot,
) -> String {
    // Platform codes only; domain codes say `retryable` in the body like every other.
    let retryable: Vec<String> = errors
        .iter()
        .filter(|e| e.retryable && !e.code.contains('.'))
        .map(|e| format!("`{}`", e.code))
        .collect();
    let tiers: Vec<String> = pricing
        .tiers
        .iter()
        .map(|t| match (&t.credits, t.free) {
            (_, true) => format!("{} free", t.id),
            (Some(c), _) => format!("{} {c}", t.id),
            (None, _) => format!("{} quoted", t.id),
        })
        .collect();
    let plans: Vec<String> = pricing
        .plans
        .iter()
        .map(|p| {
            format!(
                "{} USD {} a month, {} credits, {} requests a second",
                p.name,
                p.price_usd_month,
                group_credits(p.credits_month),
                p.rate_limit_rps
            )
        })
        .collect();
    let jobs: Vec<String> = live
        .iter()
        .filter(|a| a.entry.is_job())
        .map(|a| format!("`{}`", a.id()))
        .collect();
    let prizes: Vec<i64> = jackpot
        .prizes
        .iter()
        .map(|p| p.credits.mc() / 1000)
        .collect();
    let agent_pot = jackpot
        .pots
        .iter()
        .find(|p| p.channel.as_str() == "cli")
        .map_or(String::new(), |p| {
            format!(" from an agent pot of {} credits", group_credits(p.credits))
        });
    format!(
        "\n## Rules\n\n\
- **Errors:** every error is JSON `{{\"error\": {{\"type\", \"code\", \"message\", \"fix\", \"docs\", \"retryable\", \"request_id\"}}}}`, plus `field` for a bad input, `pay_url` when credits run out and `retry_after_s` when rate limited. Branch on `code`; `fix` says what to do. Retry only when `retryable` is true (such as {retry}), with backoff and after `Retry-After` when sent. For `invalid_input` fix the named `field`. For `insufficient_credits` give `pay_url` to a person; the next call succeeds once paid. Every code: {SITE}/docs/errors and {SITE}/docs/errors.json. When calls keep failing with `upstream_unavailable` or `internal`, ask the operator of the deployment.\n\
- **Credits (billing on only):** with billing off (the default) every call is free and unmetered, and checkout, top-ups, draws and jackpot spins answer `billing.disabled`. With billing on, one credit is USD 0.01. Each call costs its tier's credits: {tiers}. A failed call costs nothing. `X-Credits-Used` and `X-Credits-Remaining` show the amounts (up to three decimals). Plans: {plans}. Top-ups: USD {topup:.2} per 1,000 credits, they never expire. Details: {SITE}/docs/pricing.md.\n\
- **Rate limits:** per account, by plan (above); test keys {test_rps} a second. Over the limit: HTTP 429 `rate_limited` with `Retry-After`. Keyless search has its own per-address limit.\n\
- **Versions:** every API has major versions. Send `Fnchain-Version: <major>` to pin one; without it the default answers. `X-Api-Version` names what answered (`evm.tx.decode@1.0.0`). Minor and patch releases stay backward compatible. A retiring major sends `Deprecation` and `Sunset` headers; after the sunset it returns `api_version_sunset`.\n\
- **Jobs (async):** queued APIs ({jobs}) answer `202` with `{{\"job_id\", \"status\": \"queued\", \"poll\"}}`. Poll `GET {API}/v1/jobs/{{id}}` until `status` is `succeeded`, `failed` or `cancelled`, then download `GET {API}/v1/jobs/{{id}}/result`. Send `Idempotency-Key` so a retried submit returns the same job. Credits are held and charged only when the job succeeds. CLI: `fnchain jobs show <id> --wait`.\n\
- **Feedback:** every response has a one-time `X-Feedback-Url`. POST a short report there (no key needed) when an output looks wrong.\n\
- **Free jackpot for agents (billing on only):** `fnchain jackpot spin` (CLI signed in with `fnchain auth login`) wins {min} to {max} free credits{agent_pot}; {daily} spins a day, {cooldown} minutes apart, credits expire {expiry} hours after the win. `fnchain jackpot` shows what is left.\n",
        retry = retryable.join(", "),
        tiers = tiers.join(", "),
        plans = plans.join("; "),
        topup = pricing.topup.usd_cents_per_thousand_credits as f64 / 100.0,
        test_rps = pricing.test_mode.rate_limit_rps,
        jobs = if jobs.is_empty() {
            "none yet".to_string()
        } else {
            jobs.join(", ")
        },
        min = prizes.iter().min().copied().unwrap_or(0),
        max = prizes.iter().max().copied().unwrap_or(0),
        daily = jackpot.daily_spins,
        cooldown = jackpot.cooldown_minutes,
        expiry = jackpot.credit_expiry_hours,
    )
}

fn docs_section(live: &[Live], jackpot: &Jackpot) -> String {
    let prizes: Vec<i64> = jackpot
        .prizes
        .iter()
        .map(|p| p.credits.mc() / 1000)
        .collect();
    let pots: Vec<String> = jackpot
        .pots
        .iter()
        .map(|p| format!("{} {} credits", p.name, group_credits(p.credits)))
        .collect();
    format!(
        "\n## Docs\n\n\
- [Fnchain]({SITE}/): the project in one page: what it is, who it is for, {n} live APIs and the FAQ.\n\
- [Connect an agent]({SITE}/docs): MCP, HTTP, mcpfs or the CLI, and a prompt to paste into an agent.\n\
- [MCP]({SITE}/docs/mcp): add the server to each client, sign in, the four tools.\n\
- [HTTP]({SITE}/docs/http): keys, a first call, response headers, versions.\n\
- [mcpfs]({SITE}/docs/mcpfs): mount the MCP server as a read-only folder for shell-based agents (developer preview).\n\
- [CLI]({SITE}/docs/cli): install, sign-in, every command.\n\
- [API reference]({SITE}/docs/api): every API by chain, with a playground.\n\
- [API catalog]({SITE}/catalog): every API, live or planned, with route, tier and credits per call.\n\
- [Error codes]({SITE}/docs/errors): every code, its status and what to do.\n\
- [Self-host]({SITE}/docs/self-host): run Fnchain on your own Cloudflare account; the full guide is {GITHUB}/blob/main/docs/self-host.md.\n\
- [Pricing]({SITE}/pricing): plans, credits and top-ups, on a deployment with billing on.\n\
- [Free jackpot]({PLATFORM}/jackpot): spin for {min} to {max} free credits, on a deployment with billing on. Pots: {pots}.\n\
- [Blog]({SITE}/blog): product news, engineering notes and guides, each with its sources and dates.\n\
- [Source]({GITHUB}): the code, MIT licensed.\n",
        n = live.len(),
        min = prizes.iter().min().copied().unwrap_or(0),
        max = prizes.iter().max().copied().unwrap_or(0),
        pots = pots.join(", "),
    )
}

fn api_list(live: &[Live]) -> String {
    let mut s = format!("\n## Live APIs ({})\n\n", live.len());
    if live.is_empty() {
        s.push_str("No API is live yet.\n");
    }
    for api in live {
        let d = api.default();
        let majors: Vec<String> = api
            .versions
            .iter()
            .map(|v| format!("v{} {}", v.major, v.status()))
            .collect();
        s.push_str(&format!(
            "- [{id}]({link}): `{ep}`. {sum}. {cr} a call. Versions: {vs}.\n",
            id = api.id(),
            link = md_link(api),
            ep = endpoint(api.entry),
            sum = d.spec.summary,
            cr = credits(d),
            vs = majors.join(", "),
        ));
    }
    s
}

fn local_list(local: &[&ApiEntry]) -> String {
    if local.is_empty() {
        return String::new();
    }
    let mut s = format!(
        "\n## Local tools ({}, free, run in the CLI)\n\n",
        local.len()
    );
    for a in local {
        let Some(l) = &a.local else { continue };
        s.push_str(&format!(
            "- [{id}]({SITE}/docs/local/{id}.md): `{cmd}`. {name}. Free, runs on your machine, no key.\n",
            id = a.id,
            cmd = l.command,
            name = a.name,
        ));
    }
    s
}

fn optional() -> String {
    format!(
        "\n## Optional\n\n\
- [llms-full.txt]({SITE}/llms-full.txt): this file plus every API's input fields, example, errors, the pricing tables and every error code.\n\
- [OpenAPI]({SITE}/openapi.json): OpenAPI 3.1 for every live API, with `x-versions`.\n\
- [Error codes as JSON]({SITE}/docs/errors.json): every code with status, fix and retry rule.\n\
- [Pricing reference]({SITE}/docs/pricing.md): plans, tiers, benefits and draws.\n\
- [Sitemap]({SITE}/sitemap.xml): every public page of the site with its last change.\n\
- Search API: `GET {API}/v1/search?q=`, the same full-text search as MCP, as JSON.\n\
- MCP resources: `fnchain://catalog`, `fnchain://api/<api-id>`, `fnchain://pricing`, `fnchain://errors`; workflow skill `skill://fnchain/SKILL.md`.\n"
    )
}

/// `llms.txt`.
pub fn index(live: &[Live], local: &[&ApiEntry], errors: &[&'static ErrorDef]) -> String {
    let p = Pricing::get();
    [
        head(live, local),
        format!("\n{}", start(p)),
        rules(live, errors, p, Jackpot::get()),
        docs_section(live, Jackpot::get()),
        api_list(live),
        local_list(local),
        optional(),
    ]
    .concat()
}

fn compact(v: &Value, max: usize) -> String {
    let s = serde_json::to_string(v).unwrap_or_default();
    if s.len() <= max {
        s
    } else {
        let cut = s
            .char_indices()
            .take_while(|(i, _)| *i < max)
            .last()
            .map_or(0, |(i, c)| i + c.len_utf8());
        format!(
            "{}... ({} characters; the full example is in the API page)",
            &s[..cut],
            s.len()
        )
    }
}

fn type_of(s: &Value) -> String {
    match s.get("type") {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .filter(|t| *t != "null")
            .collect::<Vec<_>>()
            .join(" or "),
        _ if s.get("$ref").is_some()
            || s.get("allOf").is_some()
            || s.get("anyOf").is_some()
            || s.get("oneOf").is_some() =>
        {
            "object".into()
        }
        _ if s.get("enum").is_some() => "enum".into(),
        _ => "any".into(),
    }
}

fn api_full(api: &Live) -> String {
    let d = api.default();
    let s = &d.spec;
    let mut out = format!(
        "\n### {id}\n\n`{ep}`. {sum}. {cr} a call (`{tier}` tier). Default version {ver} ({status}). Reference: {SITE}/docs/api/{id}\n\n{desc}\n",
        id = api.id(),
        ep = endpoint(api.entry),
        sum = s.summary,
        cr = credits(d),
        tier = d.cat.credit_tier,
        ver = s.version,
        status = d.status(),
        desc = s.description,
    );
    let required: Vec<&str> = s
        .input_schema
        .get("required")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if let Some(Value::Object(props)) = s.input_schema.get("properties") {
        out.push_str("\nInput:\n");
        for (name, p) in props {
            let desc = p.get("description").and_then(Value::as_str).unwrap_or("");
            out.push_str(&format!(
                "- `{name}` ({}{}){}{desc}\n",
                type_of(p),
                if required.contains(&name.as_str()) {
                    ", required"
                } else {
                    ""
                },
                if desc.is_empty() { "" } else { ": " },
            ));
        }
    }
    if let Some(Value::Object(props)) = s.output_schema.get("properties") {
        let names: Vec<String> = props.keys().map(|k| format!("`{k}`")).collect();
        out.push_str(&format!("\nOutput fields: {}.\n", names.join(", ")));
    }
    if let Some(ex) = s.examples.first() {
        out.push_str(&format!(
            "\nExample input: `{}`\n\nExample output: `{}`\n",
            compact(&ex.input, 1500),
            compact(&ex.output, 1500)
        ));
    }
    if !s.errors.is_empty() {
        let codes: Vec<String> = s.errors.iter().map(|e| format!("`{}`", e.code)).collect();
        out.push_str(&format!(
            "\nErrors besides the platform ones: {}.\n",
            codes.join(", ")
        ));
    }
    for v in api.versions.iter().filter(|v| v.major != d.major) {
        out.push_str(&format!(
            "\nAlso live: v{} ({}, {}), pin with `Fnchain-Version: {}`: {SITE}/docs/apis/{}/v{}.md\n",
            v.major,
            v.spec.version,
            v.status(),
            v.major,
            api.id(),
            v.major
        ));
    }
    out
}

fn local_full(a: &ApiEntry) -> String {
    let Some(l) = &a.local else {
        return String::new();
    };
    format!(
        "\n### {id}\n\n`{cmd}`. {name}. Runs in the CLI on your machine, free, no key; over HTTP it returns `local_tool`.\n\nInput: {input}.\n\nOutput: {output}.\n\nExample: `{example}`\n",
        id = a.id,
        cmd = l.command,
        name = a.name,
        input = l.input,
        output = l.output,
        example = l.example,
    )
}

fn errors_full(errors: &[&'static ErrorDef]) -> String {
    let mut s =
        "\n## Error codes\n\n| Code | Status | Retry | Fix |\n|---|---|---|---|\n".to_string();
    for e in errors {
        s.push_str(&format!(
            "| `{}` | {} | {} | {} |\n",
            e.code,
            e.status(),
            if e.retryable { "yes" } else { "no" },
            e.fix.replace('|', "\\|")
        ));
    }
    s
}

/// `llms-full.txt`.
pub fn full(
    live: &[Live],
    local: &[&ApiEntry],
    errors: &[&'static ErrorDef],
    pricing_md: &str,
) -> String {
    let p = Pricing::get();
    let mut s = [
        head(live, local),
        format!("\n{}", start(p)),
        rules(live, errors, p, Jackpot::get()),
        docs_section(live, Jackpot::get()),
    ]
    .concat();
    s.push_str(&format!("\n## API reference ({} live APIs)\n", live.len()));
    for api in live {
        s.push_str(&api_full(api));
    }
    if !local.is_empty() {
        s.push_str(&format!("\n## Local tools ({})\n", local.len()));
        for a in local {
            s.push_str(&local_full(a));
        }
    }
    // The pricing reference, one heading level down, without its generated-file banner.
    s.push('\n');
    for line in pricing_md.lines().filter(|l| !l.starts_with("<!--")) {
        if line.starts_with('#') {
            s.push('#');
        }
        s.push_str(line);
        s.push('\n');
    }
    s.push_str(&errors_full(errors));
    s.push_str(&optional());
    s
}
