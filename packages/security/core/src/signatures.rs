//! Severe-attack signatures: a request that matches one is an unambiguous
//! probe. No browser, customer, agent or search engine asks a Snapfzz host for
//! these. Matching runs on the normalised path ([`crate::normalise`]).
//! `/.well-known/*` is exempt from every signature except traversal.
//!
//! False positives are refused real people: every pattern is anchored to a
//! path segment or an extension, and the tests check every route of every
//! Snapfzz surface and every catalog endpoint. Add a pattern only with a test.
//! Ported from th.legal `runtime/security/signatures.ts` without regular
//! expressions, to keep the Workers small.

use crate::normalise::{normalize_path, raw_traversal, split_url};

/// One signature: a stable id (stored with the event) and a label.
#[derive(Debug, Clone, Copy)]
pub struct Signature {
    pub id: &'static str,
    pub label: &'static str,
    test: fn(&Path) -> bool,
}

/// The normalised path split into segments (`/a/b.php` → `["a", "b.php"]`).
pub struct Path<'a> {
    pub full: &'a str,
    pub segs: Vec<&'a str>,
}

impl<'a> Path<'a> {
    fn new(full: &'a str) -> Self {
        Path {
            full,
            segs: full.split('/').filter(|s| !s.is_empty()).collect(),
        }
    }
    fn any(&self, f: impl Fn(&str) -> bool) -> bool {
        self.segs.iter().any(|s| f(s))
    }
    fn last(&self) -> &str {
        if self.full.ends_with('/') {
            ""
        } else {
            self.segs.last().copied().unwrap_or("")
        }
    }
    /// Two consecutive segments.
    fn pair(&self, a: &str, b: &str) -> bool {
        self.segs.windows(2).any(|w| w[0] == a && w[1] == b)
    }
}

/// `seg` is `name` or starts with `name` followed by one of `next`.
fn stem(seg: &str, name: &str, next: &[char]) -> bool {
    seg == name
        || seg
            .strip_prefix(name)
            .and_then(|r| r.chars().next())
            .is_some_and(|c| next.contains(&c))
}

/// `seg` ends with `.ext` for one of `exts`, and has something before it.
fn ext(seg: &str, exts: &[&str]) -> bool {
    seg.rsplit_once('.')
        .is_some_and(|(base, e)| !base.is_empty() && exts.contains(&e))
}

fn dotenv(p: &Path) -> bool {
    p.any(|s| stem(s, ".env", &['.', '_', '-']))
}

fn vcs(p: &Path) -> bool {
    p.any(|s| matches!(s, ".git" | ".svn" | ".hg" | ".bzr"))
}

fn credentials(p: &Path) -> bool {
    if p.any(|s| {
        matches!(
            s,
            ".aws" | ".ssh" | ".docker" | ".kube" | ".azure" | ".gcloud"
        )
    }) || p.pair(".config", "gcloud")
    {
        return true;
    }
    let last = p.last();
    matches!(
        last,
        ".npmrc"
            | ".pypirc"
            | ".htpasswd"
            | ".htaccess"
            | ".netrc"
            | ".bash_history"
            | ".git-credentials"
            | "credentials.json"
            | "docker-compose.yml"
            | "docker-compose.yaml"
    ) || ["secret", "secrets"].iter().any(|b| {
        last.strip_prefix(b)
            .and_then(|r| r.strip_prefix('.'))
            .is_some_and(|e| matches!(e, "json" | "yml" | "yaml"))
    }) || last
        .strip_prefix("config.")
        .is_some_and(|e| matches!(e, "json" | "yml" | "yaml" | "inc" | "bak"))
}

fn private_key(p: &Path) -> bool {
    let last = p.last();
    let id = last.strip_suffix(".pub").unwrap_or(last);
    matches!(id, "id_rsa" | "id_dsa" | "id_ecdsa" | "id_ed25519")
        || ext(last, &["pem", "key", "p12", "pfx", "jks", "keystore"])
}

fn php(p: &Path) -> bool {
    p.any(|s| {
        s.rsplit_once('.').is_some_and(|(base, e)| {
            !base.is_empty()
                && (e == "phtml"
                    || e.strip_prefix("php").is_some_and(|d| {
                        d.is_empty() || (d.len() == 1 && d.as_bytes()[0].is_ascii_digit())
                    }))
        })
    })
}

fn wordpress(p: &Path) -> bool {
    const NAMES: [&str; 11] = [
        "wp-admin",
        "wp-login",
        "wp-content",
        "wp-includes",
        "wp-json",
        "wp-config",
        "wp-cron",
        "wp-trackback",
        "wp-signup",
        "wordpress",
        "xmlrpc",
    ];
    p.any(|s| NAMES.iter().any(|n| stem(s, n, &['.'])))
}

fn db_admin(p: &Path) -> bool {
    p.any(|s| {
        matches!(
            s,
            "phpmyadmin" | "pma" | "myadmin" | "adminer" | "dbadmin" | "mysqladmin" | "sqlmanager"
        )
    })
}

