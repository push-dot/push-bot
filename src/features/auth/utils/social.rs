use exact_data::crypto::{base64url, digest, Sha};

use crate::shared::utils::catalog::catalog_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Google,
    Github,
    Apple,
}

impl Provider {
    pub fn from_name(name: &str) -> Option<Provider> {
        match name {
            "google" => Some(Provider::Google),
            "github" => Some(Provider::Github),
            "apple" => Some(Provider::Apple),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Provider::Google => "google",
            Provider::Github => "github",
            Provider::Apple => "apple",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Provider::Google => "Google",
            Provider::Github => "GitHub",
            Provider::Apple => "Apple",
        }
    }
}

#[cfg(test)]
pub fn login_failed(provider: Provider) -> String {
    login_failed_in("ko", provider)
}

pub fn login_failed_in(language: &str, provider: Provider) -> String {
    catalog_text(language, "auth.loginFailed", &[("provider", provider.label())])
}

pub fn pkce_challenge(verifier: &str) -> String {
    base64url(&digest(Sha::Sha256, verifier.as_bytes()))
}

pub fn sha256_hex(text: &str) -> String {
    digest(Sha::Sha256, text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn callback_code(callback: &str) -> Option<String> {
    url::Url::parse(callback)
        .ok()?
        .query_pairs()
        .find(|(name, _)| name == "code")
        .map(|(_, code)| code.into_owned())
        .filter(|code| !code.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn providers_read_their_route_name_and_show_fo_mobiles_labels() {
        assert_eq!(Provider::from_name("github").map(Provider::label), Some("GitHub"));
        assert_eq!(Provider::from_name("google").map(Provider::name), Some("google"));
        assert_eq!(Provider::from_name("kakao"), None);
        assert_eq!(login_failed(Provider::Apple), "Apple 로그인에 실패했어요");
    }

    #[test]
    fn the_challenge_is_the_unpadded_base64url_s256_of_the_verifier() {
        assert_eq!(pkce_challenge("abc"), "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0");
    }

    #[test]
    fn the_challenge_matches_the_rfc_7636_appendix_b_vector() {
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn the_hashed_nonce_is_lower_hex_sha256_as_push_be_checks_it() {
        assert_eq!(sha256_hex("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn the_code_is_read_from_the_callback_and_an_error_callback_has_none() {
        assert_eq!(callback_code("push://auth/callback?code=c%2B1&state=s").as_deref(), Some("c+1"));
        assert_eq!(callback_code("push://auth/callback?error=EMPLOYER_WORKSPACE_REQUIRED&state=s"), None);
        assert_eq!(callback_code("push://auth/callback?code=&state=s"), None);
    }
}
