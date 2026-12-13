# Security policy

## Reporting a vulnerability

Report security problems privately through GitHub's private vulnerability reporting: open the repository's **Security** tab and choose **Report a vulnerability** (a GitHub security advisory). Please don't open a public issue, pull request or discussion for a vulnerability.

Include what you found, how to reproduce it, the affected files or endpoints, and the impact you expect. A minimal proof of concept helps.

Fnchain is source-only and maintained on a best-effort basis: there is no bug bounty and no guaranteed response time. Reports are read, and fixes are published in the repository and noted in the advisory.

## Scope

In scope: the code in this repository, such as the Workers, the gateway's authentication and metering, the engine host's request signing, the web app's session and OAuth handling, and the CLI's credential storage.

Out of scope: deployments run by other people. Each operator runs Fnchain on their own Cloudflare account and is responsible for their configuration, secrets and hosts. Report a problem in someone's deployment to its operator.

## Principles the code keeps

- Fnchain never accepts, generates, stores or logs private keys, seeds or mnemonics; APIs that build transactions return them unsigned ([ADR-006](governance/adrs/ADR-006-non-custodial-no-private-keys.md)).
- Secrets live in Cloudflare Worker secrets and the operator's gitignored `.deploy/secrets.json`, never in the repository or the deploy config.
