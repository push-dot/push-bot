use crate::features::my::*;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::time::Zone;
use serde_json::json;

const CREDIT: f64 = 6000.0;
const KST: Zone = Zone::new(540);

fn later() -> String {
    catalog_text("ko", "my.reply.later", &[])
}

fn fail(status: u16, code: &str, kind: ErrorKind) -> ApiFailure {
    ApiFailure {
        kind,
        status,
        code: code.into(),
        message: code.into(),
        user_message: None,
        details: None,
    }
}

fn reply(failure: Option<&ApiFailure>) -> Reply {
    reply_for_in("ko", failure, "my.reply.later", "my.reply.later")
}

#[test]
fn percent_rounds_credits_and_clamps_to_0_100() {
    assert_eq!(usage_percent(30.0 * CREDIT, 100.0 * CREDIT), 30.0);
    assert_eq!(usage_percent(150.0 * CREDIT, 100.0 * CREDIT), 100.0);
    assert_eq!(usage_percent(-5.0 * CREDIT, 100.0 * CREDIT), 0.0);
}

#[test]
fn a_plan_without_monthly_credits_has_no_percent() {
    assert_eq!(usage_percent(0.0, 0.0), -1.0);
}

#[test]
fn credit_numbers_carry_their_unit_and_thousands() {
    assert_eq!(credits_text(0.0), "0 크레딧");
    assert_eq!(credits_text(6_000.0 * 1_500.0), "1,500 크레딧");
    assert_eq!(credits_text(6_000.0 * 18_000.0), "18,000 크레딧");
    assert_eq!(credits_text(-6_000.0), "0 크레딧");
    assert_eq!(usage_amount_text(6_000.0 * 630.0, 6_000.0 * 1_500.0), "630 / 1,500 크레딧");
    assert_eq!(usage_amount_text(0.0, 0.0), "");
}

#[test]
fn a_use_below_one_credit_says_so_instead_of_zero() {
    for micro in [1.0, 5_999.0] {
        assert_eq!(credits_text_in("ko", micro), "1크레딧 미만");
        assert_eq!(credits_text_in("en", micro), "Less than 1 credit");
    }
    assert_eq!(credits_text_in("ko", 0.0), "0 크레딧");
    assert_eq!(credits_text_in("en", 0.0), "0 credits");
    assert_eq!(credits_text_in("ko", 6_000.0), "1 크레딧");
    assert_eq!(credits_text_in("en", 6_000.0), "1 credit");
    assert_eq!(credits_text_in("ko", 6_001.0), "1 크레딧");
    assert_eq!(credits_text_in("en", 6_001.0), "1 credit");
    assert_eq!(credits_text_in("ko", 11_999.0), "2 크레딧");
    assert_eq!(credits_text_in("en", 11_999.0), "2 credits");
    assert_eq!(credits_text_in("ko", f64::NAN), "0 크레딧");
    assert_eq!(credits_text_in("en", -1.0), "0 credits");
    assert_eq!(usage_amount_text(2_000.0, 6_000.0), "1크레딧 미만 / 1 크레딧");
    assert_eq!(usage_amount_text_in("en", 2_000.0, 6_000.0), "Less than 1 credit / 1 credit");
    assert_eq!(usage_amount_text(2_000.0, 5_999.0), "1크레딧 미만 / 1 크레딧");
    assert_eq!(usage_amount_text_in("en", 2_000.0, 5_999.0), "Less than 1 credit / 1 credit");
    assert_eq!(usage_amount_text(-1.0, 6_000.0), "0 / 1 크레딧");
    assert_eq!(usage_amount_text(f64::NAN, 6_000.0), "0 / 1 크레딧");
}

#[test]
fn three_uses_of_2000_micro_are_one_credit_after_one_rounding() {
    let bucket = |settled: f64| UsageBucket {
        start: "2026-12-01T00:00:00Z".into(),
        models: vec![UsageModel {
            model: "gpt-5".into(),
            input_tokens: 0.0,
            output_tokens: 0.0,
            settled_micro_credits: settled,
            managed: false,
        }],
        settled_micro_credits: settled,
        write_off_micro_credits: 0.0,
        total_micro_credits: settled,
    };
    let models = aggregate_models(&[bucket(2_000.0), bucket(2_000.0), bucket(2_000.0)]);
    assert_eq!((models.len(), models[0].settled_micro_credits), (1, 6_000.0));
    assert_eq!(credits_text_in("ko", models[0].settled_micro_credits), "1 크레딧");
    assert_eq!(credits_text_in("en", models[0].settled_micro_credits), "1 credit");
}

