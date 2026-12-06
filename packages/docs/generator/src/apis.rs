//! API reference from the engines: one page per API and major, OpenAPI,
//! `llms.txt` and the MCP data (ADR-020, ADR-022, ADR-025).

use crate::live::{Live, Version};
use crate::render::{Files, banner_md, pretty};
use serde_json::{Map, Value, json};
use snapfzz_shared_core::{ErrorType, VERSION};
use std::collections::BTreeMap;

fn credits(v: &Version) -> String {
    v.credits().map_or("quoted".to_string(), |c| c.to_string())
}

fn endpoint(api: &Live) -> String {
    format!("{} {}", api.entry.method(), api.entry.paths().join(", "))
}

pub fn pages(files: &mut Files, apis: &[Live]) {
    let mut idx = format!("# Live APIs\n\n{}\n", banner_md());
    if apis.is_empty() {
        idx.push_str("No API is live yet.\n");
    } else {
        idx.push_str("| API | Endpoint | Versions | Default |\n|---|---|---|---|\n");
    }
    for api in apis {
        let id = api.id();
        let d = api.default();
        let majors: Vec<String> = api
            .versions
            .iter()
            .map(|v| format!("[v{m}]({id}/v{m}.md) {}", v.status(), m = v.major))
            .collect();
        idx.push_str(&format!(
            "| [`{id}`]({id}/README.md) | `{}` | {} | {} |\n",
            endpoint(api),
            majors.join(", "),
            d.spec.version
        ));

        let mut home = format!(
            "# `{id}`\n\n{}\n{}.\n\n| | |\n|---|---|\n| Endpoint | `{}` |\n| Chain | {} |\n| Default version | {} |\n\n",
            banner_md(),
            d.spec.summary,
            endpoint(api),
            api.entry.chain,
            d.spec.version
        );
        home.push_str("## Versions\n\nEach major version is its own product, with its own price, docs and support dates. Pin one with the `Snapfzz-Version` header; without it you get the default.\n\n| Version | Status | Tier | Credits | Released | Deprecated | Sunset |\n|---|---|---|---|---|---|---|\n");
        for v in &api.versions {
            let date = |d: &Option<String>| d.clone().unwrap_or_else(|| "-".into());
            home.push_str(&format!(
                "| [v{m}](v{m}.md) ({}) | {} | `{}` | {} | {} | {} | {} |\n",
                v.spec.version,
                v.status(),
                v.cat.credit_tier,
                credits(v),
                v.cat.released_at,
                date(&v.cat.deprecated_at),
                date(&v.cat.sunset_at),
                m = v.major
            ));
        }
        files.insert(format!("apis/{id}/README.md"), home);
        for v in &api.versions {
            files.insert(format!("apis/{id}/v{}.md", v.major), version_page(api, v));
        }
    }
    files.insert("apis/README.md".into(), idx);
}

fn version_page(api: &Live, v: &Version) -> String {
    let s = &v.spec;
    let mut page = format!(
        "# `{id}` v{m}\n\n{banner}\n{summary}.\n\n{desc}\n\n| | |\n|---|---|\n| Endpoint | `{ep}` |\n| Version | {ver} ({status}) |\n| Pin | `Snapfzz-Version: {m}` |\n| Tier | `{tier}` ({credits} credits per successful call) |\n| Released | {rel} |\n",
        id = s.id,
        m = v.major,
        banner = banner_md(),
        summary = s.summary,
        desc = s.description,
        ep = endpoint(api),
        ver = s.version,
        status = v.status(),
        tier = v.cat.credit_tier,
        credits = credits(v),
        rel = v.cat.released_at,
    );
    if let Some(d) = &v.cat.deprecated_at {
        page.push_str(&format!("| Deprecated | {d} |\n"));
    }
    if let Some(d) = &v.cat.sunset_at {
        page.push_str(&format!("| Sunset | {d}: calls fail with [`api_version_sunset`](../../errors/api_version_sunset.md) |\n"));
    }
    page.push_str(&format!(
        "\n## Input\n\n```json\n{}```\n\n## Output\n\n```json\n{}```\n\n",
        pretty(&s.input_schema),
        pretty(&s.output_schema)
    ));
    page.push_str("## Examples\n\nEach example is a golden vector: the release gate runs it against the code.\n\n");
    for ex in &s.examples {
        page.push_str(&format!(
            "### {}\n\nInput:\n\n```json\n{}```\n\nOutput:\n\n```json\n{}```\n\n",
            ex.name,
            pretty(&ex.input),
            pretty(&ex.output)
        ));
    }
    if !s.errors.is_empty() {
        page.push_str("## Errors\n\nBesides the [platform errors](../../errors/README.md):\n\n");
        for e in &s.errors {
            page.push_str(&format!(
                "- [`{c}`](../../errors/{c}.md): {t}\n",
                c = e.code,
                t = e.title
            ));
        }
    }
    page
}

fn examples(v: &Version, input: bool) -> Value {
    let mut m = Map::new();
    for ex in &v.spec.examples {
        let val = if input {
            ex.input.clone()
        } else {
            ex.output.clone()
        };
        m.insert(ex.name.clone(), json!({ "value": val }));
    }
    Value::Object(m)
}

