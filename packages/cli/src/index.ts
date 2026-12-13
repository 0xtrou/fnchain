// @fnchain/cli as a library: run the CLI in-process, or reuse its client and command registry.
// Subpaths: @fnchain/cli/auth, /builder, /approvals, /tui.
export { run, type Deps } from "./main";
export { registry } from "./registry";
export { Api, type CallOptions, type Reply } from "./http";
export { origins, profile, type Origins, CLIENT_ID, SCOPES } from "./config";
export { CliError, EXIT, type ExitCode } from "./errors";
export { VERSION } from "./version";