#[test]
fn the_percent_divides_micro_amounts_before_rounding() {
    assert_eq!(usage_percent(2_000.0, 6_000.0), 33.0);
    assert_eq!(usage_percent(1_000.0, 6_000.0), 17.0);
    let rows = usage_by_bot(
        "en",
        &BillingLike {
            plan: Some(PlanKey::Pro),
            monthly_micro_credits: 6_000.0,
            usage_by_bot: Some(vec![BotUsageWire {
                id: "b".into(),
                name: "Bot A".into(),
                used_micro_credits: 2_000.0,
            }]),
            ..BillingLike::default()
        },
    );
    assert_eq!(rows[0].used, "Less than 1 credit");
    assert_eq!(rows[0].percent, 33.0);
}

#[test]
fn topup_text_names_purchased_credits_and_hides_zero() {
    assert_eq!(topup_text(0.0), "");
    assert_eq!(topup_text(-6_000.0), "");
    assert_eq!(topup_text(6_000.0 * 1_500.0), "구매한 크레딧 1,500");
    assert_eq!(topup_text(6_000.0 * 18_000.0), "구매한 크레딧 18,000");
}

#[test]
fn a_purchased_balance_below_one_credit_says_so_and_rounds_down() {
    assert_eq!(topup_text_in("ko", 0.0), "");
    assert_eq!(topup_text_in("en", 0.0), "");
    for micro in [1.0, 5_999.0] {
        assert_eq!(topup_text_in("ko", micro), "구매한 크레딧 1 미만");
        assert_eq!(topup_text_in("en", micro), "Purchased credits: less than 1");
    }
    assert_eq!(topup_text_in("ko", 6_000.0), "구매한 크레딧 1");
    assert_eq!(topup_text_in("en", 6_000.0), "Purchased credits: 1");
    assert_eq!(topup_text_in("ko", 6_001.0), "구매한 크레딧 1");
    assert_eq!(topup_text_in("en", 6_001.0), "Purchased credits: 1");
    assert_eq!(topup_text_in("ko", 11_999.0), "구매한 크레딧 1");
    assert_eq!(topup_text_in("en", 11_999.0), "Purchased credits: 1");
}

#[test]
fn the_usage_period_names_the_plan_only_when_there_is_one() {
    assert_eq!(usage_plan_text("PRO"), "PRO · 이번 달");
    assert_eq!(usage_plan_text(""), "이번 달");
}

#[test]
fn per_bot_percent_follows_the_same_total() {
    let usage = |name: &str, used| {
        Some(vec![BotUsageWire {
            id: "b".into(),
            name: name.into(),
            used_micro_credits: used,
        }])
    };
    let rows = usage_by_bot(
        "ko",
        &BillingLike {
            plan: Some(PlanKey::Pro),
            monthly_micro_credits: 100.0 * CREDIT,
            usage_by_bot: usage("Bot A", 25.0 * CREDIT),
            ..BillingLike::default()
        },
    );
    assert_eq!(
        rows,
        [BotUsage {
            name: "Bot A".into(),
            used: "25 크레딧".into(),
            percent: 25.0
        }]
    );
    let free = BillingLike {
        plan: Some(PlanKey::Free),
        usage_by_bot: usage("x", 1.0),
        ..BillingLike::default()
    };
    assert!(usage_by_bot("ko", &free).is_empty());
}

