use crate::features::materials::*;
use crate::shared::api::contract::{
    BotColor, BotKind, BotRef, LinkKind, Material, MaterialCounts, MaterialDetail, MaterialKind, MaterialSection, MaterialsPage, MaterialsSectionPage, Origin,
};
use crate::shared::utils::text::keep_hangul_words;
use crate::shared::utils::time::{Local, Zone};

#[test]
fn only_a_pending_evidence_needs_review() {
    assert_eq!(status_label("ko", "PENDING"), "확인 필요");
    assert!(needs_review("PENDING"));
    for status in ["USER_PROVIDED", "VERIFIED", "REJECTED"] {
        assert_eq!(status_label("ko", status), "");
        assert!(!needs_review(status));
    }
}

const KST: Zone = Zone::new(540);

fn now() -> Local {
    KST.parse("2026-11-09T15:00").unwrap()
}

fn iso(m: u32, d: u32) -> String {
    format!("2026-{m:02}-{d:02}T15:00")
}

fn moapay() -> BotRef {
    BotRef {
        id: "b1".into(),
        kind: BotKind::Company,
        display_name: "모아페이".into(),
        color: Some(BotColor::Teal),
    }
}

fn file() -> Material {
    Material::File {
        id: "f1".into(),
        title: "서준_이력서.pdf".into(),
        mime_type: "application/pdf".into(),
        size: 312_000.0,
        page_count: Some(2.0),
        origin: Origin::Ai,
        created_by: Some(moapay()),
        updated_at: iso(11, 2),
        original_removed_reason: None,
    }
}

fn doc() -> Material {
    Material::Document {
        id: "d1".into(),
        title: "기본 이력서".into(),
        doc_kind: "RESUME".into(),
        origin: Origin::Upload,
        created_by: None,
        updated_at: iso(7, 15),
        base_document_id: None,
        posting_title: None,
    }
}

fn copy(id: &str, base: &str, posting_title: &str) -> Material {
    Material::Document {
        id: id.into(),
        title: "기본 이력서".into(),
        doc_kind: "RESUME".into(),
        origin: Origin::Upload,
        created_by: None,
        updated_at: iso(7, 16),
        base_document_id: Some(base.into()),
        posting_title: Some(posting_title.into()),
    }
}

fn posting(deadline: Option<&str>) -> Material {
    Material::Posting {
        id: "p1".into(),
        title: "서버 개발자".into(),
        company: "도토리".into(),
        deadline: deadline.map(str::to_string),
        closed: false,
        career_min: Some(3.0),
        career_max: None,
        employment_type: Some("full_time".into()),
        location: Some("서울".into()),
        bookmarked_at: iso(10, 30),
    }
}

fn link(url: &str, host: &str, link_kind: LinkKind) -> Material {
    Material::Link {
        id: "l1".into(),
        title: "x".into(),
        url: url.into(),
        host: host.into(),
        link_kind,
        added_at: iso(10, 3),
        last_checked_at: None,
        last_check_ok: None,
    }
}

fn page(items: Vec<Vec<Material>>) -> MaterialsPage {
    let mut items = items.into_iter();
    MaterialsPage {
        counts: MaterialCounts {
            doc: 3.0,
            bookmark: 1.0,
            link: 1.0,
        },
        sections: [MaterialSection::Doc, MaterialSection::Bookmark, MaterialSection::Link]
            .into_iter()
            .map(|section| MaterialsSectionPage {
                section,
                items: items.next().unwrap_or_default(),
                next_cursor: None,
            })
            .collect(),
    }
}

const ALL: MaterialTab = MaterialTab::All;

fn sub(view: &MaterialsView, row: usize) -> &str {
    &view.rows[row].sub
}

#[test]
fn rows_are_section_headers_followed_by_their_materials_with_fo_mobile_copy() {
    let p = page(vec![
        vec![file(), doc()],
        vec![posting(Some("2026-11-12"))],
        vec![link("https://github.com/seojun-kim", "github.com", LinkKind::Github)],
    ]);
    let view = materials_view("ko", &p, ALL, "", &now());
    assert_eq!(view.state, ListState::List);
    let rows: Vec<(RowType, &str, &str, f64)> = view.rows.iter().map(|r| (r.row_type, r.title.as_str(), r.sub.as_str(), r.count)).collect();
    use RowType::{Material as M, Section as S};
    assert_eq!(
        rows,
        [
            (S, "서류", "", 3.0),
            (M, "서준_이력서", "11월 2일 · 모아페이 Bot이 만듦", 0.0),
            (M, "기본 이력서", "이력서 · 7월 15일", 0.0),
            (S, "북마크", "", 1.0),
            (M, "도토리 · 서버 개발자", "공고 · 마감 11월 12일(D-3) · 북마크 10월 30일", 0.0),
            (S, "링크", "", 1.0),
            (M, "github.com/seojun-kim", "링크 · GitHub · 10월 3일 추가", 0.0),
        ]
    );
    assert_eq!(view.rows[1].key, "file:f1");
    assert_eq!(view.rows[0].key, "doc");
}

