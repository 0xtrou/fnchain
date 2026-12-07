//! Agents: the MCP server's logic (ADR-022), with read-only resources and one
//! skill for mcpfs and other resource-aware clients (ADR-034). Pure: the Worker only does HTTP,
//! authentication and the gateway call.
//!
//! The four tools read `packages/docs/generated/mcp.json` (compiled in), so the
//! server depends on no domain crate and `docs:check` keeps it equal to the code.

pub mod data;
pub mod errors;
pub mod pages;
pub mod resources;
pub mod rpc;
pub mod search;
pub mod skills;
pub mod tools;

pub use data::McpData;
pub use rpc::{Step, dispatch};
pub use tools::{GatewayReply, InvokePlan};