#[test]
fn tenure_refill_and_day_text() {
    assert_eq!(tenure_text(Some(3.0)), "3년차");
    assert_eq!(tenure_text(None), "연차");
    assert_eq!(tenure_text(Some(-0.0)), "0년차");
    assert_eq!(tenure_text(Some(1.5)), "1.5년차");
    assert_eq!(tenure_text_in("ko", Some(1.0)), "1년차");
    assert_eq!(tenure_text_in("en", Some(1.0)), "1 yr");
    assert_eq!(tenure_text_in("en", Some(3.0)), "3 yrs");
    assert_eq!(month_day_text(Some("2026-12-05T00:00:00"), KST), "12월 5일");
    assert_eq!(month_day_text(None, KST), "");
    assert_eq!(refill_text("12월 5일"), "12월 5일에 다시 채워져요.");
    assert_eq!(refill_text(""), "");
}

#[test]
fn ago_text_reads_minutes_hours_then_yesterday() {
    let now = KST.parse("2026-12-03T12:00:00Z").unwrap().ms;
    assert_eq!(ago_text_in("ko", "2026-12-03T11:59:30Z", now, KST), "방금");
    assert_eq!(ago_text_in("ko", "2026-12-03T11:30:00Z", now, KST), "30분 전");
    assert_eq!(ago_text_in("ko", "2026-12-03T09:00:00Z", now, KST), "3시간 전");
    assert_eq!(ago_text_in("ko", "2026-12-02T10:00:00Z", now, KST), "어제");
    assert_eq!(ago_text_in("en", "2026-12-03T11:30:00Z", now, KST), "30m ago");
}

#[test]
fn google_status_maps_to_a_display_state_and_unknown_is_safe() {
    assert_eq!(google_link_state("CONNECTED"), GoogleLinkState::Connected);
    assert_eq!(google_link_state("DISCONNECTED"), GoogleLinkState::Disconnected);
    assert_eq!(google_link_state("DISABLED"), GoogleLinkState::Disconnected);
    assert_eq!(google_link_state("NEEDS_REAUTH"), GoogleLinkState::Reauth);
    assert_eq!(google_link_state("SOMETHING_NEW"), GoogleLinkState::Unknown);
    assert_eq!(GoogleLinkState::Connected.text(), "연결됨");
    assert_eq!(GoogleLinkState::CalendarOnly.text(), "캘린더만 연결됨");
    assert_eq!(GoogleLinkState::GmailOnly.text(), "Gmail만 연결됨");
    assert_eq!(GoogleLinkState::Disconnected.text(), "연결 안 됨");
    assert_eq!(GoogleLinkState::Reauth.text(), "다시 연결 필요");
    assert_eq!(GoogleLinkState::Unknown.text(), "확인할 수 없어요");
}

#[test]
fn google_status_reads_consent_required_true_false_and_missing() {
    let base =
        json!({ "enabled": true, "connected": true, "gmailStatus": "CONNECTED", "calendarStatus": "CONNECTED", "needsReauth": false, "lastSyncedAt": null });
    let mut present = base.clone();
    present["consentRequired"] = json!(true);
    assert!(google_integration(&present).consent_required);
    let mut absent = base.clone();
    absent["consentRequired"] = json!(false);
    assert!(!google_integration(&absent).consent_required);
    assert!(!google_integration(&base).consent_required);
}

#[test]
fn google_connection_state_prefers_reauth_then_unknown() {
    let wire = |gmail: &str, calendar: &str, needs_reauth: bool, connected: bool| GoogleIntegrationWire {
        enabled: true,
        connected,
        gmail_status: gmail.into(),
        calendar_status: calendar.into(),
        needs_reauth,
        last_synced_at: None,
        consent_required: false,
        consent_version: String::new(),
    };
    assert_eq!(
        google_connection_state(&wire("CONNECTED", "CONNECTED", false, true)),
        GoogleLinkState::Connected
    );
    assert_eq!(
        google_connection_state(&wire("CONNECTED", "CONNECTED", false, false)),
        GoogleLinkState::Disconnected
    );
    assert_eq!(
        google_connection_state(&wire("DISCONNECTED", "CONNECTED", false, true)),
        GoogleLinkState::CalendarOnly
    );
    assert_eq!(
        google_connection_state(&wire("CONNECTED", "DISCONNECTED", false, true)),
        GoogleLinkState::GmailOnly
    );
    assert_eq!(
        google_connection_state(&wire("CONNECTED", "NEEDS_REAUTH", false, true)),
        GoogleLinkState::Reauth
    );
    assert_eq!(google_connection_state(&wire("CONNECTED", "CONNECTED", true, true)), GoogleLinkState::Reauth);
    assert_eq!(
        google_connection_state(&wire("CONNECTED", "SOMETHING_NEW", false, true)),
        GoogleLinkState::Unknown
    );
}