#[test]
fn posting_copies_sit_under_their_base_with_the_posting_label() {
    let p = page(vec![
        vec![doc(), copy("d2", "d1", "토스 · 백엔드 엔지니어"), copy("d3", "d1", "당근 · 백엔드 엔지니어")],
        vec![],
        vec![],
    ]);
    let view = materials_view("ko", &p, ALL, "", &now());
    let rows: Vec<(RowType, &str, &str)> = view.rows.iter().map(|r| (r.row_type, r.title.as_str(), r.sub.as_str())).collect();
    use RowType::{Copy, Material as M, Section as S};
    assert_eq!(
        rows,
        [
            (S, "서류", ""),
            (M, "기본 이력서", "이력서 · 7월 15일"),
            (Copy, "기본 이력서", "토스 · 백엔드 엔지니어 공고용"),
            (Copy, "기본 이력서", "당근 · 백엔드 엔지니어 공고용"),
        ]
    );
    assert_eq!(view.rows[2].key, "document:d2");
    assert_eq!(view.rows[2].id, "d2");
    assert_eq!(view.rows[3].id, "d3");
}

#[test]
fn a_copy_sub_line_is_the_posting_alone_with_or_without_a_company() {
    let with_company = materials_view(
        "ko",
        &page(vec![vec![doc(), copy("d2", "d1", "토스 · 백엔드 엔지니어")], vec![], vec![]]),
        ALL,
        "",
        &now(),
    );
    assert_eq!(with_company.rows[2].sub, "토스 · 백엔드 엔지니어 공고용");
    let without_company = materials_view(
        "ko",
        &page(vec![vec![doc(), copy("d2", "d1", "백엔드 엔지니어")], vec![], vec![]]),
        ALL,
        "",
        &now(),
    );
    assert_eq!(without_company.rows[2].sub, "백엔드 엔지니어 공고용");
}

#[test]
fn copies_follow_their_base_even_when_the_server_lists_them_first() {
    let p = page(vec![vec![copy("d2", "d1", "Backend"), doc()], vec![], vec![]]);
    let view = materials_view("ko", &p, ALL, "", &now());
    let ids: Vec<&str> = view.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["", "d1", "d2"]);
}

#[test]
fn a_copy_without_its_base_is_a_top_level_row_with_the_posting_label() {
    let p = page(vec![vec![copy("d2", "gone", "Backend")], vec![], vec![]]);
    let view = materials_view("ko", &p, ALL, "", &now());
    let rows: Vec<(RowType, &str, &str)> = view.rows.iter().map(|r| (r.row_type, r.title.as_str(), r.sub.as_str())).collect();
    assert_eq!(rows, [(RowType::Section, "서류", ""), (RowType::Material, "기본 이력서", "Backend 공고용"),]);
}

#[test]
fn a_document_without_copies_keeps_one_row_and_a_copy_without_a_posting_title_has_no_label() {
    let view = materials_view("ko", &page(vec![vec![doc()], vec![], vec![]]), ALL, "", &now());
    assert_eq!(view.rows.len(), 2);
    assert_eq!(
        (view.rows[1].row_type, view.rows[1].title.as_str(), view.rows[1].sub.as_str()),
        (RowType::Material, "기본 이력서", "이력서 · 7월 15일")
    );
    let p = page(vec![vec![doc(), copy("d2", "d1", "")], vec![], vec![]]);
    let view = materials_view("ko", &p, ALL, "", &now());
    assert_eq!(view.rows[2].sub, "이력서 · 7월 16일");
}