/// One operation per path, documenting the default version; `x-versions`
/// lists every live major with its schemas.
pub fn openapi(apis: &[Live]) -> Value {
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
                    "retryable": { "type": "boolean" }, "request_id": { "type": "string" },
                    "feedback_url": { "type": "string", "format": "uri" }
                }, "additionalProperties": true } }
        }),
    );
    let header = |d: &str| json!({ "schema": { "type": "string" }, "description": d });
    for api in apis {
        let d = api.default();
        let versions: Vec<Value> = api
            .versions
            .iter()
            .map(|v| {
                let mut j = v.summary_json();
                j["input_schema"] = v.spec.input_schema.clone();
                j["output_schema"] = v.spec.output_schema.clone();
                j
            })
            .collect();
        let majors: Vec<String> = api.versions.iter().map(|v| v.major.to_string()).collect();
        let op = json!({
            "x-api-id": api.id(), "summary": d.spec.summary, "description": d.spec.description,
            "tags": [api.entry.chain.clone()],
            "x-default-version": d.spec.version, "x-credit-tier": d.cat.credit_tier, "x-credits": d.credits(),
            "x-versions": versions,
            "parameters": [{ "name": "Snapfzz-Version", "in": "header", "required": false,
                "description": "Major version to call. Without it the default version answers.",
                "schema": { "type": "string", "enum": majors } }],
            "requestBody": { "required": true, "content": { "application/json": {
                "schema": d.spec.input_schema, "examples": examples(d, true) } } },
            "responses": {
                "200": { "description": "Success. Uses the credits of the version's tier.",
                    "headers": {
                        "X-Request-Id": header("Request id, also in every log line."),
                        "X-Api-Version": header("The API and full version that answered: id@MAJOR.MINOR.PATCH."),
                        "X-Feedback-Url": header("One-time URL to report a problem with this response (ADR-026)."),
                        "X-Credits-Used": { "description": "Credits used, up to three decimals (0.001).",
                            "schema": { "type": "string", "pattern": "^[0-9]+(\\.[0-9]{1,3})?$" } },
                        "X-Credits-Remaining": { "description": "Credits left, up to three decimals.",
                            "schema": { "type": "string", "pattern": "^-?[0-9]+(\\.[0-9]{1,3})?$" } } },
                    "content": { "application/json": { "schema": d.spec.output_schema, "examples": examples(d, false) } } },
                "default": { "description": "Error. No credits used.",
                    "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } }
            }
        });
        let routes = api.entry.paths();
        let several = routes.len() > 1;
        for p in routes {
            let path = if p.contains("{chain}") {
                p.replace("{chain}", &api.entry.chain)
            } else {
                p
            };
            // One API can serve several routes; OpenAPI needs a unique operationId for each.
            let mut route_op = op.clone();
            route_op["operationId"] = json!(match path.rsplit('/').next() {
                Some(last) if several => format!("{}.{last}", api.id()),
                _ => api.id().to_string(),
            });
            paths.insert(path, json!({ api.entry.method().to_lowercase(): route_op }));
        }
    }
    json!({
        "openapi": "3.1.0",
        "info": { "title": "Snapfzz", "version": VERSION,
            "description": "Generated from code by snapfzz-docs. Do not edit." },
        "servers": [{ "url": "https://api.snapfzz.com" }],
        "security": [{ "bearer": [] }],
        "paths": paths,
        "components": { "schemas": schemas,
            "securitySchemes": { "bearer": { "type": "http", "scheme": "bearer", "description": "snapfzz_live_… or snapfzz_test_… key" } } }
    })
}

pub fn llms(apis: &[Live]) -> String {
    let mut s = format!(
        "# Snapfzz\n\n> Blockchain APIs for agents and developers: decode, build, quote, verify and render. Version {VERSION}. Generated from code.\n\nAuth: `Authorization: Bearer snapfzz_live_…`. Failed calls cost no credits. One credit is USD 0.01; `X-Credits-Used` and `X-Credits-Remaining` are credits with up to three decimals (`0.001`). Pin a major with `Snapfzz-Version: <n>`. Every response has `X-Feedback-Url`: POST a short report there if something is wrong. Errors: https://snapfzz.com/docs/errors/\n\n## Live APIs\n\n"
    );
    if apis.is_empty() {
        s.push_str("No API is live yet.\n");
    }
    for api in apis {
        let d = api.default();
        let majors: Vec<String> = api
            .versions
            .iter()
            .map(|v| format!("v{} {}", v.major, v.status()))
            .collect();
        s.push_str(&format!(
            "- [{id}](https://snapfzz.com/docs/apis/{id}/v{m}.md): `{ep}`. {sum}. Versions: {vs}; default {ver}.\n",
            id = api.id(), m = d.major, ep = endpoint(api), sum = d.spec.summary, vs = majors.join(", "), ver = d.spec.version
        ));
    }
    s
}

/// Resources and actions for the MCP server's four tools. Resource =
/// `<chain>.<area>`, action = the last part of the API id. Top-level schemas
/// are the default version's; `versions` holds every live major.
pub fn mcp(apis: &[Live]) -> Value {
    let mut by_res: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for api in apis {
        let Some((resource, action)) = api.id().rsplit_once('.') else {
            continue;
        };
        let one = |v: &Version| {
            let example = v.spec.examples.first().map_or(
                Value::Null,
                |e| json!({ "input": e.input, "output": e.output }),
            );
            let mut j = v.summary_json();
            j["input_schema"] = v.spec.input_schema.clone();
            j["output_schema"] = v.spec.output_schema.clone();
            j["example"] = example;
            j["errors"] = json!(v.spec.errors.iter().map(|e| e.code).collect::<Vec<_>>());
            j
        };
        let d = api.default();
        let mut action_json = one(d);
        action_json["name"] = json!(action);
        action_json["api_id"] = json!(api.id());
        action_json["summary"] = json!(d.spec.summary);
        action_json["description"] = json!(d.spec.description);
        action_json["method"] = json!(api.entry.method());
        action_json["path"] = json!(api.entry.paths().first().cloned().unwrap_or_default());
        action_json["default_major"] = json!(d.major);
        action_json["versions"] = json!(api.versions.iter().map(one).collect::<Vec<_>>());
        by_res
            .entry(resource.to_string())
            .or_default()
            .push(action_json);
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