#[test]
fn a_disabled_gmail_status_leaves_the_calendar_state_to_decide() {
    let wire = |gmail: &str, calendar: &str, needs_reauth: bool, connected: bool| GoogleIntegrationWire {
        enabled: true,
        connected,
        gmail_status: gmail.into(),
        calendar_status: calendar.into(),
        needs_reauth,
        last_synced_at: None,
        consent_required: false,
        consent_version: String::new(),
    };
    assert_eq!(google_connection_state(&wire("DISABLED", "CONNECTED", false, true)), GoogleLinkState::Connected);
    assert_eq!(
        google_connection_state(&wire("DISABLED", "DISCONNECTED", false, true)),
        GoogleLinkState::Disconnected
    );
    assert_eq!(google_connection_state(&wire("DISABLED", "NEEDS_REAUTH", false, true)), GoogleLinkState::Reauth);
    assert_eq!(
        google_connection_state(&wire("CONNECTED", "DISCONNECTED", false, true)),
        GoogleLinkState::GmailOnly
    );
}

#[test]
fn google_synced_text_prefixes_the_relative_time() {
    let now = KST.parse("2026-12-03T12:00:00Z").unwrap().ms;
    assert_eq!(google_synced_text(Some("2026-12-03T09:00:00Z"), now, KST), "마지막 동기화 3시간 전");
    assert_eq!(google_synced_text(None, now, KST), "");
    assert_eq!(google_synced_text(Some(""), now, KST), "");
}

fn career(role: &str, ended_on: Option<&str>) -> Career {
    Career {
        company: String::new(),
        role: role.into(),
        started_on: None,
        ended_on: ended_on.map(str::to_string),
        description: String::new(),
    }
}

#[test]
fn current_role_is_the_open_career_else_the_headline() {
    assert_eq!(current_role("H", &[career("old", Some("2020-01")), career("now", None)]), "now");
    assert_eq!(current_role("H", &[]), "H");
}

#[test]
fn skills_are_trimmed_and_unique() {
    assert_eq!(skills_from_text("React, Go,\nreact, , Go"), ["React", "Go", "react"]);
}

#[test]
fn national_and_e164_forms_map_to_e164() {
    assert_eq!(to_e164("010-1234-5678"), "+821012345678");
    assert_eq!(to_e164("+821012345678"), "+821012345678");
    assert_eq!(to_e164("02-123-4567"), "");
}

#[test]
fn maps_push_be_codes_to_copy() {
    assert!(reply(Some(&fail(403, "REAUTH_REQUIRED", ErrorKind::Forbidden))).error.contains("10분"));
    assert_eq!(
        reply(Some(&fail(409, "INVITE_LIMIT", ErrorKind::Conflict))).error,
        "초대 링크를 모두 만들었어요."
    );
    assert!(reply(Some(&fail(0, "NETWORK_ERROR", ErrorKind::Network))).error.contains("네트워크"));
    assert!(!reply(Some(&fail(429, "RATE_LIMITED", ErrorKind::RateLimited))).ok);
    assert_eq!(reply(None).error, later());
}

fn draft() -> CareerDraft {
    CareerDraft {
        key: "k".into(),
        company: " A ".into(),
        role: "dev".into(),
        start: "2020.3".into(),
        end: String::new(),
        current: true,
        description: " x ".into(),
    }
}

fn saved(company: &str, start: Option<&str>, end: Option<&str>) -> Career {
    Career {
        company: company.into(),
        role: "dev".into(),
        started_on: start.map(str::to_string),
        ended_on: end.map(str::to_string),
        description: String::new(),
    }
}

#[test]
fn parses_year_and_month() {
    assert_eq!(parse_ym("2024.02"), "2024-02");
    assert_eq!(parse_ym("2024-2"), "2024-02");
    assert_eq!(parse_ym("2024.13"), "");
    assert_eq!(parse_ym("24.02"), "");
    assert_eq!(parse_ym("03/2020"), "2020-03");
    assert_eq!(parse_ym("3/2020"), "2020-03");
    assert_eq!(parse_ym("3.2020"), "2020-03");
    assert_eq!(parse_ym("13/2020"), "");
}