#[test]
fn an_english_file_row_has_no_hangul() {
    let material = Material::File {
        id: "f-en".into(),
        title: "Resume.pdf".into(),
        mime_type: "application/pdf".into(),
        size: 312_000.0,
        page_count: Some(2.0),
        origin: Origin::Ai,
        created_by: Some(BotRef {
            id: "b1".into(),
            kind: BotKind::Company,
            display_name: "Moapay".into(),
            color: Some(BotColor::Teal),
        }),
        updated_at: iso(11, 2),
        original_removed_reason: None,
    };
    let view = materials_view("en", &page(vec![vec![material]]), ALL, "", &now());
    let row = &view.rows[1];
    assert_eq!(row.sub, "11/2 · Made by Moapay Bot");
    assert!(row.title.chars().all(|c| !('가'..='힣').contains(&c)));
    assert!(row.sub.chars().all(|c| !('가'..='힣').contains(&c)));
}

#[test]
fn a_row_carries_its_delete_question_and_confirmation() {
    let view = materials_view("ko", &page(vec![vec![file()]]), ALL, "", &now());
    assert_eq!(
        (view.rows[1].ask_title.as_str(), view.rows[1].done.as_str()),
        ("‘서준_이력서’를 삭제할까요?", "서류를 삭제했어요")
    );
}

#[test]
fn a_posting_without_a_deadline_is_always_open_a_far_deadline_has_no_countdown() {
    let open = materials_view("ko", &page(vec![vec![], vec![posting(None)]]), ALL, "", &now());
    assert_eq!(sub(&open, 1), "공고 · 상시 채용 · 북마크 10월 30일");
    let far = materials_view("ko", &page(vec![vec![], vec![posting(Some("2026-12-20"))]]), ALL, "", &now());
    assert_eq!(sub(&far, 1), "공고 · 마감 12월 20일 · 북마크 10월 30일");
}

#[test]
fn an_english_deadline_counts_one_day_and_today() {
    let sub_of = |day: &str| {
        let view = materials_view("en", &page(vec![vec![], vec![posting(Some(day))]]), ALL, "", &now());
        sub(&view, 1).to_string()
    };
    assert_eq!(sub_of("2026-11-12"), "Posting · Due 11/12 (3 days left) · Bookmarked 10/30");
    assert_eq!(sub_of("2026-11-10"), "Posting · Due 11/10 (1 day left) · Bookmarked 10/30");
    assert_eq!(sub_of("2026-11-09"), "Posting · Due 11/9 (today) · Bookmarked 10/30");
    let fact_of = |language: &str, day: &str| {
        let view = detail_view(language, Some(&detail(posting(Some(day)))), MaterialKind::Posting, "p1", &now(), "", "");
        view.facts[0].value.clone()
    };
    assert_eq!(fact_of("en", "2026-11-12"), "11/12 (3 days left)");
    assert_eq!(fact_of("en", "2026-11-10"), "11/10 (1 day left)");
    assert_eq!(fact_of("en", "2026-11-09"), "11/9 (today)");
}

#[test]
fn a_korean_deadline_today_still_reads_d_0() {
    let view = materials_view("ko", &page(vec![vec![], vec![posting(Some("2026-11-09"))]]), ALL, "", &now());
    assert_eq!(sub(&view, 1), "공고 · 마감 11월 9일(D-0) · 북마크 10월 30일");
    let detail = detail_view("ko", Some(&detail(posting(Some("2026-11-09")))), MaterialKind::Posting, "p1", &now(), "", "");
    assert_eq!(detail.facts[0].value, "11월 9일 (D-0)");
}

#[test]
fn linkedin_hosts_get_their_own_label() {
    let p = page(vec![vec![], vec![], vec![link("https://linkedin.com/in/a", "linkedin.com", LinkKind::Job)]]);
    assert_eq!(sub(&materials_view("ko", &p, ALL, "", &now()), 1), "링크 · LinkedIn · 10월 3일 추가");
}

#[test]
fn empty_states_name_the_next_step_per_tab_a_search_shows_its_own_copy() {
    let link_tab = materials_view("ko", &page(vec![]), MaterialTab::Section(MaterialSection::Link), "", &now());
    assert_eq!(
        (link_tab.state, link_tab.title.as_str(), link_tab.action, link_tab.action_label.as_str()),
        (ListState::Empty, "저장한 링크가 없어요", AddAction::Link, "링크 추가")
    );
    let bookmark = materials_view("ko", &page(vec![]), MaterialTab::Section(MaterialSection::Bookmark), "", &now());
    assert_eq!((bookmark.action, bookmark.action_label.as_str()), (AddAction::Browse, "공고 둘러보기"));
    let search = materials_view("ko", &page(vec![]), ALL, " 토스 ", &now());
    assert_eq!(
        (search.state, search.title.as_str(), search.action_label.as_str()),
        (ListState::Empty, "‘토스’와 맞는 자료가 없어요", "")
    );
}

