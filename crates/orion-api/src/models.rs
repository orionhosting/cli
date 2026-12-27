use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub discord_id: String,
    pub credits: i64,
    pub referral_code: String,
    pub referral_usage: i64,
    pub referral_gains: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliTelemetry {
    pub ver: String,
    pub nodever: String,
    pub os: String,
    pub ci: bool,
    pub cmd: String,
    pub opts: Vec<String>,
}
