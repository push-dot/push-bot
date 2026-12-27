use crate::features::applications::{Application, ApplicationStage};
use crate::features::chat::*;
use crate::shared::api::contract::LinkKind;
use crate::shared::utils::time::{Local, Zone};

const KST: Zone = Zone::new(540);

fn now() -> Local {
    KST.parse("2026-12-03T00:00:00Z").unwrap()
}

fn posting(id: &str, company: &str) -> QsPosting {
    QsPosting {
        id: id.into(),
        company: company.into(),
        title: "백엔드".into(),
        location: "서울".into(),
        career_min: 3.0,
        career_max: Some(5.0),
    }
}

#[test]
fn recruiting_app_chips_stay_hidden_until_the_server_flag_exists() {
    assert_eq!(
        quick_starts_for("ko", "push").iter().map(|q| q.key).collect::<Vec<_>>(),
        ["link", "exp", "post"]
    );
    assert_eq!(quick_starts_for("ko", "company").iter().map(|q| q.key).collect::<Vec<_>>(), ["exp"]);
    assert_eq!(
        HIDDEN_UNTIL_RECRUITING_APP,
        ["match", "gap", "fit", "boost", "deadline", "status", "calendar", "hub", "reply", "coffee"],
        "a chip comes back: bring back its screen test in chat.test.contract too (all seven are at 385c6a27)"
    );
}

#[test]
fn fit_lists_bookmarks_first_with_the_first_preselected_and_the_recent_postings_as_a_second_segment() {
    let sources = QsSources {
        bookmarks: Some(vec![posting("p1", "토스"), posting("p2", "토스")]),
        recent: Some(vec![posting("p3", "당근")]),
        ..QsSources::default()
    };
    let data = items_of("ko", "fit", &sources, &now());
    assert_eq!(data.segments, ["북마크 2", "최근 본 공고"]);
    let got: Vec<(&str, usize, bool)> = data.items.iter().map(|i| (i.id.as_str(), i.seg, i.selected)).collect();
    assert_eq!(got, [("p1", 0, true), ("p2", 0, false), ("p3", 1, false)]);
    assert_eq!(data.items[0].sub, "서울 · 경력 3–5년");
}

#[test]
fn status_splits_active_applications_from_all_and_preselects_the_ones_under_way() {
    let app = |id: &str, stage| Application {
        id: id.into(),
        job_id: id.into(),
        posting_id: None,
        source_url: None,
        company: "토스".into(),
        title: "백엔드".into(),
        stage,
        applied_at: None,
        created_at: "2026-10-01T00:00:00Z".into(),
    };
    let sources = QsSources {
        applications: Some(vec![app("a1", ApplicationStage::Applied), app("a2", ApplicationStage::Rejected)]),
        ..QsSources::default()
    };
    let data = items_of("ko", "status", &sources, &now());
    assert_eq!(data.segments, ["진행 중 1", "전체 2"]);
    assert_eq!(data.items.iter().filter(|i| i.seg == 0).map(|i| i.id.as_str()).collect::<Vec<_>>(), ["a1"]);
    assert_eq!(data.items.iter().filter(|i| i.selected).map(|i| i.id.as_str()).collect::<Vec<_>>(), ["a1"]);
    let picked = picked_of(&data.items, &["a1".into(), "a2".into()]);
    assert_eq!(picked.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["a1", "a2"]);
}

#[test]
fn reply_keeps_unanswered_offers_and_marks_a_new_one() {
    let offer = |id: &str, status: &str| QsOffer {
        id: id.into(),
        status: status.into(),
        message: "커피챗 어때요".into(),
        created_at: "2026-12-02T00:00:00Z".into(),
        sender_name: "김푸시".into(),
        posting: None,
    };
    let sources = QsSources {
        offers: Some(vec![offer("o1", "SENT"), offer("o2", "ACCEPTED"), offer("o3", "READ")]),
        ..QsSources::default()
    };
    let data = items_of("ko", "reply", &sources, &now());
    let got: Vec<(&str, &str)> = data.items.iter().map(|i| (i.id.as_str(), i.badge.as_str())).collect();
    assert_eq!(got, [("o1", "새 제안"), ("o3", "")]);
}

