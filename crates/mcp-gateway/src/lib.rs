//! Studio side of the MCP integration: client registry, handoff task store, and the IPC service
//! that `acs-mcp` bridges connect to.
mod contracts;
mod registry;
mod server;
mod store;

pub use contracts::Contracts;
pub use registry::ClientRegistry;
pub use server::{Gateway, GatewayConfig, ProjectEntry};
pub use store::{HandoffError, HandoffStore};
