use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct Object<T> {
    pub object: String,
    pub attributes: T,
}

#[derive(Debug, Clone, Deserialize)]
pub struct List<T> {
    pub data: Vec<Object<T>>,
    #[serde(default)]
    pub meta: Option<ListMeta>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GenericList<T> {
    pub data: Vec<Object<T>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListMeta {
    pub pagination: Pagination,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pagination {
    pub total: u64,
    #[serde(default)]
    pub total_pages: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClientUser {
    pub username: String,
    pub email: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClientServer {
    pub identifier: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub node: String,
    pub limits: ServerLimits,
    #[serde(default)]
    pub relationships: Option<ServerRelationships>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerLimits {
    pub memory: u64,
    pub disk: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ServerRelationships {
    #[serde(default)]
    pub allocations: Option<GenericList<Allocation>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Allocation {
    #[serde(default)]
    pub ip_alias: Option<String>,
    pub port: u16,
}

impl ClientServer {
    pub fn first_allocation(&self) -> Option<&Allocation> {
        self.relationships.as_ref()?.allocations.as_ref()?.data.first().map(|o| &o.attributes)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResourceStats {
    pub current_state: ServerState,
    pub is_suspended: bool,
    pub resources: Resources,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Resources {
    pub memory_bytes: u64,
    pub cpu_absolute: f64,
    pub disk_bytes: u64,
    pub uptime: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WebSocketToken {
    pub token: String,
    pub socket: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct WebSocketTokenResponse {
    pub data: WebSocketToken,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FileObject {
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignedUrl {
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PowerAction {
    Start,
    Stop,
    Restart,
    Kill,
}

impl PowerAction {
    pub fn as_str(self) -> &'static str {
        match self {
            PowerAction::Start => "start",
            PowerAction::Stop => "stop",
            PowerAction::Restart => "restart",
            PowerAction::Kill => "kill",
        }
    }
}

impl fmt::Display for PowerAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatsEventData {
    pub state: ServerState,
    pub memory_bytes: u64,
    pub memory_limit_bytes: u64,
    pub cpu_absolute: f64,
    pub disk_bytes: u64,
    pub network: NetworkStats,
    pub uptime: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NetworkStats {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum ServerState {
    Offline,
    Starting,
    Running,
    Stopping,
    Installing,
    Other(String),
}

impl ServerState {
    pub fn as_str(&self) -> &str {
        match self {
            ServerState::Offline => "offline",
            ServerState::Starting => "starting",
            ServerState::Running => "running",
            ServerState::Stopping => "stopping",
            ServerState::Installing => "installing",
            ServerState::Other(state) => state,
        }
    }
}

impl From<String> for ServerState {
    fn from(state: String) -> Self {
        match state.as_str() {
            "offline" => ServerState::Offline,
            "starting" => ServerState::Starting,
            "running" => ServerState::Running,
            "stopping" => ServerState::Stopping,
            "installing" => ServerState::Installing,
            _ => ServerState::Other(state),
        }
    }
}

impl fmt::Display for ServerState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Allocation {
    pub fn urls(&self) -> Vec<String> {
        let port = self.port;
        self.ip_alias
            .iter()
            .filter(|host| !host.is_empty())
            .flat_map(|host| [format!("https://{port}.{host}"), format!("http://{host}:{port}")])
            .collect()
    }
}