#[test]
fn the_hub_profile_leads_the_document_choices() {
    assert_eq!(
        doc_choices(
            "ko",
            &[QsDoc {
                id: "d1".into(),
                file_name: "이력서.pdf".into()
            }]
        ),
        [(HUB_DOC_ID.to_string(), "기본 프로필".to_string()), ("d1".to_string(), "이력서".to_string())]
    );
}

#[test]
fn a_link_needs_a_real_address_and_names_the_document_with_the_right_particle() {
    assert_eq!(
        start_of(
            "ko",
            "link",
            &QsInput {
                url: "toss".into(),
                ..QsInput::default()
            }
        ),
        None
    );
    let sent = start_of(
        "ko",
        "link",
        &QsInput {
            url: "https://toss.im/jobs/1".into(),
            doc: "이력서".into(),
            ..QsInput::default()
        },
    )
    .unwrap();
    assert_eq!(sent.intent, "match_posting");
    assert_eq!(sent.message, "https://toss.im/jobs/1 공고에 맞춰 이력서를 고쳐 주세요");
}

#[test]
fn boost_needs_a_job_and_a_document_and_carries_the_document_id() {
    let job = items_of(
        "ko",
        "boost",
        &QsSources {
            bookmarks: Some(vec![posting("p1", "토스")]),
            ..QsSources::default()
        },
        &now(),
    )
    .items;
    assert_eq!(
        start_of(
            "ko",
            "boost",
            &QsInput {
                picked: job.clone(),
                ..QsInput::default()
            }
        ),
        None
    );
    let sent = start_of(
        "ko",
        "boost",
        &QsInput {
            picked: job,
            doc: "이력서".into(),
            document_id: "d1".into(),
            ..QsInput::default()
        },
    )
    .unwrap();
    assert_eq!(
        (sent.intent.as_str(), sent.document_id.as_str(), sent.title.as_str()),
        ("boost", "d1", "토스 점수 올리기")
    );
}

#[test]
fn deadline_sends_with_no_input_and_calendar_falls_back_to_the_week() {
    assert_eq!(start_of("ko", "deadline", &QsInput::default()).unwrap().intent, "deadline_postings");
    assert_eq!(
        start_of(
            "ko",
            "calendar",
            &QsInput {
                task: "이번 주 정리하기".into(),
                ..QsInput::default()
            }
        )
        .unwrap()
        .title,
        "이번 주 일정 정리"
    );
}

#[test]
fn only_a_trailing_at_opens_it_and_a_pick_replaces_the_typed_query() {
    assert_eq!(mention_query("이 공고 @").as_deref(), Some(""));
    assert_eq!(mention_query("이 공고 @토").as_deref(), Some("토"));
    assert_eq!(mention_query("메일 a@b.com"), None);
    assert_eq!(mention_query("@토스 보고"), None);
    assert_eq!(insert_mention("이 공고 @토", "백엔드"), "이 공고 @백엔드 ");
}

fn groups() -> Vec<MentionGroup> {
    let doc = |id: &str, name: &str, size, at: &str, origin: Option<&str>| MentionDoc {
        id: id.into(),
        file_name: name.into(),
        size,
        created_at: at.into(),
        origin: origin.map(str::to_string),
    };
    mention_groups(
        "ko",
        &MentionSources {
            postings: vec![
                MentionPosting {
                    id: "p1".into(),
                    company: "토스".into(),
                    title: "백엔드 개발자".into(),
                    location: "서울".into(),
                },
                MentionPosting {
                    id: "p2".into(),
                    company: "당근".into(),
                    title: "디자이너".into(),
                    location: "서울".into(),
                },
            ],
            docs: vec![
                doc("s1", "이력서.pdf", 120_400.0, "2026-12-03T11:30:00Z", None),
                doc("s2", "카카오 자소서.docx", 9_000.0, "2026-12-03T09:00:00Z", Some("AI")),
            ],
            links: vec![MentionLink {
                id: "l1".into(),
                title: "내 깃허브".into(),
                url: "https://github.com/me/".into(),
                kind: LinkKind::Github,
            }],
        },
        KST.parse("2026-12-03T12:00:00Z").unwrap().ms,
        KST,
    )
}

