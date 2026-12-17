use crate::app::flow::{api, Next};
use crate::app::steps::Fetch;
use crate::shared::infra::http::Method;

pub const CALLBACK: &str = "push://integrations/github/callback";
pub const STATUS_PATH: &str = "integrations/github";
pub const INSTALL_PATH: &str = "integrations/github/install";
pub const AUTHORIZE_PATH: &str = "integrations/github/authorize";
pub const REPOS_PATH: &str = "integrations/github/repos";

pub fn get_status() -> Fetch {
    Fetch::new(Method::Get, STATUS_PATH)
}

pub fn delete_status() -> Fetch {
    Fetch::new(Method::Delete, STATUS_PATH)
}

pub fn post_install() -> Next {
    api(Method::Post, INSTALL_PATH, None)
}

pub fn post_authorize() -> Next {
    api(Method::Post, AUTHORIZE_PATH, None)
}

pub fn get_repos() -> Fetch {
    Fetch::new(Method::Get, REPOS_PATH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_endpoints_are_the_contract_paths() {
        assert_eq!(STATUS_PATH, "integrations/github");
        assert_eq!(INSTALL_PATH, "integrations/github/install");
        assert_eq!(AUTHORIZE_PATH, "integrations/github/authorize");
        assert_eq!(REPOS_PATH, "integrations/github/repos");
    }
}
