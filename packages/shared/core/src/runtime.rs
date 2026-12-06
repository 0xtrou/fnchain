//! Which environment a Worker runs in, and whether dev behaviour is on.
//!
//! `ENVIRONMENT` is required and must be one of `production`, `staging` or
//! `dev`. Dev behaviour (a sign-in link in the response, the dev payment
//! provider, time travel for tasks) needs `ENVIRONMENT=dev` **and**
//! `DEV_MODE=1`. `DEV_MODE` is only written to `.dev.vars` by `bun run dev`,
//! which is never deployed, and the deploy script refuses any `DEV_*` variable.
//! A Worker with a missing or unknown `ENVIRONMENT`, or with `DEV_MODE` set
//! outside `dev`, answers every request with an error instead of guessing.

/// The environments a Worker may be deployed to.
pub const ENVIRONMENTS: [&str; 3] = ["production", "staging", "dev"];

/// Whether dev behaviour is on. `Err` when the configuration cannot be trusted.
pub fn dev_mode(environment: Option<&str>, dev_flag: Option<&str>) -> Result<bool, String> {
    let env = environment.map(str::trim).unwrap_or_default();
    if env.is_empty() {
        return Err("ENVIRONMENT is not set".into());
    }
    if !ENVIRONMENTS.contains(&env) {
        return Err(format!(
            "ENVIRONMENT `{env}` is not one of production, staging or dev"
        ));
    }
    let flag = matches!(dev_flag.map(str::trim), Some("1"));
    let flag_present = dev_flag.is_some_and(|f| !matches!(f.trim(), "" | "0"));
    match (env, flag, flag_present) {
        ("dev", true, _) => Ok(true),
        ("dev", false, false) => Ok(false),
        ("dev", false, true) => Err("DEV_MODE must be 1 or unset".into()),
        (_, _, true) => Err(format!("DEV_MODE is set while ENVIRONMENT is `{env}`")),
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_needs_both_the_environment_and_the_flag() {
        assert_eq!(dev_mode(Some("dev"), Some("1")), Ok(true));
        assert_eq!(
            dev_mode(Some("dev"), None),
            Ok(false),
            "dev without the flag is not dev"
        );
        assert_eq!(dev_mode(Some("dev"), Some("0")), Ok(false));
        assert_eq!(dev_mode(Some("production"), None), Ok(false));
        assert_eq!(dev_mode(Some("staging"), Some("")), Ok(false));
    }

    #[test]
    fn unknown_or_missing_environment_fails_closed() {
        for bad in [
            None,
            Some(""),
            Some("  "),
            Some("prod"),
            Some("Dev"),
            Some("test"),
        ] {
            assert!(dev_mode(bad, Some("1")).is_err(), "{bad:?}");
            assert!(dev_mode(bad, None).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_flag_outside_dev_is_an_error_not_dev_behaviour() {
        assert!(dev_mode(Some("production"), Some("1")).is_err());
        assert!(dev_mode(Some("staging"), Some("true")).is_err());
        assert!(
            dev_mode(Some("dev"), Some("true")).is_err(),
            "only 1 turns it on"
        );
    }
}
