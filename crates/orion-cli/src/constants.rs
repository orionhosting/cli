pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BIN_NAME: &str = "orion";

pub const DOCS_URL: &str = "https://docs.orionhost.xyz";
pub const GITHUB_REPO: &str = "orionhosting/cli";
pub const NPM_PACKAGE: &str = "@orionhosting/cli";

pub fn user_agent() -> String {
    format!("orion-cli/{VERSION}")
}