#[test]
fn search_empty_title_picks_gwa_or_wa_by_the_last_syllable() {
    assert_eq!(search_empty_title("ko", "이력서"), "‘이력서’와 맞는 자료가 없어요");
    assert_eq!(search_empty_title("ko", "공고"), "‘공고’와 맞는 자료가 없어요");
    assert_eq!(search_empty_title("ko", "북"), "‘북’과 맞는 자료가 없어요");
}

#[test]
fn delete_copy_picks_eul_or_reul_and_names_the_noun() {
    assert_eq!(
        delete_copy("ko", MaterialKind::File, "이력서 최종"),
        DeleteCopy {
            title: "‘이력서 최종’을 삭제할까요?".into(),
            body: "30일 뒤 완전히 지워져요.".into(),
            done: "서류를 삭제했어요".into(),
            failed: "서류를 삭제하지 못했어요".into(),
        }
    );
    assert_eq!(delete_copy("ko", MaterialKind::Link, "github.com").title, "‘github.com’를 삭제할까요?");
    assert_eq!(delete_copy("ko", MaterialKind::Posting, "도토리").done, "북마크를 삭제했어요");
}

fn detail(m: Material) -> MaterialDetail {
    MaterialDetail {
        material: m,
        used_by: vec![moapay()],
    }
}

fn fact(label: &str, value: &str) -> Fact {
    Fact {
        label: label.into(),
        value: value.into(),
    }
}

#[test]
fn file_facts() {
    let v = detail_view("ko", Some(&detail(file())), MaterialKind::File, "f1", &now(), "", "");
    assert!(v.found);
    assert_eq!(
        (v.title.as_str(), v.share_name.as_str(), v.open_label.as_str(), v.open_url.as_str()),
        ("서준_이력서", "서준_이력서.pdf", "서류로 들어가기", "")
    );
    assert_eq!(
        v.facts,
        [
            fact("종류", "2쪽 · 312KB"),
            fact("만든 곳", "모아페이 Bot"),
            fact("수정", "11월 2일 오후 3:00"),
            fact("쓰인 대화", "모아페이 Bot"),
        ]
    );
}

#[test]
fn a_copy_detail_names_its_posting_and_marks_itself_a_copy() {
    let v = detail_view(
        "ko",
        Some(&detail(copy("d2", "d1", "토스 · 백엔드 엔지니어"))),
        MaterialKind::Document,
        "d2",
        &now(),
        "",
        "",
    );
    assert!(v.is_copy);
    assert_eq!(
        v.facts,
        [
            fact("종류", "이력서"),
            fact("공고", "토스 · 백엔드 엔지니어"),
            fact("만든 곳", "직접 올림"),
            fact("수정", "7월 16일 오후 3:00"),
            fact("쓰인 대화", "모아페이 Bot"),
        ]
    );
    let base = detail_view("ko", Some(&detail(doc())), MaterialKind::Document, "d1", &now(), "", "");
    assert!(!base.is_copy);
    assert_eq!(
        base.facts,
        [
            fact("종류", "이력서"),
            fact("만든 곳", "직접 올림"),
            fact("수정", "7월 15일 오후 3:00"),
            fact("쓰인 대화", "모아페이 Bot"),
        ]
    );
}

#[test]
fn posting_facts_show_the_countdown_and_employment_type() {
    let d = detail(posting(Some("2026-11-12")));
    let v = detail_view(
        "ko",
        Some(&d),
        MaterialKind::Posting,
        "p1",
        &now(),
        "https://web/postings/p1",
        "push://postings/p1",
    );
    assert_eq!(
        (v.open_label.as_str(), v.open_url.as_str(), v.open_app_url.as_str()),
        ("공고로 이동", "https://web/postings/p1", "push://postings/p1")
    );
    assert_eq!(
        v.facts,
        [
            fact("마감", "11월 12일 (D-3)"),
            fact("경력", "3년 이상 · 정규직"),
            fact("위치", "서울"),
            fact("북마크", "10월 30일"),
        ]
    );
}

#[test]
fn link_detail_keeps_the_title_the_person_saw_a_missing_detail_is_not_found() {
    let d = detail(link("https://seojun.dev/a", "seojun.dev", LinkKind::Blog));
    let v = detail_view("ko", Some(&d), MaterialKind::Link, "l1", &now(), "https://seojun.dev/a", "");
    assert_eq!(
        (v.title.as_str(), v.open_label.as_str(), v.open_url.as_str()),
        ("x", "바로가기", "https://seojun.dev/a")
    );
    let missing = detail_view("ko", None, MaterialKind::Link, "l9", &now(), "", "");
    assert_eq!((missing.found, missing.id.as_str()), (false, "l9"));
}

