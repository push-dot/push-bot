use super::profile::{profiles_value, ProfileList};
use crate::app::flow::Reply;
use crate::app::kit::{json as reply, world};
use crate::shapes::ContractValue;
use serde_json::json;

fn ok(body: serde_json::Value) -> super::Fetched {
    Ok(Some(body))
}

fn profile() -> serde_json::Value {
    json!({
        "displayName": "김푸시",
        "headline": "백엔드 개발자",
        "tenureYears": 3,
        "careers": [{"company": "푸시", "role": "개발자", "startedOn": "2020-03-01", "endedOn": null}]
    })
}

fn materials() -> serde_json::Value {
    json!({
        "sections": [{
            "section": "doc",
            "items": [
                {"kind": "document", "id": "doc-resume", "title": "이력서 v3"},
                {"kind": "file", "id": "file-1", "title": "포트폴리오.pdf"},
                {"kind": "document", "id": "doc-intro", "title": "경력 소개"},
                {"kind": "document", "id": "doc-plain", "title": "기본 이력서"}
            ]
        }]
    })
}

fn applications() -> Vec<serde_json::Value> {
    vec![
        json!({ "id": "app-toss", "company": "토스", "title": "서버 개발자" }),
        json!({ "id": "app-carrot", "company": "당근", "title": "백엔드 엔지니어" }),
        json!({ "id": "app-musinsa", "company": "무신사", "title": "플랫폼 개발자" }),
    ]
}

fn heads() -> Vec<super::Fetched> {
    vec![
        ok(json!({ "id": "doc-resume", "applicationId": "app-toss" })),
        ok(json!({ "id": "doc-intro", "applicationId": "app-carrot", "applicationIds": ["app-musinsa"] })),
        ok(json!({ "id": "doc-plain", "applicationId": null })),
    ]
}

fn cards(value: exact_runner::Value) -> crate::shapes::MyProfileList {
    crate::shapes::MyProfileList::from_value(&value).expect("list")
}

#[test]
fn a_document_card_names_the_application_it_was_made_for() {
    let value = profiles_value("ko", ok(profile()), Some(&materials()), &heads(), &applications()).expect("cards");
    let list = cards(value);
    let roles: Vec<&str> = list.items.iter().map(|card| card.role.as_str()).collect();
    assert_eq!(roles, ["개발자", "토스 · 서버 개발자", "당근 · 백엔드 엔지니어 외 1곳", "지원한 곳이 없어요"]);
    assert_eq!(list.items[0].detail, "3년차");
    let mut unsaved = profile();
    unsaved.as_object_mut().expect("profile").remove("tenureYears");
    let bare = cards(profiles_value("ko", ok(unsaved), Some(&materials()), &heads(), &applications()).expect("cards"));
    assert_eq!(bare.items[0].detail, "");
    assert_eq!(
        list.items.iter().map(|card| card.id.as_str()).collect::<Vec<_>>(),
        ["base", "doc-resume", "doc-intro", "doc-plain"]
    );
}

#[test]
fn a_company_or_a_title_alone_is_still_the_target_and_a_blank_application_is_not() {
    let materials = json!({
        "sections": [{ "section": "doc", "items": [
            {"kind": "document", "id": "doc-co", "title": "회사만"},
            {"kind": "document", "id": "doc-job", "title": "공고만"},
            {"kind": "document", "id": "doc-blank", "title": "빈 지원"}
        ]}]
    });
    let heads = vec![
        ok(json!({ "applicationId": "a1" })),
        ok(json!({ "applicationId": "a2" })),
        ok(json!({ "applicationId": "a3" })),
    ];
    let applications = vec![
        json!({ "id": "a1", "company": "토스", "title": "" }),
        json!({ "id": "a2", "company": "", "title": "서버 개발자" }),
        json!({ "id": "a3", "company": "  ", "title": "" }),
    ];
    let list = cards(profiles_value("ko", ok(profile()), Some(&materials), &heads, &applications).expect("cards"));
    let roles: Vec<&str> = list.items.iter().skip(1).map(|card| card.role.as_str()).collect();
    assert_eq!(roles, ["토스", "서버 개발자", "지원한 곳이 없어요"]);
}

#[test]
fn a_materials_failure_still_keeps_the_base_profile() {
    let value = profiles_value("ko", ok(profile()), None, &[], &[]).expect("base card");
    let list = cards(value);
    assert_eq!(list.items.len(), 1);
    assert_eq!(list.items[0].id, "base");
}

#[test]
fn the_list_reads_each_document_and_any_application_missing_from_the_first_page() {
    let mut w = world(|_, path, _| {
        let body = match path.split('?').next().unwrap_or(path) {
            "/me/profile" => profile(),
            "/materials" => materials(),
            "/applications" => json!([{ "id": "app-toss", "company": "토스", "title": "서버 개발자" }]),
            "/documents/doc-resume" => json!({ "id": "doc-resume", "title": "이력서 v3", "applicationId": "app-toss" }),
            "/documents/doc-intro" => json!({ "id": "doc-intro", "applicationId": "app-carrot" }),
            "/documents/doc-plain" => json!({ "id": "doc-plain", "applicationId": null }),
            "/applications/app-carrot" => json!({ "id": "app-carrot", "company": "당근", "title": "백엔드 엔지니어" }),
            _ => json!(null),
        };
        reply(200, json!({ "data": body }))
    });
    let Reply::Answer(Ok(value)) = w.run(ProfileList::new()) else {
        panic!("answer")
    };
    let list = cards(value);
    assert_eq!(list.items[1].role, "토스 · 서버 개발자");
    assert_eq!(list.items[2].role, "당근 · 백엔드 엔지니어");
    assert_eq!(list.items[3].role, "지원한 곳이 없어요");
    let paths = w.paths();
    assert!(paths.iter().any(|path| path.contains("/documents/doc-resume")));
    assert!(paths.iter().any(|path| path.contains("/applications/app-carrot")));
    assert!(!paths.iter().any(|path| path.contains("/applications/app-toss")));
}

fn batched(head_application: &'static str) -> Vec<usize> {
    let mut w = world(move |_, path, _| {
        let body = match path.split('?').next().unwrap_or(path) {
            "/me/profile" => profile(),
            "/materials" => json!({ "sections": [{ "items": [{"kind": "document", "id": "d1", "title": "문서", "applicationId": "a1"}] }] }),
            "/applications" => json!([]),
            "/documents/d1" => json!({ "id": "d1", "applicationId": head_application }),
            "/applications/a1" => json!({ "id": "a1", "company": "토스", "title": "서버 개발자" }),
            "/applications/a2" => json!({ "id": "a2", "company": "당근", "title": "백엔드 엔지니어" }),
            _ => json!(null),
        };
        reply(200, json!({ "data": body }))
    });
    let mut sizes: Vec<usize> = vec![];
    let mut open = 0;
    w.hold = Box::new(move |call| call >= open);
    let id = w.spawn(ProfileList::new());
    w.settle();
    while !w.done.contains_key(&id) {
        sizes.push(w.calls.len() - open);
        open = w.calls.len();
        w.hold = Box::new(move |call| call >= open);
        w.settle();
    }
    sizes
}

#[test]
fn an_application_the_list_names_is_read_with_the_documents() {
    assert_eq!(batched("a1"), [3, 2]);
}

#[test]
fn only_an_application_a_document_names_first_takes_a_third_batch() {
    assert_eq!(batched("a2"), [3, 2, 1]);
}
