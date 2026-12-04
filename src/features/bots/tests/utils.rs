use crate::shared::api::contract::{self as c, BotColor, BotKind, BotLimit, LimitTable, LinkPreview, PostingWire};
use crate::shared::utils::text::keep_hangul_words;
use crate::shared::utils::time::{Local, Zone};
use crate::features::bots::*;

const KST: Zone = Zone::new(540);
const SINCE: &str = "2026-12-03T11:59:00";

fn now() -> Local {
    KST.parse("2026-12-03T12:00:00").unwrap()
}

fn dto() -> c::Bot {
    c::Bot {
        id: "b1".into(),
        kind: BotKind::Company,
        display_name: "토스".into(),
        company_name: "토스".into(),
        color: Some(BotColor::Violet),
        posting_id: Some("p1".into()),
        notifications_muted: false,
        revision: 3.0,
        created_at: "2026-12-01T00:00:00Z".into(),
        last_activity_at: "2026-12-03T11:30:00".into(),
        last_message: Some(c::LastMessage {
            preview: "서류 마감이 내일이에요".into(),
            at: "2026-12-03T11:30:00".into(),
            from_bot: true,
        }),
        unread: false,
        activity: None,
        outcome: None,
    }
}

fn with(edit: impl FnOnce(&mut c::Bot)) -> c::Bot {
    let mut bot = dto();
    edit(&mut bot);
    bot
}

fn bot(edit: impl FnOnce(&mut c::Bot)) -> Bot {
    to_bot(&with(edit), KST).unwrap()
}

fn mascot(b: &Bot) -> MascotState {
    mascot_of(&b.activity, b.failed, b.unread)
}

fn waiting(card_title: &str) -> Option<c::BotActivity> {
    Some(c::BotActivity::Waiting {
        since: SINCE.into(),
        waiting_for: "answer".into(),
        card_id: "c".into(),
        card_title: card_title.into(),
        expires_at: None,
    })
}

fn working(label: &str) -> Option<c::BotActivity> {
    Some(c::BotActivity::Working {
        since: SINCE.into(),
        label: label.into(),
    })
}

fn failed() -> Option<c::BotOutcome> {
    Some(c::BotOutcome {
        kind: "failed".into(),
        at: SINCE.into(),
    })
}

#[test]
fn help_beats_done_beats_work_beats_think() {
    assert_eq!(
        mascot(&bot(|b| {
            b.activity = waiting("고르세요");
            b.unread = true;
        })),
        MascotState::Help
    );
    assert_eq!(mascot(&bot(|b| b.outcome = failed())), MascotState::Help);
    assert_eq!(
        mascot(&bot(|b| {
            b.unread = true;
            b.activity = working("찾는 중");
        })),
        MascotState::Done
    );
    assert_eq!(mascot(&bot(|b| b.activity = working("찾는 중"))), MascotState::Work);
    assert_eq!(
        mascot(&bot(|b| b.activity = Some(c::BotActivity::Queued {
            since: SINCE.into(),
            ahead: 1.0
        }))),
        MascotState::Think
    );
    assert_eq!(mascot(&bot(|_| {})), MascotState::Idle);
}

#[test]
fn an_expired_outcome_is_not_a_failure() {
    assert_eq!(
        mascot(&bot(|b| b.outcome = Some(c::BotOutcome {
            kind: "expired".into(),
            at: SINCE.into()
        }))),
        MascotState::Idle
    );
}

#[test]
fn a_working_bot_shows_its_label_a_waiting_bot_its_card_a_failed_idle_bot_the_failure_line() {
    let line = |b: Bot| bot_row(&b, &now()).line;
    assert_eq!(line(bot(|b| b.activity = working("공고 읽는 중"))), keep_hangul_words("공고 읽는 중"));
    assert_eq!(
        line(bot(|b| b.activity = waiting("이력서를 바꿀까요?"))),
        keep_hangul_words("이력서를 바꿀까요?")
    );
    assert_eq!(
        line(bot(|b| b.outcome = failed())),
        keep_hangul_words("작업을 끝내지 못했어요. 다시 시도해 주세요.")
    );
    assert_eq!(line(bot(|_| {})), keep_hangul_words("서류 마감이 내일이에요"));
}