#[test]
fn a_section_tab_offers_more_while_a_cursor_remains_the_all_tab_never_does() {
    let mut with_cursor = page(vec![vec![file()]]);
    for s in &mut with_cursor.sections {
        s.next_cursor = Some("c".into());
    }
    let doc_tab = MaterialTab::Section(MaterialSection::Doc);
    assert!(materials_view("ko", &with_cursor, doc_tab, "", &now()).has_more);
    assert!(!materials_view("ko", &with_cursor, ALL, "", &now()).has_more);
    assert!(!materials_view("ko", &page(vec![vec![file()]]), doc_tab, "", &now()).has_more);
}

#[test]
fn an_empty_list_or_doc_tab_offers_upload() {
    let all = materials_view("ko", &page(vec![]), ALL, "", &now());
    assert_eq!(
        (all.state, all.action, all.action_label.as_str()),
        (ListState::Empty, AddAction::Upload, "서류 올리기")
    );
    let doc_tab = materials_view("ko", &page(vec![]), MaterialTab::Section(MaterialSection::Doc), "", &now());
    assert_eq!(doc_tab.action_label, "서류 올리기");
}

#[test]
fn file_sizes_round_as_fo_mobile_does() {
    let sized = |size: f64| {
        let m = Material::File {
            id: "f".into(),
            title: "a.pdf".into(),
            mime_type: String::new(),
            size,
            page_count: None,
            origin: Origin::Upload,
            created_by: None,
            updated_at: String::new(),
            original_removed_reason: None,
        };
        detail_facts("ko", &detail(m), &now())[0].value.clone()
    };
    assert_eq!(sized(1_250_000.0), "1.3MB");
    assert_eq!(sized(400.0), "1KB");
}

#[test]
fn a_text_file_names_its_type_beside_its_size() {
    let text = |language: &str| {
        let m = Material::File {
            id: "f".into(),
            title: "a.txt".into(),
            mime_type: "text/plain".into(),
            size: 1000.0,
            page_count: None,
            origin: Origin::Upload,
            created_by: None,
            updated_at: String::new(),
            original_removed_reason: None,
        };
        detail_facts(language, &detail(m), &now())[0].value.clone()
    };
    assert_eq!(text("ko"), "텍스트 · 1KB");
    assert_eq!(text("en"), "Text · 1KB");
    assert_eq!(detail_facts("ko", &detail(file()), &now())[0].value, "2쪽 · 312KB");
}

#[test]
fn later_pages_append_their_items_and_take_the_last_cursor() {
    let mut second = page(vec![vec![doc()]]);
    second.sections[0].next_cursor = Some("next".into());
    let merged = merge_pages(&[page(vec![vec![file()]]), second]).unwrap();
    assert_eq!(merged.sections[0].items, [file(), doc()]);
    assert_eq!(merged.sections[0].next_cursor.as_deref(), Some("next"));
    assert_eq!(merge_pages(&[]), None);
}

#[test]
fn english_material_labels_come_from_the_catalog() {
    assert_eq!(section_label("en", MaterialSection::Doc), "Documents");
    assert_eq!(add_label("en", AddAction::Upload), "Upload document");
    assert_eq!(delete_copy("en", MaterialKind::File, "이력서").title, "Delete '이력서'?");
}

#[test]
fn a_library_file_saved_as_masked_text_does_not_ask_for_a_new_upload() {
    let mut masked = file();
    if let Material::File {
        mime_type,
        original_removed_reason,
        ..
    } = &mut masked
    {
        *mime_type = "text/plain".into();
        *original_removed_reason = Some("RESIDENT_NUMBER".into());
    }
    let ko = materials_view("ko", &page(vec![vec![masked], vec![], vec![]]), ALL, "", &now());
    let row = ko.rows.iter().find(|r| r.id == "f1").expect("the file row");
    assert_eq!(row.notice, keep_hangul_words("주민등록번호를 가리고 글자만 저장했어요."));
}

