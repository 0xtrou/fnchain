//! From a method and path to the call the gateway makes: which API, which
//! version, how many list credits, which service binding.

use fnchain_shared_core::catalog::{ApiEntry, ApiVersion, CHAINS, Catalog, Matched};
use fnchain_shared_core::pricing::Pricing;
use fnchain_shared_core::{ApiError, codes};

/// Service binding of the Worker that serves a domain (`evm` → `CHAIN_EVM`,
/// `util` → `UTIL`). `None` for a name that is not a domain.
pub fn binding_for(domain: &str) -> Option<String> {
    if CHAINS.contains(&domain) {
        Some(format!("CHAIN_{}", domain.to_ascii_uppercase()))
    } else if domain == "util" {
        Some("UTIL".to_string())
    } else {
        None
    }
}

/// Step 1: match the request to an API. Unknown routes are `route_not_found`.
pub fn route<'a>(
    catalog: &'a Catalog,
    method: &str,
    path: &'a str,
) -> Result<Matched<'a>, ApiError> {
    catalog
        .route(method, path)
        .ok_or_else(|| ApiError::of(&codes::ROUTE_NOT_FOUND))
}

/// The call after route, version and price are settled.
#[derive(Debug, Clone)]
pub struct CallPlan<'a> {
    pub api: &'a ApiEntry,
    pub version: &'a ApiVersion,
    /// Credit tier of the version (ADR-025).
    pub tier: &'a str,
    /// Price of the tier before benefits, in millicredits.
    pub list_credits: i64,
    pub binding: String,
    /// A job API (`queue-r2`): the call is submitted to the jobs Worker, which answers `202`.
    pub queued: bool,
}

/// How long the credits of a job stay held (the AccountDO alarm frees them after that).
pub const JOB_HOLD_MS: i64 = 2 * 3_600_000;

/// Binding of the jobs Worker, which serves every API with runtime `queue-r2`.
pub const JOBS_BINDING: &str = "JOBS";

