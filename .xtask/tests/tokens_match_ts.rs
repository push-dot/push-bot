use std::fs;
use std::path::PathBuf;

use pb_xtask::sync_tokens::{forma_body, load_tokens, styles_body};

fn fixture(name: &str) -> String {
    fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/tokens")
            .join(name),
    )
    .unwrap()
}

#[test]
fn the_forma_and_the_styles_are_what_the_typescript_sync_wrote() {
    let tokens = load_tokens(&fixture("design_tokens.ts.txt")).unwrap();
    assert_eq!(
        forma_body(
            &tokens,
            &fixture("mobile_tokens.ts.txt"),
            &fixture("chat_constants.ts.txt"),
            &fixture("mobile_constants.ts.txt")
        ),
        fixture("app.forma.expected")
    );
    assert_eq!(
        styles_body(&tokens, &fixture("chat_constants.ts.txt")),
        fixture("tokens.contract.expected")
    );
}
