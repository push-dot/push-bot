use exact_runner::Request;

use crate::app::world::BASE;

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