/// Steps 3 and 4: resolve the version (`Fnchain-Version`, today's date from the
/// clock) and price it from the version's credit tier.
pub fn plan<'a>(
    matched: Matched<'a>,
    pricing: &Pricing,
    version_header: Option<&str>,
    today: &str,
) -> Result<CallPlan<'a>, ApiError> {
    let api = matched.api;
    if api.is_local() {
        let command = api.local.as_ref().map_or("the CLI", |l| l.command.as_str());
        return Err(ApiError::new(
            &codes::LOCAL_TOOL,
            format!("{} runs in the CLI, free: `{command}`.", api.id),
        ));
    }
    let queued = api.is_job() && api.runtime == "queue-r2";
    if api.is_job() && !queued {
        return Err(ApiError::new(
            &codes::API_NOT_AVAILABLE,
            format!(
                "{} runs as an asynchronous job, which is not served yet.",
                api.id
            ),
        ));
    }
    let version = api.resolve_version(version_header, today)?;
    let list_credits = pricing.tier_mc(&version.credit_tier).ok_or_else(|| {
        ApiError::new(
            &codes::API_NOT_AVAILABLE,
            format!("{}@{} has no fixed price.", api.id, version.major),
        )
    })?;
    let binding = if queued {
        JOBS_BINDING.to_string()
    } else {
        binding_for(matched.domain()).ok_or_else(|| ApiError::of(&codes::ROUTE_NOT_FOUND))?
    };
    Ok(CallPlan {
        api,
        version,
        tier: &version.credit_tier,
        list_credits,
        binding,
        queued,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: &str = r#"{
      "groups": [{"id": "tx"}],
      "apis": [
        {"id": "evm.tx.batch", "endpoint": "POST /v1/evm/tx/batch", "chain": "evm", "group": "tx",
         "runtime": "worker", "credit_tier": "instant",
         "versions": [
           {"major": 1, "status": "deprecated", "credit_tier": "instant", "released_at": "2026-01-01",
            "deprecated_at": "2026-06-01", "sunset_at": "2027-01-01"},
           {"major": 2, "status": "stable", "credit_tier": "light", "released_at": "2026-06-01"}]},
        {"id": "evm.tx.later", "endpoint": "POST /v1/evm/tx/later", "chain": "evm", "group": "tx",
         "runtime": "worker", "credit_tier": "instant"},
        {"id": "multi.tx.build", "endpoint": "POST /v1/{chain}/tx/build", "chain": "multi", "group": "tx",
         "runtime": "worker", "credit_tier": "light",
         "versions": [{"major": 1, "status": "stable", "credit_tier": "light", "released_at": "2026-06-01"}]},
        {"id": "multi.format", "endpoint": "POST /v1/util/format", "chain": "multi", "group": "tx",
         "runtime": "worker", "credit_tier": "instant",
         "versions": [{"major": 1, "status": "stable", "credit_tier": "instant", "released_at": "2026-06-01"}]},
        {"id": "evm.create2.salt", "endpoint": "POST /v1/evm/create2/salt", "chain": "evm", "group": "tx",
         "runtime": "local", "credit_tier": "local", "credits_per_call": null,
         "local": {"command": "fnchain salt create2", "input": "i", "output": "o", "example": "e"}},
                {"id": "evm.deploy.verify", "endpoint": "POST /v1/evm/deploy/verify (job)", "chain": "evm", "group": "tx",
         "runtime": "container", "credit_tier": "heavy",
         "versions": [{"major": 1, "status": "stable", "credit_tier": "heavy", "released_at": "2026-06-01"}]},
        {"id": "evm.merkle.distribution", "endpoint": "POST /v1/evm/merkle/distribution (job)", "chain": "evm", "group": "tx",
         "runtime": "queue-r2", "credit_tier": "heavy",
         "versions": [{"major": 1, "status": "beta", "credit_tier": "heavy", "released_at": "2026-06-01"}]}
      ]}"#;

    fn run(
        method: &str,
        path: &str,
        header: Option<&str>,
        today: &str,
    ) -> Result<(String, u32, i64, String), ApiError> {
        let cat = Catalog::parse(CATALOG).unwrap();
        let m = route(&cat, method, path)?;
        let p = plan(m, Pricing::get(), header, today)?;
        Ok((p.api.id.clone(), p.version.major, p.list_credits, p.binding))
    }

    #[test]
    fn local_tools_are_never_priced_or_routed() {
        let err = run("POST", "/v1/evm/create2/salt", None, "2026-12-05").unwrap_err();
        assert_eq!(err.code(), "local_tool");
        assert!(
            format!("{err:?}").contains("fnchain salt create2"),
            "{err:?}"
        );
    }

    #[test]
    fn bindings() {
        assert_eq!(binding_for("evm").as_deref(), Some("CHAIN_EVM"));
        assert_eq!(binding_for("bitcoin").as_deref(), Some("CHAIN_BITCOIN"));
        assert_eq!(binding_for("util").as_deref(), Some("UTIL"));
        assert_eq!(binding_for("nope"), None);
    }

    #[test]
    fn default_version_is_highest_stable_and_priced_by_its_tier() {
        let light = Pricing::get().tier_mc("light").unwrap();
        let instant = Pricing::get().tier_mc("instant").unwrap();
        let (id, major, credits, binding) =
            run("POST", "/v1/evm/tx/batch", None, "2026-12-05").unwrap();
        assert_eq!((id.as_str(), major, credits), ("evm.tx.batch", 2, light));
        assert_eq!(binding, "CHAIN_EVM");
        // Pinning the older major uses its own tier (ADR-025).
        let (_, major, credits, _) =
            run("POST", "/v1/evm/tx/batch", Some("1"), "2026-12-05").unwrap();
        assert_eq!((major, credits), (1, instant));
    }

    #[test]
    fn version_errors() {
        let e = run("POST", "/v1/evm/tx/batch", Some("9"), "2026-12-05").unwrap_err();
        assert_eq!(e.code(), "api_version_not_found");
        let e = run("POST", "/v1/evm/tx/batch", Some("x"), "2026-12-05").unwrap_err();
        assert_eq!(e.code(), "invalid_version");
        // The deprecated major is retired once its sunset date has passed.
        let e = run("POST", "/v1/evm/tx/batch", Some("1"), "2027-01-01").unwrap_err();
        assert_eq!(e.code(), "api_version_sunset");
    }

    #[test]
    fn routes_and_availability() {
        assert_eq!(
            run("POST", "/v1/nope", None, "2026-12-05")
                .unwrap_err()
                .code(),
            "route_not_found"
        );
        assert_eq!(
            run("GET", "/v1/evm/tx/batch", None, "2026-12-05")
                .unwrap_err()
                .code(),
            "route_not_found"
        );
        assert_eq!(
            run("POST", "/v1/evm/tx/later", None, "2026-12-05")
                .unwrap_err()
                .code(),
            "api_not_available"
        );
        assert_eq!(
            run("POST", "/v1/evm/deploy/verify", None, "2026-12-05")
                .unwrap_err()
                .code(),
            "api_not_available"
        );
    }

    #[test]
    fn a_queue_r2_api_is_submitted_to_the_jobs_worker() {
        let cat = Catalog::parse(CATALOG).unwrap();
        let m = route(&cat, "POST", "/v1/evm/merkle/distribution").unwrap();
        let p = plan(m, Pricing::get(), None, "2026-12-05").unwrap();
        assert_eq!((p.binding.as_str(), p.queued), ("JOBS", true));
        assert_eq!(p.list_credits, Pricing::get().tier_mc("heavy").unwrap());
        // A container job is still not served.
        let m = route(&cat, "POST", "/v1/evm/deploy/verify").unwrap();
        assert!(!plan(m, Pricing::get(), None, "2026-12-05").is_ok());
    }

    #[test]
    fn chain_routes_and_util() {
        let (_, _, _, b) = run("POST", "/v1/solana/tx/build", None, "2026-12-05").unwrap();
        assert_eq!(b, "CHAIN_SOLANA");
        let (_, _, _, b) = run("POST", "/v1/util/format", None, "2026-12-05").unwrap();
        assert_eq!(b, "UTIL");
        assert!(run("POST", "/v1/dogecoin/tx/build", None, "2026-12-05").is_err());
    }
}