#[test]
fn marks_take_whole_graphemes_and_fall_back_to_an_icon() {
    let sources = QsSources {
        bookmarks: Some(vec![posting("p1", "👩‍💻 토스"), posting("p2", "🦊 당근")]),
        offers: Some(vec![QsOffer {
            id: "o1".into(),
            status: "SENT".into(),
            message: "안녕하세요".into(),
            created_at: "2026-12-03T00:00:00Z".into(),
            sender_name: "👩‍💻".into(),
            posting: None,
        }]),
        ..QsSources::default()
    };
    let fit = items_of("ko", "fit", &sources, &now());
    assert_eq!(
        fit.items.iter().map(|i| (i.mark.as_str(), i.mark_icon.as_str())).collect::<Vec<_>>(),
        [("", "building"), ("🦊", "")]
    );
    let reply = items_of("ko", "reply", &sources, &now());
    assert_eq!(
        reply.items.iter().map(|i| (i.mark.as_str(), i.mark_icon.as_str())).collect::<Vec<_>>(),
        [("", "person")]
    );
}

#[test]
fn mention_marks_take_whole_graphemes_and_fall_back_to_a_company_icon() {
    let groups = mention_groups(
        "ko",
        &MentionSources {
            postings: vec![
                MentionPosting {
                    id: "p1".into(),
                    company: "👩‍💻 토스".into(),
                    title: "백엔드".into(),
                    location: "서울".into(),
                },
                MentionPosting {
                    id: "p2".into(),
                    company: "🦊 당근".into(),
                    title: "디자이너".into(),
                    location: "서울".into(),
                },
            ],
            ..MentionSources::default()
        },
        KST.parse("2026-12-03T12:00:00Z").unwrap().ms,
        KST,
    );
    assert_eq!(groups[0].items.iter().map(|m| m.mark.as_str()).collect::<Vec<_>>(), ["", "🦊"]);
}

#[test]
fn three_groups_in_fo_mobile_order_with_their_sub_lines_and_a_pick_stages_the_matching_attachment_kind() {
    let groups = groups();
    assert_eq!(
        groups.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(),
        ["북마크 공고", "보관함 › 서류", "내 링크"]
    );
    let first = &groups[0].items[0];
    assert_eq!(
        (first.kind, first.sub.as_str(), first.mark.as_str()),
        (MentionKind::Posting, "토스 · 서울", "토")
    );
    let docs: Vec<(MentionKind, &str, &str)> = groups[1].items.iter().map(|i| (i.kind, i.title.as_str(), i.sub.as_str())).collect();
    assert_eq!(
        docs,
        [
            (MentionKind::File, "이력서", "30분 전 · 120KB"),
            (MentionKind::File, "카카오 자소서", "Bot으로 만듦 · 3시간 전")
        ]
    );
    assert_eq!(
        (groups[2].items[0].kind, groups[2].items[0].sub.as_str()),
        (MentionKind::Link, "GitHub · github.com/me")
    );
}

#[test]
fn the_document_sub_line_follows_the_language() {
    let groups = mention_groups(
        "en",
        &MentionSources {
            docs: vec![MentionDoc {
                id: "s1".into(),
                file_name: "resume.pdf".into(),
                created_at: "2026-12-03T11:30:00Z".into(),
                size: 122_880.0,
                origin: None,
            }],
            ..MentionSources::default()
        },
        KST.parse("2026-12-03T12:00:00Z").unwrap().ms,
        KST,
    );
    assert_eq!(groups[1].items[0].sub, "30m ago · 123KB");
}

#[test]
fn a_small_document_is_one_kilobyte_and_never_zero() {
    let groups = mention_groups(
        "en",
        &MentionSources {
            docs: vec![MentionDoc {
                id: "s1".into(),
                file_name: "note.txt".into(),
                created_at: "2026-12-03T11:30:00Z".into(),
                size: 120.0,
                origin: None,
            }],
            ..MentionSources::default()
        },
        KST.parse("2026-12-03T12:00:00Z").unwrap().ms,
        KST,
    );
    assert_eq!(groups[1].items[0].sub, "30m ago · 1KB");
}

