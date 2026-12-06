//! Reference pages for the local tools (DEC-062, ADR-041): APIs that run in the
//! CLI on the customer's machine, free and not hosted. They have no engine, so
//! the pages come from the catalog's `local` block.

use crate::render::{Files, banner_md};
use snapfzz_shared_core::catalog::{ApiEntry, Catalog};

/// The catalog entries that run in the CLI, in catalog order.
pub fn tools() -> Vec<&'static ApiEntry> {
    Catalog::get()
        .apis
        .iter()
        .filter(|a| a.is_local() && a.local.is_some())
        .collect()
}

pub fn pages(files: &mut Files) {
    let tools = tools();
    if tools.is_empty() {
        return;
    }
    let mut idx = format!(
        "# Local tools\n\n{}\nThese tools run in the Snapfzz CLI on your own machine. They are free: no credits, no API key, nothing is sent to Snapfzz. They are not served over HTTP; a call to their route returns [`local_tool`](../errors/local_tool.md).\n\n| Tool | Command | Cost |\n|---|---|---|\n",
        banner_md()
    );
    for a in &tools {
        let Some(l) = &a.local else { continue };
        idx.push_str(&format!(
            "| [`{id}`]({id}.md) | `{}` | Free, runs in the CLI |\n",
            l.command,
            id = a.id
        ));
        files.insert(format!("local/{}.md", a.id), page(a, l));
    }
    files.insert("local/README.md".into(), idx);
}

fn page(a: &ApiEntry, l: &snapfzz_shared_core::catalog::LocalTool) -> String {
    format!(
        "# `{id}`\n\n{banner}\n{name}. Runs in the CLI, free.\n\n| | |\n|---|---|\n| Command | `{cmd}` |\n| Cost | Free. No credits, no API key. |\n| Chain | {chain} |\n| Runs | On your machine; nothing is hosted by Snapfzz |\n| HTTP | `{ep}` returns [`local_tool`](../errors/local_tool.md) |\n\n## Input\n\n{input}.\n\n## Output\n\n{output}.\n\n## Example\n\n```sh\n{example}\n```\n\nInstall the CLI with `npm i -g @snapfzz/cli`. The CLI downloads the runner on first use and checks its checksum and signature.\n",
        id = a.id,
        banner = banner_md(),
        name = a.name,
        cmd = l.command,
        chain = a.chain,
        ep = a.endpoint,
        input = l.input,
        output = l.output,
        example = l.example,
    )
}

/// Lines for `llms.txt`.
pub fn llms() -> String {
    let tools = tools();
    if tools.is_empty() {
        return String::new();
    }
    let mut s = "\n## Local tools (free, run in the CLI)\n\n".to_string();
    for a in tools {
        let Some(l) = &a.local else { continue };
        s.push_str(&format!(
            "- [{id}](https://snapfzz.com/docs/local/{id}.md): `{}`. {}. Free, runs on your machine.\n",
            l.command,
            a.name,
            id = a.id
        ));
    }
    s
}
