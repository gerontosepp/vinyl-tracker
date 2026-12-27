pub mod client;
pub mod models;
pub mod server;
pub mod tls;

pub use client::VinylApiClient;
pub use server::{SERVER_NAME, SERVER_VERSION, VinylMcpServer};

use std::sync::Arc;

/// Authenticated user context injected into HTTP MCP requests by the backend middleware.
///
/// Tool handlers resolve the per-user API client from this context; the stdio transport
/// keeps using the statically configured client from the binary's environment.
#[derive(Clone)]
pub struct McpRequestContext {
    pub user_id: i64,
    pub username: String,
    pub client: Arc<VinylApiClient>,
}