#[test]
fn a_removed_original_marks_its_row_in_both_languages_and_nothing_else() {
    let mut removed = file();
    if let Material::File { original_removed_reason, .. } = &mut removed {
        *original_removed_reason = Some("RESIDENT_NUMBER".into());
    }
    let page_of = |items| page(vec![items, vec![], vec![]]);
    let ko = materials_view("ko", &page_of(vec![removed.clone()]), ALL, "", &now());
    let row = ko.rows.iter().find(|r| r.id == "f1").expect("the file row");
    assert_eq!(
        row.notice,
        keep_hangul_words("주민등록번호가 있어서 원본 파일을 지웠어요. 번호를 가린 파일을 다시 올려 주세요.")
    );
    let en = materials_view("en", &page_of(vec![removed]), ALL, "", &now());
    assert_eq!(
        en.rows.iter().find(|r| r.id == "f1").expect("the file row").notice,
        "We deleted the original because it contains a resident registration number. Upload a file with the number hidden."
    );
    let plain = materials_view("ko", &page_of(vec![file()]), ALL, "", &now());
    assert_eq!(plain.rows.iter().find(|r| r.id == "f1").expect("the file row").notice, "");
}

#[test]
fn a_document_is_named_after_its_kind_and_an_unknown_kind_stays_a_push_profile() {
    for (kind, name) in [
        ("RESUME", "이력서"),
        ("PORTFOLIO", "포트폴리오"),
        ("COVER_LETTER", "자기소개서"),
        ("CAREER_STATEMENT", "경력기술서"),
        ("OTHER", "Push 프로필"),
    ] {
        let mut material = doc();
        if let Material::Document { doc_kind, .. } = &mut material {
            *doc_kind = kind.into();
        }
        let view = materials_view("ko", &page(vec![vec![material.clone()], vec![], vec![]]), ALL, "", &now());
        assert_eq!(view.rows[1].sub, format!("{name} · 7월 15일"), "{kind}");
        let sheet = detail_view("ko", Some(&detail(material)), MaterialKind::Document, "d1", &now(), "", "");
        assert_eq!(sheet.facts[0], fact("종류", name), "{kind}");
    }
}

#[test]
fn a_removed_original_names_the_kind_only_when_there_is_one() {
    for (reason, kind) in [
        ("PASSPORT", "여권번호가"),
        ("SENSITIVE_NUMBER", "주민등록번호 같은 민감한 번호가"),
        ("SOMETHING_NEW", "주민등록번호 같은 민감한 번호가"),
    ] {
        let notice = removed_original_notice("ko", Some(reason), "application/pdf", "a.pdf");
        assert_eq!(
            notice,
            keep_hangul_words(&format!("{kind} 있어서 원본 파일을 지웠어요. 번호를 가린 파일을 다시 올려 주세요.")),
            "{reason}"
        );
    }
    assert_eq!(removed_original_notice("ko", None, "application/pdf", "a.pdf"), "");
}

#[test]
fn a_library_row_takes_its_kind_from_the_masked_list() {
    let value = serde_json::json!({ "kind": "file", "id": "f9", "title": "a.pdf", "mimeType": "application/pdf", "originalRemovedReason": "SENSITIVE_NUMBER", "maskedKinds": ["CARD"] });
    let item = crate::features::materials::api::material(&value).expect("a file row");
    let view = materials_view("ko", &page(vec![vec![item], vec![], vec![]]), ALL, "", &now());
    let row = view.rows.iter().find(|r| r.id == "f9").expect("the file row");
    assert_eq!(
        row.notice,
        keep_hangul_words("카드 번호가 있어서 원본 파일을 지웠어요. 번호를 가린 파일을 다시 올려 주세요.")
    );
}

#[test]
fn a_file_that_holds_other_files_says_so_and_names_no_number() {
    for mime in ["application/pdf", "text/plain"] {
        let notice = removed_original_notice("ko", Some("HOLDS_FILES"), mime, "a.pdf");
        assert_eq!(
            notice,
            keep_hangul_words("파일 안에 다른 파일이 들어 있어서 원본은 저장하지 않았어요."),
            "{mime}"
        );
    }
    let value = serde_json::json!({ "originalRemovedReason": "HOLDS_FILES", "maskedKinds": ["CARD"] });
    let reason = crate::shared::utils::sensitive::removed_reason(&value).expect("a reason");
    let answer = crate::shared::utils::sensitive::kinds_text("ko", "files.scan.masked", &[&reason]);
    assert_eq!(answer, "파일 안에 다른 파일이 들어 있어서 글자만 저장했어요.");
    let english = crate::shared::utils::sensitive::kinds_text("en", "files.scan.masked", &[&reason]);
    assert_eq!(english, "This file has other files inside, so we saved only the text.");
}