#[test]
fn accessibility_label_speaks_name_state_line_and_time() {
    assert_eq!(
        bot_row(&bot(|b| b.unread = true), &now()).a11y,
        "토스 Bot, 완료, 안 읽음, 서류 마감이 내일이에요, 30분 전"
    );
}

#[test]
fn company_rows_carry_their_palette_and_the_push_bot_follows_the_theme() {
    assert_eq!(bot_row(&bot(|_| {}), &now()).palette.body, "#8B6FE8");
    let push = bot_row(
        &bot(|b| {
            b.kind = BotKind::Push;
            b.color = None;
            b.display_name = "Push Bot".into();
        }),
        &now(),
    );
    assert_eq!(push.palette.body, "push.t1");
    assert_eq!(push.a11y, "Push Bot, 대기");
}

#[test]
fn an_unknown_color_falls_back_to_gray() {
    assert_eq!(bot(|b| b.color = BotColor::of("neon")).color, Some(BotColor::Gray));
}

#[test]
fn relative_up_to_a_day_then_yesterday_then_dates() {
    let at = |iso: &str| row_time(&KST.parse(iso).unwrap(), &now());
    assert_eq!(at("2026-12-03T11:59:40"), "방금");
    assert_eq!(at("2026-12-03T11:10:00"), "50분 전");
    assert_eq!(at("2026-12-03T05:00:00"), "7시간 전");
    assert_eq!(at("2026-12-02T01:00:00"), "어제");
    assert_eq!(at("2026-11-20T01:00:00"), "11월 20일");
    assert_eq!(at("2025-11-20T01:00:00"), "2025. 11. 20.");
}

#[test]
fn a_row_the_app_cannot_read_is_dropped_not_the_list() {
    let bots = to_bots(
        &[
            dto(),
            with(|b| {
                b.id = "b2".into();
                b.last_activity_at = "not a date".into();
            }),
        ],
        KST,
    );
    assert_eq!(bots.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["b1"]);
}

