use std::fs;
use std::path::PathBuf;

use pb_xtask::sync_tokens::{forma_body, load_tokens, styles_body};
use pb_xtask::upstream::with_icons;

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

#[test]
fn the_token_sync_keeps_the_icons_added_by_hand() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let written = with_icons(&root, fixture("app.forma.expected"));
    let (tokens, icons) = written.split_once("\nicons\n").unwrap();
    assert_eq!(tokens, fixture("app.forma.expected"));
    assert!(icons.contains("  icon.menu = icon(sf \"equal\", svg \"icons/menu.svg\")\n"));
    assert!(icons.contains("  icon.my = icon(svg \"icons/my.svg\")\n"));
    let missing = PathBuf::from("no-such-folder");
    assert_eq!(with_icons(&missing, "theme\n".into()), "theme\n");
}
