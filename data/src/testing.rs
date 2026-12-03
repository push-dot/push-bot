use exact_runner::Store;

pub use crate::terms::documents;

pub const GRANTS: &str = "secret.keep session\nsecret.keep invite\nsecret.keep push-token";

pub fn store(kept: &[(&str, &str)]) -> Store {
    Store::new(GRANTS, kept.iter().map(|(name, value)| (name.to_string(), value.as_bytes().to_vec())))
}

#[test]
fn a_fake_store_keeps_what_it_was_given_and_refuses_ungranted_names() {
    let mut s = store(&[("session", "{}")]);
    assert_eq!(s.get("session"), Some("{}"));
    assert!(s.set("invite", "abc").is_ok());
    assert_eq!(s.get("invite"), Some("abc"));
    assert!(s.set("elsewhere", "x").is_err());
}