#[test]
fn the_push_bot_is_the_hero_and_companies_keep_server_order() {
    let bots = to_bots(
        &[
            with(|b| b.id = "a".into()),
            with(|b| {
                b.id = "p".into();
                b.kind = BotKind::Push;
                b.color = None;
            }),
            with(|b| b.id = "b".into()),
        ],
        KST,
    );
    let view = home_view(&bots, &now());
    assert_eq!(view.push.unwrap().id, "p");
    assert_eq!(view.companies.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
}

#[test]
fn polls_only_while_a_bot_runs() {
    assert_eq!(poll_ms_of(&to_bots(&[dto()], KST)), None);
    let thinking = with(|b| {
        b.activity = Some(c::BotActivity::Thinking {
            since: SINCE.into(),
            label: None,
        })
    });
    assert_eq!(poll_ms_of(&to_bots(&[thinking], KST)), Some(3000.0));
    assert_eq!(poll_ms_of(&to_bots(&[with(|b| b.activity = waiting("t"))], KST)), None);
}

#[test]
fn a_link_is_recognised_with_or_without_the_scheme() {
    assert_eq!(as_link(" https://wanted.co.kr/wd/1 ").as_deref(), Some("https://wanted.co.kr/wd/1"));
    assert_eq!(as_link("wanted.co.kr/wd/1").as_deref(), Some("https://wanted.co.kr/wd/1"));
    assert_eq!(as_link("토스 백엔드"), None);
    assert_eq!(as_link("toss.im"), None);
}

#[test]
fn posting_meta_joins_deadline_career_and_location() {
    let facts = |deadline: Option<Local>, min: f64, max: Option<f64>, location: Option<&str>| PostingFacts {
        deadline,
        career_min: Some(min),
        career_max: max,
        location: location.map(str::to_string),
    };
    assert_eq!(
        posting_meta(&facts(Some(KST.date(2026, 12, 25)), 0.0, Some(0.0), None), false),
        "마감 12월 25일 · 신입 가능"
    );
    assert_eq!(posting_meta(&facts(None, 3.0, Some(5.0), Some("서울")), true), "상시 채용 · 경력 3–5년 · 서울");
    assert_eq!(posting_meta(&facts(None, 2.0, None, None), false), "상시 채용 · 경력 2년 이상");
}

#[test]
fn a_found_link_becomes_a_posting_row_with_its_host_anything_else_is_not_a_posting() {
    let found = link_result(
        &LinkPreview::Found {
            posting_id: "p".into(),
            company: "토스".into(),
            title: "서버".into(),
            deadline: None,
            career_min: Some(0.0),
            career_max: None,
            location: Some("서울".into()),
            host: "toss.im".into(),
        },
        KST,
    );
    assert_eq!(
        found,
        LinkResult::Found(PostingRow {
            posting_id: "p".into(),
            company: "토스".into(),
            title: "서버".into(),
            meta: "상시 채용 · 신입 가능 · 서울".into(),
            line: keep_hangul_words("토스 · 서버"),
            host: "toss.im".into(),
        })
    );
    assert_eq!(link_result(&LinkPreview::NotAPosting, KST), LinkResult::NotAPosting);
    let wire = PostingWire {
        id: "p".into(),
        company: "토스".into(),
        title: "서버".into(),
        deadline: Some("2026-12-25".into()),
        career_min: 1.0,
        career_max: Some(3.0),
    };
    assert_eq!(posting_row(&wire, KST).meta, "마감 12월 25일 · 경력 1–3년");
}

#[test]
fn the_limit_view_marks_the_current_plan_and_says_unlimited() {
    let table = LimitTable {
        free: 3.0,
        pro: 10.0,
        ultra: None,
    };
    let copy = limit_copy(&BotLimit {
        plan: "PRO".into(),
        max: Some(10.0),
        used: 10.0,
        table,
    });
    assert_eq!(copy.title, keep_hangul_words("Bot을 10개까지 만들 수 있어요"));
    let row = |plan: &str, value: &str, current| LimitRow {
        plan: plan.into(),
        value: value.into(),
        current,
    };
    assert_eq!(copy.rows, [row("FREE", "3개", false), row("PRO", "10개", true), row("ULTRA", "무제한", false)]);
    let unlimited = limit_copy(&BotLimit {
        plan: "ULTRA".into(),
        max: None,
        used: 1.0,
        table,
    });
    assert_eq!(unlimited.title, keep_hangul_words("Bot을 무제한으로 만들 수 있어요"));
}

fn base() -> ProfileGroupsInput {
    ProfileGroupsInput {
        kind: BotKind::Company,
        has_posting: true,
        deadline: Some(KST.date(2026, 12, 25)),
        fit_score: Some(82.0),
        material_count: Some(4.0),
        company_count: 0.0,
        allowed_count: 2.0,
        schedule_count: Some(1.0),
    }
}

fn ids(groups: &[Vec<ProfileRow>]) -> Vec<Vec<ProfileRowId>> {
    groups.iter().map(|g| g.iter().map(|r| r.id).collect()).collect()
}

#[test]
fn a_company_bot_lists_facts_documents_preferences_and_delete() {
    use ProfileRowId::*;
    assert_eq!(
        ids(&profile_groups(&base())),
        [vec![Posting, Fit], vec![Materials, Allowed], vec![Schedules, Color, Notify], vec![Delete]]
    );
}

#[test]
fn the_push_bot_has_companies_instead_of_color_and_delete() {
    use ProfileRowId::*;
    let push = ProfileGroupsInput {
        kind: BotKind::Push,
        has_posting: false,
        fit_score: None,
        material_count: None,
        allowed_count: 0.0,
        company_count: 3.0,
        ..base()
    };
    assert_eq!(ids(&profile_groups(&push)), [vec![Companies], vec![Schedules, Notify]]);
}

#[test]
fn rows_the_server_cannot_fill_yet_are_left_out() {
    use ProfileRowId::*;
    let sparse = ProfileGroupsInput {
        fit_score: None,
        material_count: None,
        allowed_count: 0.0,
        schedule_count: None,
        ..base()
    };
    assert_eq!(ids(&profile_groups(&sparse)), [vec![Posting], vec![Color, Notify], vec![Delete]]);
}

#[test]
fn values_read_like_fo_mobile() {
    let rows: Vec<ProfileRow> = profile_groups(&base()).into_iter().flatten().collect();
    let value = |id| rows.iter().find(|r| r.id == id).unwrap().value.clone();
    assert_eq!(value(ProfileRowId::Posting), "12월 25일 마감");
    assert_eq!(value(ProfileRowId::Materials), "4개");
    assert_eq!(deadline_value(None), "상시 채용");
}

fn detail(edit: impl FnOnce(&mut c::BotDetail)) -> c::BotDetail {
    let mut d = c::BotDetail {
        bot: with(|b| {
            b.color = Some(BotColor::Sky);
            b.revision = 1.0;
            b.last_activity_at = "2026-12-02T00:00:00Z".into();
            b.last_message = None;
        }),
        posting: Some(c::BotPosting {
            id: "p1".into(),
            title: "서버 개발자".into(),
            deadline: Some("2026-12-25".into()),
            closed: false,
        }),
        fit: Some(c::BotFit { score: 82.0 }),
        material_count: None,
        allowed_sites: None,
    };
    edit(&mut d);
    d
}

#[test]
fn allowed_sites_carry_their_date_line_and_kind() {
    let site = |id: &str, host: &str, at: &str, kind: &str| c::AllowedSite {
        id: id.into(),
        host: host.into(),
        allowed_at: at.into(),
        kind: kind.into(),
    };
    let profile = to_profile(
        &detail(|d| {
            d.allowed_sites = Some(vec![
                site("s1", "toss.im", "2026-12-02T09:00:00", "company"),
                site("s2", "a.io", "bad", "other"),
            ])
        }),
        KST,
    )
    .unwrap();
    assert_eq!(
        profile.allowed_sites.unwrap(),
        [AllowedSiteRow {
            id: "s1".into(),
            host: "toss.im".into(),
            line: "12월 2일 허용 · 회사 소개".into()
        }]
    );
    assert_eq!(profile.posting.unwrap().deadline.unwrap().day, 25);
}

#[test]
fn missing_counts_stay_null_until_the_server_sends_them() {
    let profile = to_profile(&detail(|_| {}), KST).unwrap();
    assert_eq!((profile.material_count, profile.allowed_sites), (None, None));
}

#[test]
fn an_unreadable_bot_gives_no_profile() {
    assert_eq!(to_profile(&detail(|d| d.bot.last_activity_at = "x".into()), KST), None);
}

#[test]
fn company_names_are_unique_and_skip_the_push_bot() {
    let b = |id: &str, name: &str, kind| {
        with(|b| {
            b.id = id.into();
            b.kind = kind;
            b.display_name = name.into();
        })
    };
    let bots = to_bots(
        &[
            b("1", "Push Bot", BotKind::Push),
            b("2", "토스", BotKind::Company),
            b("3", "토스", BotKind::Company),
            b("4", "당근", BotKind::Company),
        ],
        KST,
    );
    assert_eq!(company_names(&bots), ["토스", "당근"]);
}

fn shown_home() -> HomeShown {
    let unread = bot_row(&bot(|b| b.unread = true), &now());
    let push = bot_row(
        &bot(|b| {
            b.id = "p".into();
            b.kind = BotKind::Push;
            b.color = None;
        }),
        &now(),
    );
    let other = bot_row(
        &bot(|b| {
            b.id = "b2".into();
            b.display_name = "당근".into();
        }),
        &now(),
    );
    HomeShown {
        push,
        companies: vec![unread, other],
        company_names: vec!["토스".into(), "당근".into()],
        existing: vec![
            Existing {
                posting_id: "p1".into(),
                bot_id: "b1".into(),
            },
            Existing {
                posting_id: "p2".into(),
                bot_id: "b2".into(),
            },
        ],
    }
}

#[test]
fn a_write_shows_on_the_home_before_its_reply() {
    let home = shown_home();
    let read = edit_home(&home, &[BotEdit::Read { id: "b1".into() }]);
    assert_eq!((read.companies[0].unread_dot, read.companies[0].mascot), (false, MascotState::Idle));
    assert_eq!(read.companies[0].a11y, home.companies[0].read_a11y);
    let patched = edit_home(
        &home,
        &[BotEdit::Patch {
            id: "b1".into(),
            muted: Some(true),
            color: Some(BotColor::Red),
        }],
    );
    assert_eq!((patched.companies[0].muted, patched.companies[0].palette.body), (true, "#E5484D"));
    let push = edit_home(
        &home,
        &[BotEdit::Patch {
            id: "p".into(),
            muted: None,
            color: Some(BotColor::Red),
        }],
    );
    assert_eq!(push.push.palette.body, "push.t1");
    let deleted = edit_home(&home, &[BotEdit::Delete { id: "b1".into() }]);
    assert_eq!(deleted.companies.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["b2"]);
    assert_eq!((deleted.company_names.clone(), deleted.existing.len()), (vec!["당근".to_string()], 1));
}

#[test]
fn a_write_shows_on_the_profile_before_its_reply() {
    let profile = ProfileShown {
        id: "b1".into(),
        push: false,
        muted: false,
        color_name: "teal".into(),
        palette: palette_of(Some(BotColor::Teal)),
        sites: vec![Site { host: "a.io".into() }, Site { host: "toss.im".into() }],
    };
    let edited = edit_profile(
        &profile,
        &[
            BotEdit::Patch {
                id: "b1".into(),
                muted: Some(true),
                color: Some(BotColor::Blue),
            },
            BotEdit::Read { id: "b1".into() },
        ],
    );
    assert_eq!((edited.muted, edited.color_name.as_str(), edited.palette.body), (true, "blue", "#3B82F6"));
    assert_eq!(without_site(&profile, "a.io").sites, [Site { host: "toss.im".into() }]);
    assert_eq!(color_a11y(0), "색 1");
}

mod errors {
    use serde_json::{json, Value as Json};

    use crate::shared::api::errors::{failure_from, network_failure, ApiFailure};
    use crate::features::bots::{bot_error_copy, bot_error_kind, bot_reply_of, BotErrorKind, BotReply};

    fn failure(status: u16, code: &str, details: Option<Json>) -> ApiFailure {
        failure_from(
            status,
            Some(&json!({ "error": { "code": code, "message": "x", "details": details } })),
            "request failed",
        )
    }

    #[test]
    fn codes_map_to_kinds() {
        assert_eq!(bot_error_kind(Some(&failure(403, "BOT_LIMIT", None))), BotErrorKind::Limit);
        assert_eq!(bot_error_kind(Some(&failure(409, "REVISION_CONFLICT", None))), BotErrorKind::Conflict);
        assert_eq!(bot_error_kind(Some(&failure(403, "DEFAULT_BOT_PROTECTED", None))), BotErrorKind::Protected);
        assert_eq!(bot_error_kind(None), BotErrorKind::Other);
    }

    #[test]
    fn a_limit_error_names_the_plan_and_count_when_the_server_sends_them() {
        let named = failure(403, "BOT_LIMIT", Some(json!({ "plan": "FREE", "limit": 3 })));
        assert_eq!(bot_error_copy(Some(&named)).body, "FREE에서는 회사 Bot을 3개까지 만들 수 있어요.");
        assert_eq!(
            bot_error_copy(Some(&failure(403, "BOT_LIMIT", None))).body,
            "플랜에서 만들 수 있는 회사 Bot 수에 도달했어요."
        );
    }

    #[test]
    fn a_refusal_and_a_dropped_connection_both_become_a_reply() {
        let reply = |code: &str, title: &str, body: &str| BotReply {
            ok: false,
            code: code.into(),
            title: title.into(),
            body: body.into(),
        };
        assert_eq!(
            bot_reply_of(Some(&failure(409, "REVISION_CONFLICT", None))),
            reply("REVISION_CONFLICT", "다시 열어 주세요", "다른 곳에서 먼저 바뀌었어요.")
        );
        let plain = |code: &str| reply(code, "처리하지 못했어요", "잠시 뒤에 다시 해 주세요.");
        assert_eq!(bot_reply_of(Some(&network_failure("offline"))), plain("NETWORK_ERROR"));
        assert_eq!(bot_reply_of(Some(&failure(403, "CONSENT_REQUIRED", None))), plain("CONSENT_REQUIRED"));
        assert_eq!(bot_reply_of(None), plain("UNKNOWN"));
    }
}

mod schedules {
    use serde_json::json;

    use crate::shared::api::contract::BotSchedule;
    use crate::shared::api::errors::failure_from;
    use crate::features::bots::{
        hour_label, schedule_body, schedule_error_line, schedule_row, schedule_save_error, schedule_timing, toggled, without_row, ScheduleDraft,
    };

    #[test]
    fn timing_reads_in_korean() {
        assert_eq!(hour_label(0.0), "오전 12시");
        assert_eq!(hour_label(15.0), "오후 3시");
        assert_eq!(schedule_timing("DAILY", 9.0, None), "매일 오전 9시");
        assert_eq!(schedule_timing("WEEKDAYS", 18.0, None), "평일 오후 6시");
        assert_eq!(schedule_timing("WEEKLY", 9.0, Some(1.0)), "매주 월요일 오전 9시");
        assert_eq!(schedule_timing("WEEKLY", 9.0, Some(-0.0)), "매주 일요일 오전 9시");
        for weekday in [1.5, -1.0, 7.0, f64::NAN] {
            assert_eq!(schedule_timing("WEEKLY", 9.0, Some(weekday)), "매주 undefined요일 오전 9시");
        }
    }

    fn schedule() -> BotSchedule {
        BotSchedule {
            id: "1".into(),
            bot_id: "b".into(),
            prompt: "새 공고".into(),
            cadence: "DAILY".into(),
            hour: 9.0,
            weekday: None,
            enabled: true,
            next_run_at: String::new(),
            last_run_at: None,
            last_error: Some("BOT_BUSY".into()),
        }
    }

    #[test]
    fn last_run_errors_say_why() {
        assert_eq!(schedule_error_line(None), "");
        assert_eq!(schedule_error_line(Some("BOT_BUSY")), "Bot이 다른 일을 하고 있어서 이번에는 건너뛰었어요");
        assert_eq!(schedule_error_line(Some("X")), "지난번에 실행하지 못했어요");
        assert_ne!(schedule_row(&schedule()).error, "");
    }

    #[test]
    fn a_draft_needs_text_within_the_limit_and_sends_a_weekday_only_for_weekly() {
        let draft = |prompt: &str, cadence: &str, weekday| ScheduleDraft {
            prompt: prompt.into(),
            cadence: cadence.into(),
            hour: 9.0,
            weekday,
        };
        assert_eq!(schedule_body(&draft("  ", "DAILY", 1.0)), None);
        assert_eq!(schedule_body(&draft(&"a".repeat(501), "DAILY", 1.0)), None);
        assert_eq!(
            schedule_body(&draft(" 새 공고 ", "DAILY", 1.0)),
            Some(json!({ "prompt": "새 공고", "cadence": "DAILY", "hour": 9 }))
        );
        assert_eq!(
            schedule_body(&draft("x", "WEEKLY", 3.0)),
            Some(json!({ "prompt": "x", "cadence": "WEEKLY", "hour": 9, "weekday": 3 }))
        );
    }

    #[test]
    fn save_errors_use_the_server_limit_else_a_default() {
        let fail = |code: &str, details| {
            failure_from(
                403,
                Some(&json!({ "error": { "code": code, "message": "m", "details": details } })),
                "request failed",
            )
        };
        assert_eq!(
            schedule_save_error(Some(&fail("SCHEDULE_LIMIT", json!({ "limit": 3 })))),
            "예약은 3개까지 만들 수 있어요"
        );
        assert_eq!(schedule_save_error(Some(&fail("SCHEDULE_LIMIT", json!(null)))), "예약은 5개까지 만들 수 있어요");
        assert_eq!(
            schedule_save_error(Some(&fail("CONSENT_REQUIRED", json!(null)))),
            "Bot을 쓰려면 동의가 필요해요"
        );
        assert_eq!(schedule_save_error(None), "예약하지 못했어요. 잠시 뒤에 다시 해 주세요.");
    }

    #[test]
    fn a_schedule_toggles_or_leaves_before_its_reply() {
        let rows = vec![schedule_row(&schedule()), schedule_row(&BotSchedule { id: "2".into(), ..schedule() })];
        assert_eq!(toggled(&rows, "2", false).iter().map(|r| r.enabled).collect::<Vec<_>>(), [true, false]);
        assert_eq!(without_row(&rows, "1").iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["2"]);
    }
}

mod notifications {
    use super::KST;
    use crate::shared::api::contract::{AppNotification, NotificationTarget};
    use crate::shared::utils::text::keep_hangul_words;
    use crate::shared::utils::time::Local;
    use crate::features::bots::{bell_label, notification_rows, time_label, unread_count, TargetKind};

    fn now() -> Local {
        KST.parse("2026-12-03T15:00:00").unwrap()
    }

    fn n(id: &str, created_at: &str) -> AppNotification {
        AppNotification {
            id: id.into(),
            notification_type: "AI_DONE".into(),
            title: "토스 Bot".into(),
            body: "작업을 마쳤어요".into(),
            target: NotificationTarget {
                kind: "bot".into(),
                id: "b1".into(),
            },
            read_at: None,
            created_at: created_at.into(),
        }
    }

    fn to(id: &str, kind: &str, target: &str) -> AppNotification {
        AppNotification {
            target: NotificationTarget {
                kind: kind.into(),
                id: target.into(),
            },
            ..n(id, "2026-12-03T14:50:00")
        }
    }

    #[test]
    fn rows_group_by_day_with_the_first_of_each_group_marked() {
        let rows = notification_rows(
            &[
                n("1", "2026-12-03T14:50:00"),
                n("2", "2026-12-03T09:00:00"),
                n("3", "2026-12-01T09:00:00"),
                n("4", "2026-11-01T09:00:00"),
            ],
            &now(),
        );
        let got: Vec<(&str, &str, bool)> = rows.iter().map(|r| (r.id.as_str(), r.group.as_str(), r.group_start)).collect();
        assert_eq!(got, [("1", "오늘", true), ("2", "오늘", false), ("3", "이번 주", true), ("4", "이전", true)]);
    }

    #[test]
    fn rows_carry_the_route_a_tap_opens_or_the_posting_that_leaves_the_app() {
        let rows = notification_rows(
            &[
                to("1", "bot", "b1"),
                to("2", "posting", "p9"),
                to("3", "post", "x"),
                to("4", "conversation", "c"),
            ],
            &now(),
        );
        let got: Vec<(TargetKind, &str, &str)> = rows.iter().map(|r| (r.target_kind, r.target_id.as_str(), r.path.as_str())).collect();
        assert_eq!(
            got,
            [
                (TargetKind::Route, "", "/bots/b1"),
                (TargetKind::Posting, "p9", ""),
                (TargetKind::None, "", ""),
                (TargetKind::Route, "", "/")
            ]
        );
    }

    #[test]
    fn a_deadline_notification_gets_the_fixed_title_and_unread_ones_are_spoken_first() {
        let deadline = AppNotification {
            notification_type: "DEADLINE".into(),
            ..to("1", "posting", "p")
        };
        let row = notification_rows(&[deadline], &now()).remove(0);
        assert_eq!(row.title, keep_hangul_words("마감 임박 공고"));
        assert_eq!(row.a11y, "안 읽음, 마감 임박 공고, 작업을 마쳤어요, 10분 전");
        assert_eq!(row.target_kind, TargetKind::Posting);
    }

    #[test]
    fn time_labels_and_bell_label() {
        assert_eq!(time_label("2026-12-03T09:05:00", &now()), "오전 9:05");
        assert_eq!(time_label("2026-12-02T09:05:00", &now()), "어제");
        assert_eq!(time_label("2026-11-20T09:05:00", &now()), "11월 20일");
        let read = AppNotification {
            read_at: Some("2026-12-03T14:55:00".into()),
            ..n("2", "2026-12-03T14:50:00")
        };
        assert_eq!(unread_count(&[n("1", "2026-12-03T14:50:00"), read]), 1);
        assert_eq!(bell_label(0), "알림");
        assert_eq!(bell_label(2), "알림 2개");
    }
}