fn cgi(p: &Path) -> bool {
    p.any(|s| s == "cgi-bin" || ext(s, &["cgi"]))
}

fn server_stack(p: &Path) -> bool {
    p.any(|s| {
        ext(
            s,
            &[
                "asp", "aspx", "ashx", "asmx", "jsp", "jspx", "do", "action", "cfm",
            ],
        ) || matches!(
            s,
            "actuator"
                | "jolokia"
                | "_ignition"
                | "telescope"
                | "solr"
                | "hnap1"
                | "boaform"
                | "owa"
                | "ecp"
                | "autodiscover"
        )
    }) || p.pair("manager", "html")
}

fn server_files(p: &Path) -> bool {
    const NAMES: [&str; 7] = [
        "server-status",
        "server-info",
        "web.config",
        "web.xml",
        "nginx.conf",
        "httpd.conf",
        "phpinfo",
    ];
    p.any(|s| NAMES.iter().any(|n| stem(s, n, &['.'])))
}

fn exploit_path(p: &Path) -> bool {
    p.full.contains("vendor/phpunit")
        || p.full.contains("eval-stdin")
        || p.last() == "shell"
        || p.any(|s| s.starts_with("shell."))
        || p.any(|s| {
            ["cmd", "c99", "r57", "webshell"]
                .iter()
                .any(|n| stem(s, n, &['.']))
        })
}

fn dump(p: &Path) -> bool {
    let last = p.last();
    ext(
        last,
        &[
            "sql", "sqlite", "sqlite3", "db", "bak", "old", "orig", "swp", "save",
        ],
    ) || last.split_once('.').is_some_and(|(base, e)| {
        matches!(base, "backup" | "dump" | "database")
            && matches!(e, "zip" | "tar" | "tgz" | "gz" | "rar" | "7z" | "tar.gz")
    })
}

fn system_file(p: &Path) -> bool {
    p.pair("etc", "passwd")
        || p.pair("etc", "shadow")
        || p.pair("etc", "hosts")
        || p.pair("proc", "self")
        || p.pair("windows", "system32")
        || p.any(|s| matches!(s, "win.ini" | "boot.ini"))
}

fn traversal(p: &Path) -> bool {
    p.any(|s| s == "..") || p.full.contains('\0')
}

pub const TRAVERSAL: Signature = Signature {
    id: "traversal",
    label: "Path traversal or null byte",
    test: traversal,
};

pub const SEVERE: [Signature; 13] = [
    Signature {
        id: "dotenv",
        label: "Environment file probe (.env)",
        test: dotenv,
    },
    Signature {
        id: "vcs",
        label: "Version-control metadata probe (.git, .svn, .hg)",
        test: vcs,
    },
    Signature {
        id: "credentials",
        label: "Credential or config file probe",
        test: credentials,
    },
    Signature {
        id: "private-key",
        label: "Private key file probe",
        test: private_key,
    },
    Signature {
        id: "php",
        label: "PHP endpoint probe (no Snapfzz host runs PHP)",
        test: php,
    },
    Signature {
        id: "wordpress",
        label: "WordPress probe",
        test: wordpress,
    },
    Signature {
        id: "db-admin",
        label: "Database admin tool probe",
        test: db_admin,
    },
    Signature {
        id: "cgi",
        label: "CGI probe",
        test: cgi,
    },
    Signature {
        id: "server-stack",
        label: "Foreign server-stack probe (ASP, JSP, CFM, actuator)",
        test: server_stack,
    },
    Signature {
        id: "server-files",
        label: "Server internals probe",
        test: server_files,
    },
    Signature {
        id: "exploit-path",
        label: "Known exploit path",
        test: exploit_path,
    },
    Signature {
        id: "dump",
        label: "Backup or dump file probe",
        test: dump,
    },
    Signature {
        id: "system-file",
        label: "System file probe",
        test: system_file,
    },
];

/// The first severe signature the URL matches, or `None`. `raw_url` is the URL
/// exactly as received.
pub fn match_severe(raw_url: &str) -> Option<&'static Signature> {
    let (target, raw_path) = split_url(raw_url)?;
    if raw_traversal(target) {
        return Some(&TRAVERSAL);
    }
    let normalized = normalize_path(raw_path);
    let p = Path::new(&normalized);
    if (TRAVERSAL.test)(&p) {
        return Some(&TRAVERSAL);
    }
    if normalized.starts_with("/.well-known/") {
        return None;
    }
    SEVERE.iter().find(|s| (s.test)(&p))
}

/// Every signature id, for the admin filters.
pub fn ids() -> impl Iterator<Item = &'static str> {
    std::iter::once(TRAVERSAL.id).chain(SEVERE.iter().map(|s| s.id))
}

#[cfg(test)]
#[path = "signatures_tests.rs"]
mod tests;
