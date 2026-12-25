use exact_runner::Request;
use serde_json::json;

use crate::app::flow::{Need, Next};
use crate::app::steps::Fetch;
use crate::app::world::BASE;
use crate::features::{bots::api as bots, chat, code::api as code, github::api as github, materials, my, vault};
use crate::shared::infra::http::Method;

const SERVER_PATHS: &str = include_str!("server_paths.txt");

fn serves(method: &str, path: &str) -> bool {
    let asked: Vec<&str> = path.split('/').collect();
    SERVER_PATHS.lines().filter_map(|line| line.split_once(' ')).any(|(served, pattern)| {
        let parts: Vec<&str> = pattern.split('/').collect();
        served == method && parts.len() == asked.len() && parts.iter().zip(&asked).all(|(part, asked)| part.starts_with('{') || part == asked)
    })
}

pub fn assert_served(request: &Request) {
    let Some(rest) = request.url.strip_prefix(BASE) else { return };
    let path = format!("/api/v1{}", rest.split('?').next().unwrap_or_default());
    assert!(serves(&request.method, &path), "the server has no {} {path}", request.method);
}

#[test]
fn a_name_in_braces_matches_one_segment_and_nothing_else_does() {
    assert!(serves("GET", "/api/v1/applications/a1"));
    assert!(!serves("GET", "/api/v1/applications/a1/b2/c3"));
    assert!(!serves("GET", "/api/v1/applicatons/a1"));
    assert!(!serves("PUT", "/api/v1/applications/a1"));
}

fn of_next(next: Next) -> (Method, String) {
    match next {
        Next::Need(need) => of_need(need),
        _ => panic!("not a call"),
    }
}

fn of_need(need: Need) -> (Method, String) {
    match need {
        Need::Api(method, path, _) => (method, path),
        _ => panic!("not a call"),
    }
}

#[test]
fn every_call_no_other_test_sends_is_one_the_server_has() {
    let fetches: [Fetch; 28] = [
        github::get_status(),
        github::delete_status(),
        github::get_repos(),
        my::get_notion_integration(),
        my::delete_notion_page("p1"),
        my::delete_google(),
        my::get_drive_integration(),
        vault::get_secrets(),
        vault::delete_secret("s1"),
        vault::get_sites(),
        vault::delete_site("jobs.example"),
        bots::search_bots("q"),
        bots::post_bot_read("b1"),
        bots::post_suggestion_action("s1", "done"),
        bots::post_suggestion_action("s1", "dismiss"),
        materials::get_career_evidence(),
        materials::get_career_evidence_item("c1"),
        materials::post_career_evidence(json!({})),
        materials::archive_career_evidence("c1", 1.0),
        materials::post_document_share("d1"),
        code::get_plugins(),
        code::get_files("s1", "q"),
        code::post_plugin_action("p1", "install"),
        code::post_plugin_action("p1", "enable"),
        code::post_plugin_action("p1", "disable"),
        code::post_plugin_action("p1", "uninstall"),
        chat::need_fetch("follows"),
        chat::report_message("m1", "b1", "OTHER", ""),
    ];
    let needs = [
        of_need(code::upload_need("b", "a.txt", "text/plain", b"a")),
        of_next(code::approve_need("s1")),
        of_next(code::discard_need("s1")),
        of_next(code::action_approve_need("s1", "a1")),
        of_next(code::action_discard_need("s1", "a1")),
        of_next(chat::post_operation_input("o1")),
    ];
    for (method, path) in fetches.into_iter().map(Fetch::call).chain(needs) {
        let mut request = Request::get(&format!("{BASE}/{}", path.trim_start_matches('/')));
        request.method = method.as_str().into();
        assert_served(&request);
    }
}