#[test]
fn a_draft_becomes_a_career_or_none_when_incomplete_or_reversed() {
    assert_eq!(
        to_career(&draft()),
        Some(Career {
            company: "A".into(),
            role: "dev".into(),
            started_on: Some("2020-03-01".into()),
            ended_on: None,
            description: "x".into()
        })
    );
    let sent = to_career(&CareerDraft {
        current: false,
        end: "2024.02".into(),
        ..draft()
    })
    .unwrap();
    assert_eq!(sent.started_on.as_deref(), Some("2020-03-01"));
    assert_eq!(sent.ended_on.as_deref(), Some("2024-02-29"));
    assert_eq!(
        to_career(&CareerDraft {
            current: false,
            end: "2019.01".into(),
            ..draft()
        }),
        None
    );
    assert_eq!(
        to_career(&CareerDraft {
            current: false,
            end: String::new(),
            ..draft()
        }),
        None
    );
    assert_eq!(to_career(&CareerDraft { role: " ".into(), ..draft() }), None);
    assert_eq!(
        careers_from_drafts(&[
            draft(),
            CareerDraft {
                company: String::new(),
                ..draft()
            }
        ]),
        None
    );
}

#[test]
fn round_trip_keeps_the_period_text() {
    let c = saved("A", Some("2020-03-01"), Some("2021-04-30"));
    assert_eq!(career_period(c.started_on.as_deref(), c.ended_on.as_deref()), "2020.03 – 2021.04");
    assert_eq!(to_career_draft(&c, 0).start, "2020.03");
    assert_eq!(to_career(&to_career_draft(&c, 0)), Some(c.clone()));
    assert_eq!(career_period_in("en", c.started_on.as_deref(), c.ended_on.as_deref()), "03/2020 – 04/2021");
    assert_eq!(career_period_in("en", Some("2020-03-01"), None), "03/2020 – Present");
    let kept = saved("A", Some("2023-03-15"), Some("2024-02-10"));
    assert_eq!(to_career(&to_career_draft_in("en", &kept, 0)), Some(kept));
}

#[test]
fn a_null_start_reads_as_empty_a_new_row_still_asks_for_it() {
    let c = saved("A", None, None);
    assert_eq!(career_period(None, None), "현재");
    assert_eq!(career_period(None, Some("2024-02-10")), "– 2024.02");
    for language in ["ko", "en"] {
        assert_eq!(ym_text_in(language, Some("2020")), "2020");
        assert_eq!(ym_text_in(language, Some("202")), "202");
        assert_eq!(ym_text_in(language, Some("이천이십")), "이천이십");
    }
    assert_eq!(to_career_draft(&c, 0).start, "");
    assert_eq!(
        to_career(&CareerDraft {
            key: "new-0".into(),
            ..to_career_draft(&c, 0)
        }),
        None
    );
}

#[test]
fn a_saved_row_with_no_start_saves_without_one_a_row_that_had_a_start_cannot_drop_it() {
    let c = saved("A", None, None);
    assert_eq!(to_career(&to_career_draft(&c, 0)), Some(c.clone()));
    assert_eq!(
        to_career(&CareerDraft {
            start: "2020.03".into(),
            ..to_career_draft(&c, 0)
        })
        .unwrap()
        .started_on
        .as_deref(),
        Some("2020-03-01")
    );
    let had_start = saved("A", Some("2020-03-01"), None);
    assert_eq!(
        to_career(&CareerDraft {
            start: String::new(),
            ..to_career_draft(&had_start, 0)
        }),
        None
    );
}

#[test]
fn a_row_left_alone_saves_the_dates_it_had() {
    let s = saved("A", Some("2023-03-15"), Some("2024-02-10"));
    assert_eq!(careers_from_drafts(&[to_career_draft(&s, 0)]), Some(vec![s]));
}