#[test]
fn the_search_finds_choseong_partial_syllables_and_the_english_layout_and_drops_groups_left_empty() {
    let groups = groups();
    let ids = |q: &str| {
        filter_mentions(&groups, q)
            .into_iter()
            .flat_map(|g| g.items.into_iter().map(|i| i.id))
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(""), ["p1", "p2", "s1", "s2", "l1"]);
    assert_eq!(ids("토스"), ["p1"]);
    assert_eq!(ids("ㅋㅋㅇ"), ["s2"]);
    assert_eq!(ids("ㅇㄹㅅ"), ["s1"]);
    assert_eq!(ids("깃"), ["l1"]);
    assert_eq!(ids("rltgjqm"), ["l1"]);
    assert!(filter_mentions(&groups, "없는말").is_empty());
}

#[test]
fn the_first_row_is_lit_only_once_something_is_typed() {
    let groups = groups();
    assert_eq!(first_mention(&filter_mentions(&groups, ""), ""), None);
    assert_eq!(first_mention(&filter_mentions(&groups, "디"), "디").unwrap().id, "p2");
    assert_eq!(mention_empty("ko", "토"), "“토”에 맞는 항목이 없어요");
    assert_eq!(mention_empty("ko", ""), "아직 언급할 항목이 없어요");
    assert_eq!(mention_empty("en", ""), "Nothing to mention yet.");
}

fn picker_now() -> Local {
    KST.parse("2026-12-03T12:00").unwrap()
}

fn doc(id: &str, size: f64) -> PickDoc {
    PickDoc {
        id: id.into(),
        file_name: format!("{id}.pdf"),
        size,
        created_at: "2026-12-01T03:00:00Z".into(),
        original_removed_reason: None,
    }
}

fn pick_posting(career_min: f64, career_max: Option<f64>, deadline: Option<&str>) -> PickPosting {
    PickPosting {
        posting: QsPosting {
            id: "p1".into(),
            company: "토스".into(),
            title: "서버 개발자".into(),
            location: "서울".into(),
            career_min,
            career_max,
        },
        deadline: deadline.map(str::to_string),
    }
}

#[test]
fn rows_read_as_fo_mobile_file_size_and_day_posting_place_career_and_d_day() {
    let now = picker_now();
    assert_eq!(doc_meta("ko", 120_400.0, "2026-12-01T03:00:00Z", &now), "120KB · 12월 1일");
    assert_eq!(doc_meta("ko", 2_340_000.0, "2026-12-01T03:00:00Z", &now), "2.3MB · 12월 1일");
    assert_eq!(
        posting_meta("ko", &pick_posting(3.0, Some(5.0), Some("2026-12-10")), &now),
        "서울 · 경력 3–5년 · D-7"
    );
    assert_eq!(posting_meta("ko", &pick_posting(0.0, None, None), &now), "서울 · 신입");
    assert_eq!(dday("ko", "2026-12-03T23:00:00", &now), "D-Day");
    assert_eq!(dday("ko", "2026-12-01", &now), "마감");
    let sections = pick_sections("ko", &[doc("a", 120_400.0)], &[pick_posting(3.0, Some(5.0), Some("2026-12-10"))], &now);
    let got: Vec<(&str, &str)> = sections.iter().map(|s| (s.title.as_str(), s.rows[0].title.as_str())).collect();
    assert_eq!(got, [("서류", "a"), ("북마크", "토스 · 서버 개발자")]);
}

#[test]
fn a_pick_joins_the_draft_after_a_space() {
    assert_eq!(with_material("", "이력서"), "이력서");
    assert_eq!(with_material("이걸로", "이력서"), "이걸로 이력서");
}

#[test]
fn the_menu_names_the_material_and_offers_four_places() {
    let v = change_view("ko", "menu", "포트폴리오.pdf", &[], &[], &picker_now());
    assert_eq!((v.title.as_str(), v.message.as_str()), ("어떤 자료로 바꿀까요?", "포트폴리오"));
    let rows: Vec<(&str, bool)> = v.rows.iter().map(|r| (r.label.as_str(), r.chevron)).collect();
    assert_eq!(
        rows,
        [
            ("내 서류에서", true),
            ("북마크한 공고에서", true),
            ("파일에서 고르기", false),
            ("링크 붙여넣기", true)
        ]
    );
}

