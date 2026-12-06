//! Agents error codes (ADR-020). These come back as MCP tool errors
//! (`isError: true`); JSON-RPC protocol errors use the standard numeric codes.

snapfzz_shared_core::errors! {
    UNKNOWN_RESOURCE = "agents.unknown_resource", NotFound, retryable: false, since: "0.1.0",
        title: "No such resource",
        description: "The `resource` is not one of the live resources, such as `evm.tx`.",
        fix: "Call list_resources (with a `query`) to find the resource name.";
    UNKNOWN_ACTION = "agents.unknown_action", NotFound, retryable: false, since: "0.1.0",
        title: "No such action",
        description: "The resource exists but has no action with this name.",
        fix: "Call list_resource_actions for the resource and use one of its action names.";
    UNKNOWN_VERSION = "agents.unknown_version", NotFound, retryable: false, since: "0.1.0",
        title: "No such version",
        description: "The action has no live version with this major number.",
        fix: "Leave `version` out for the default, or use one of the majors listed by list_resource_actions.";
    INVALID_ARGUMENTS = "agents.invalid_arguments", InvalidInput, retryable: false, since: "0.1.0",
        title: "Tool arguments are not valid",
        description: "A tool argument is missing or has the wrong type. The `field` property names it.",
        fix: "Send the arguments listed in the tool's input schema. Failed calls cost no credits.";
    UNKNOWN_URI = "agents.unknown_uri", NotFound, retryable: false, since: "0.1.0",
        title: "No resource at this URI",
        description: "`resources/read` or `skills/get` named a URI this server does not serve. Comes back as a JSON-RPC error with this object in `data.error`.",
        fix: "Call resources/list (or skills/list) and use one of the listed URIs, such as `snapfzz://catalog`.";
    INVALID_CURSOR = "agents.invalid_cursor", InvalidInput, retryable: false, since: "0.1.0",
        title: "Pagination cursor is not valid",
        description: "The `cursor` of a list request is not one this server returned. Comes back as a JSON-RPC error with this object in `data.error`.",
        fix: "Send the `nextCursor` of the previous page unchanged, or leave `cursor` out to start again.";
}