#[test]
fn a_month_changed_gets_the_first_or_last_day_a_moved_row_keeps_its_own_saved_day() {
    let s = saved("A", Some("2023-03-15"), Some("2024-02-10"));
    let other = saved("B", Some("2019-05-20"), None);
    let drafts = [
        to_career_draft(&other, 1),
        CareerDraft {
            end: "2024.03".into(),
            ..to_career_draft(&s, 0)
        },
    ];
    assert_eq!(
        careers_from_drafts(&drafts),
        Some(vec![
            other,
            Career {
                ended_on: Some("2024-03-31".into()),
                ..s
            }
        ])
    );
}

#[test]
fn a_draft_judges_its_own_row_however_the_profile_has_changed_since() {
    let s = saved("A", Some("2023-03-15"), Some("2024-02-10"));
    let d = to_career_draft(&s, 5);
    assert_eq!(
        to_career(&CareerDraft {
            key: d.key.replace("-5:", "-0:"),
            ..d
        }),
        Some(s)
    );
}

#[test]
fn tenure_is_whole_years_0_20_empty_clears_anything_else_is_refused() {
    assert_eq!(parse_tenure(""), Tenure::Clear);
    assert_eq!(parse_tenure("3"), Tenure::Years(3.0));
    assert_eq!(parse_tenure("20"), Tenure::Years(20.0));
    assert_eq!(parse_tenure("3.5"), Tenure::Invalid);
    assert_eq!(parse_tenure("21"), Tenure::Invalid);
    assert_eq!(parse_tenure("abc"), Tenure::Invalid);
}

#[test]
fn invalid_means_the_code_is_wrong_only_where_the_caller_says_so() {
    let invalid = fail(400, "X", ErrorKind::Invalid);
    assert_eq!(reply(Some(&invalid)).error, later());
    assert!(reply_for_in("ko", Some(&invalid), "my.reply.later", "auth.otp.invalid")
        .error
        .contains("인증번호"));
    assert!(reply_for_in("ko", None, "my.reply.deleteFailed", "my.reply.later").error.contains("탈퇴"));
    assert!(reply(Some(&fail(422, "PHONE_MISSING", ErrorKind::Invalid))).error.contains("전화번호"));
}

#[test]
fn fits_push_be_50_skills_of_40_characters() {
    assert!(skills_fit(&vec!["a".repeat(40); 50]));
    assert!(!skills_fit(&(0..51).map(|i| format!("s{i}")).collect::<Vec<_>>()));
    assert!(!skills_fit(&["a".repeat(41)]));
}

#[test]
fn a_skills_list_push_be_refuses_says_the_limits() {
    assert!(reply(Some(&fail(422, "SKILLS_INVALID", ErrorKind::Invalid))).error.contains("50개"));
}

#[test]
fn the_paid_terms_row_opens_the_paid_terms_sheet() {
    assert_eq!(crate::features::billing::PAID_TERMS_URL, "https://push.devcyjoon.tech/paid-terms");
    let home = include_str!("../components/home.contract");
    assert!(home.contains("MyRowButton(label=t(\"my.paidTerms\"), first=false, testId=\"my-paid\", press=open(legalPath(\"paidTerms\")))"));
}

#[test]
fn the_account_row_does_not_claim_a_login_method_the_api_does_not_send() {
    let home = include_str!("../components/home.contract");
    assert!(!home.contains("전화번호로 로그인"));
    assert!(!home.contains("my-account-login"));
}

#[test]
fn the_invite_sheet_shows_and_shares_the_server_address_and_builds_none() {
    let sheet = include_str!("../components/invite_sheet.contract");
    assert!(sheet.contains("text linkUrl"));
    assert!(sheet.contains("text=t(\"invite.shareText\", url=linkUrl)"));
    assert!(!sheet.contains("https://"));
}

#[test]
fn a_bot_use_below_one_credit_says_so_instead_of_zero() {
    let billing = BillingLike {
        monthly_micro_credits: 6_000.0,
        usage_by_bot: Some(vec![BotUsageWire {
            id: "b1".into(),
            name: "이력서 Bot".into(),
            used_micro_credits: 2_400.0,
        }]),
        ..Default::default()
    };
    let rows = usage_by_bot("ko", &billing);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].used, "1크레딧 미만");
}