#[test]
fn a_list_shows_its_three_newest_rows_and_more_past_them_an_empty_one_says_so() {
    let docs = change_view("ko", "docs", "", &["a", "b", "c", "d"].map(|id| doc(id, 120_400.0)), &[], &picker_now());
    assert_eq!(docs.rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
    assert!(docs.more);
    assert_eq!(
        change_view("ko", "bookmarks", "", &[], &[], &picker_now()),
        ChangeView {
            title: "북마크한 공고".into(),
            message: "북마크한 공고가 아직 없어요".into(),
            rows: vec![],
            more: false
        }
    );
}

#[test]
fn a_copied_link_is_one_web_address() {
    assert_eq!(copied_link(" https://toss.im/jobs/1 "), "https://toss.im/jobs/1");
    assert_eq!(copied_link("see https://toss.im"), "");
    assert_eq!(without_scheme("https://toss.im"), "toss.im");
    assert_eq!(eul_reul("경력, 기술 스택"), "경력, 기술 스택을");
}

#[test]
fn a_career_post_sends_no_document_even_when_one_was_picked_before() {
    let sent = start_of(
        "ko",
        "post",
        &QsInput {
            custom: "이직 회고".into(),
            document_id: "d1".into(),
            ..QsInput::default()
        },
    )
    .unwrap();
    assert_eq!((sent.intent.as_str(), sent.document_id.as_str()), ("career_post", ""));
}

fn has_hangul(text: &str) -> bool {
    text.chars().any(|c| ('가'..='힣').contains(&c))
}

#[test]
fn english_quick_start_prompts_use_the_english_default_document_name() {
    let docs = doc_choices(
        "en",
        &[QsDoc {
            id: "d1".into(),
            file_name: "이력서.pdf".into(),
        }],
    );
    assert_eq!(docs[1].1, "resume");
    let base = doc_choices(
        "en",
        &[QsDoc {
            id: "d2".into(),
            file_name: "기본 이력서".into(),
        }],
    );
    assert_eq!(base[1].1, "base resume");
    let input = QsInput {
        url: "https://example.com/job".into(),
        doc: docs[1].1.clone(),
        ..QsInput::default()
    };
    let en = start_of("en", "link", &input).unwrap();
    assert_eq!(en.message, "Update resume to match the job posting at https://example.com/job");
    assert!(!has_hangul(&en.title));
    assert!(!has_hangul(&en.message));
    let ko = start_of(
        "ko",
        "link",
        &QsInput {
            doc: "이력서".into(), ..input
        },
    )
    .unwrap();
    assert_eq!(ko.message, "https://example.com/job 공고에 맞춰 이력서를 고쳐 주세요");
    assert_eq!(ko.message.lines().count(), en.message.lines().count());
}

#[test]
fn english_quick_start_prompts_and_titles_carry_no_korean() {
    let item = QsItem {
        id: "p1".into(),
        over: "Toss".into(),
        title: "Backend".into(),
        body: "Coffee chat".into(),
        ..QsItem::default()
    };
    let input = QsInput {
        picked: vec![item],
        url: "https://example.com/job".into(),
        chips: vec!["Backend".into()],
        option: true,
        doc: "my resume".into(),
        document_id: "d1".into(),
        task: "weekly review".into(),
        custom: "career change".into(),
    };
    for key in [
        "link", "match", "gap", "fit", "boost", "deadline", "status", "calendar", "hub", "exp", "reply", "coffee", "post",
    ] {
        let sent = start_of("en", key, &input).unwrap_or_else(|| panic!("{key} produced no prompt"));
        assert!(!has_hangul(&sent.title), "{key} title: {}", sent.title);
        assert!(!has_hangul(&sent.message), "{key} message: {}", sent.message);
    }
}

#[test]
fn a_removed_original_doc_carries_the_notice_to_the_picker_row() {
    let mut removed = doc("d1", 1200.0);
    removed.original_removed_reason = Some("RESIDENT_NUMBER".into());
    let rows = doc_rows("en", &[removed], &picker_now());
    assert_eq!(
        rows[0].notice,
        "We deleted the original because it contains a resident registration number. Upload a file with the number hidden."
    );
    let plain = doc_rows("ko", &[doc("d1", 1200.0)], &picker_now());
    assert_eq!(plain[0].notice, "");
}
