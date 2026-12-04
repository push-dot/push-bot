use exact_runner::{DataError, Store, Value};
use serde_json::{json, Value as Json};

use super::purchases::{Purchases, Settle, Settled};
use super::read;
use crate::app::App;
use crate::auth::entry::{AccountDeleted, SignOut};
use crate::auth::sources::failed as data_failed;
use crate::contract::read::{list, opt_text, text as json_text};
use crate::features::billing::{deferred_notice, payments_open, plan_view, Footer, BILLING_FAILED};
use crate::domain::bot_access::{status_of, BotAccessStatus};
use crate::domain::errors::{ApiFailure, ErrorKind};
use crate::features::me::{
    ago_text, career_period, careers_from_drafts, count_text, current_role, invites_left_text, month_day_text, parse_tenure, percent_text, refill_text,
    reply_for, skills_fit, skills_from_text, tenure_text, to_career_draft, to_e164, usage_by_bot, usage_line_text, usage_percent, usage_plan_text, CareerDraft,
    Tenure, ACCESS_MODES, DEFAULT_ACCESS_MODE, INVITE_LIMIT, REPLY_CODE_WRONG, REPLY_DELETE_FAILED, REPLY_LATER, TONES,
};
use crate::domain::session::session_of;
use crate::features::me::{
    business_lines, failed_text, marketing_result, support_mail, tone_row_label, FAILED_MARKETING, FAILED_MEMORY_REMOVE, FAILED_MEMORY_UPDATE,
    FAILED_REFERENCE, LANGS, READ_FILES_KEY, THEMES,
};
use crate::domain::text::encode_uri_component;
use crate::features::terms::operator;
use crate::infra::flow::{api, data_of, Flow, Got, Need, Next, Reply};
use crate::infra::http::Method;
use crate::infra::native::purchases;
use crate::infra::runtime::Start;
use crate::infra::seq::Then;
use crate::infra::steps::{Fetch, Fetched, Steps};
use crate::shapes::{self, ContractValue};

pub const SOURCES: [&str; 24] = [
    "meHome",
    "meSetTalk",
    "meBilling",
    "mePlans",
    "meFakeBuy",
    "meAccount",
    "meRecover",
    "meSettle",
    "meMemories",
    "meEditMemory",
    "meRemoveMemory",
    "meClearMemories",
    "meProfile",
    "meSaveProfile",
    "meSaveCareers",
    "meInvites",
    "meCreateInvite",
    "meSettings",
    "meSetReference",
    "meSetMarketing",
    "meSetNotify",
    "meLogout",
    "meSendCode",
    "meDeleteAccount",
];

const NOTIFY_ROWS: [(&str, &str, &str); 5] = [
    ("notifyDeadline", "마감 임박 공고", "북마크한 공고 마감 3일 전"),
    ("notifyOffer", "제안 받음", ""),
    ("notifyComment", "댓글과 답글", ""),
    ("notifyAiDone", "Bot 작업 완료", "앱을 닫아도 끝나면 알려 드려요"),
    ("notifyApplicationStage", "지원 상태 변경", ""),
];

#[derive(Debug, Default)]
pub struct Me {
    pub purchases: Purchases,
}

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn flag(args: &[Value], at: usize) -> bool {
    args.get(at).and_then(Value::as_bool).unwrap_or_default()
}

fn initial_of(name: &str) -> String {
    name.chars().next().map(String::from).unwrap_or_default()
}

fn ok() -> Value {
    shapes::ReplyShapes {
        ok: true,
        error: String::new(),
    }
    .to_value()
}

fn refused(error: String) -> Value {
    shapes::ReplyShapes { ok: false, error }.to_value()
}

fn reply_value(failure: Option<&ApiFailure>, other: &str, invalid: &str) -> Value {
    refused(reply_for(failure, other, invalid).error)
}

fn invalid(code: &str) -> ApiFailure {
    ApiFailure {
        kind: ErrorKind::Invalid,
        status: 422,
        code: code.into(),
        message: code.into(),
        details: None,
    }
}

fn options(rows: &[(&str, &str)]) -> Vec<shapes::MeOption> {
    rows.iter()
        .map(|(key, label)| shapes::MeOption {
            key: (*key).into(),
            label: (*label).into(),
        })
        .collect()
}

fn write(fetch: Fetch, failure: Option<&'static str>) -> Steps {
    Steps::new(vec![fetch], move |_, _, _, got| {
        Ok(match &got[0] {
            Ok(_) => ok(),
            Err(f) => match failure {
                Some(text) => refused(text.into()),
                None => reply_value(Some(f), REPLY_LATER, REPLY_LATER),
            },
        })
    })
}

fn flow(f: impl Flow + 'static) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(f))))
}

fn now_value(value: Value) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Now(value)))
}

fn home(app: &App, store: &Store, got: Vec<Fetched>) -> Result<Value, ApiFailure> {
    let attempt = |at: usize| got[at].clone().ok().flatten();
    let (profile, billing, settings, memories) = (attempt(0), attempt(1), attempt(2), attempt(3));
    if profile.is_none() && billing.is_none() && settings.is_none() {
        return Err(ApiFailure {
            message: "account unavailable".into(),
            ..invalid("ACCOUNT_UNAVAILABLE")
        });
    }
    let _ = app.time_zone(store);
    let name = profile.as_ref().map(|p| json_text(p, "displayName")).unwrap_or_default();
    let billing = billing.map(|b| read::billing(&b));
    let percent = billing
        .as_ref()
        .map_or(-1.0, |b| usage_percent(b.billing.spent_micro_credits, b.billing.monthly_micro_credits));
    let role = profile
        .as_ref()
        .map(|p| current_role(&json_text(p, "headline"), &read::careers(p)))
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| "희망 직무".into());
    Ok(shapes::MeHomeData {
        initial: initial_of(&name),
        name,
        role,
        tenure: tenure_text(profile.as_ref().and_then(read::tenure)),
        plan: billing
            .as_ref()
            .map(|b| b.billing.plan.map_or("FREE", |p| p.as_str()).to_string())
            .unwrap_or_default(),
        usage: if percent < 0.0 { String::new() } else { usage_line_text(percent) },
        tone_key: settings.as_ref().and_then(|s| opt_text(s, "defaultTone")).unwrap_or_else(|| "as_is".into()),
        access_key: settings
            .as_ref()
            .and_then(|s| opt_text(s, "aiAccessMode"))
            .unwrap_or_else(|| DEFAULT_ACCESS_MODE.into()),
        tone_options: options(&TONES),
        access_options: options(&ACCESS_MODES),
        memories: count_text(memories.as_ref().and_then(Json::as_array).map(|m| m.len() as f64)),
    }
    .to_value())
}

fn billing_value(app: &App, store: &Store, got: Fetched) -> Result<Value, ApiFailure> {
    let b = read::billing(&got?.unwrap_or_default());
    let percent = usage_percent(b.billing.spent_micro_credits, b.billing.monthly_micro_credits);
    let plan = b.billing.plan.map_or("FREE", |p| p.as_str());
    Ok(shapes::MeBilling {
        plan: plan.into(),
        has_usage: percent >= 0.0,
        percent: percent.max(0.0),
        percent_text: percent_text(percent.max(0.0)),
        plan_line: usage_plan_text(plan),
        refill: refill_text(&month_day_text(b.billing.credits_refill_at.as_deref(), app.time_zone(store))),
        open: payments_open(&b.billing),
        bots: usage_by_bot(&b.billing)
            .into_iter()
            .map(|u| shapes::MeBotUsage {
                name: u.name,
                percent: percent_text(u.percent),
            })
            .collect(),
    }
    .to_value())
}

fn plans_value(got: Fetched) -> Result<Value, ApiFailure> {
    let view = plan_view(&read::billing(&got?.unwrap_or_default()));
    Ok(shapes::MePlans {
        header: view.header,
        plan: view.plan.as_str().into(),
        open: view.open,
        cards: view
            .cards
            .into_iter()
            .map(|c| shapes::MePlanCard {
                key: c.key.as_str().into(),
                price: c.price,
                badge: c.badge,
                current: c.current,
                buyable: c.buyable,
                item_id: c.item_id,
                features: c.features,
            })
            .collect(),
        footer: match view.footer {
            Footer::Upgrade => "upgrade",
            Footer::UltraActive => "ultraActive",
            Footer::None => "none",
        }
        .into(),
        notice_title: view.notice_title,
        notice_body: view.notice_body,
        manage_url: view.manage_url,
    }
    .to_value())
}

fn profile_value(got: Fetched) -> Result<Value, ApiFailure> {
    let p = got?.unwrap_or_default();
    let name = json_text(&p, "displayName");
    let careers = read::careers(&p);
    let skills = read::skills(&p);
    let tenure = read::tenure(&p);
    Ok(shapes::MeProfile {
        loaded: true,
        initial: initial_of(&name),
        name,
        photo: read::has_avatar(&p),
        headline: json_text(&p, "headline"),
        tenure: tenure_text(tenure),
        tenure_years: tenure.map(|t| crate::domain::number::json_number(t).to_string()).unwrap_or_default(),
        intro: json_text(&p, "intro"),
        skills_text: skills.join(", "),
        skills,
        careers: careers
            .iter()
            .map(|c| shapes::MeCareer {
                role: c.role.clone(),
                company: c.company.clone(),
                period: career_period(c.started_on.as_deref(), c.ended_on.as_deref()),
            })
            .collect(),
        career_drafts: careers
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let d = to_career_draft(c, i);
                shapes::MeCareerDraft {
                    key: d.key,
                    company: d.company,
                    role: d.role,
                    start: d.start,
                    end: d.end,
                    current: d.current,
                    description: d.description,
                }
            })
            .collect(),
    }
    .to_value())
}

fn settings_value(got: Vec<Fetched>) -> Result<Value, ApiFailure> {
    let mut got = got.into_iter();
    let s = got.next().unwrap_or(Ok(None))?.unwrap_or_default();
    let consent = got.next().and_then(|c| c.ok().flatten());
    let profile = got.next().and_then(|p| p.ok().flatten());
    let tone = TONES
        .iter()
        .find(|t| Some(t.0) == s.get("defaultTone").and_then(Json::as_str))
        .unwrap_or(&TONES[0]);
    let locale = LANGS.iter().find(|l| Some(l.0) == s.get("locale").and_then(Json::as_str)).unwrap_or(&LANGS[0]);
    let name = profile.as_ref().map(|p| json_text(p, "displayName")).unwrap_or_default();
    Ok(shapes::MeSettings {
        loaded: true,
        initial: initial_of(&name),
        name,
        profile_public: read::on(&s, "profilePublic"),
        notifications: NOTIFY_ROWS
            .iter()
            .map(|(key, label, sub)| shapes::MeNotify {
                key: (*key).into(),
                label: (*label).into(),
                sub: (*sub).into(),
                on: read::on(&s, key),
            })
            .collect(),
        marketing: consent.as_ref().and_then(|c| c.get("terms")).is_some_and(|t| read::on(t, "marketing")),
        reference: consent.as_ref().is_some_and(|c| read::on(c, "referenceData")),
        read_files: read::on(&s, READ_FILES_KEY),
        locale_key: locale.0.into(),
        locale_label: locale.1.into(),
        locale_options: options(&LANGS),
        theme_options: options(&THEMES),
        tone_key: tone.0.into(),
        tone_label: tone_row_label(tone.1),
        tone_options: options(&TONES),
        support_url: support_mail(operator()),
        business: business_lines(operator()),
    }
    .to_value())
}

fn draft_of(value: &Value) -> Option<CareerDraft> {
    let d = shapes::MeCareerDraft::from_value(value)?;
    Some(CareerDraft {
        key: d.key,
        company: d.company,
        role: d.role,
        start: d.start,
        end: d.end,
        current: d.current,
        description: d.description,
    })
}

struct Phone {
    then: Box<dyn FnMut(String) -> Next + Send>,
    asked: u8,
    failed: Box<dyn Fn(&ApiFailure) -> Next + Send>,
}

impl Flow for Phone {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        self.asked += 1;
        if self.asked == 1 {
            return api(Method::Get, "me/contact", None);
        }
        if self.asked > 2 {
            return match data_of(got) {
                Ok(_) => Next::Done(Reply::Answer(Ok(ok()))),
                Err(f) => (self.failed)(&f),
            };
        }
        match data_of(got) {
            Ok(contact) => {
                let e164 = to_e164(&contact.as_ref().map(|c| json_text(c, "phone")).unwrap_or_default());
                if e164.is_empty() {
                    return (self.failed)(&invalid("PHONE_MISSING"));
                }
                (self.then)(e164)
            }
            Err(f) => (self.failed)(&f),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Delete {
    Contact,
    Verify,
    Remove,
    Forget,
}

struct DeleteAccount {
    code: String,
    step: Delete,
    forget: AccountDeleted,
}

impl Flow for DeleteAccount {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let answer = |v: Value| Next::Done(Reply::Answer(Ok(v)));
        match self.step {
            Delete::Contact if got == Got::Start => api(Method::Get, "me/contact", None),
            Delete::Contact => match data_of(got) {
                Ok(contact) => {
                    let phone = to_e164(&contact.as_ref().map(|c| json_text(c, "phone")).unwrap_or_default());
                    if phone.is_empty() {
                        return answer(reply_value(Some(&invalid("PHONE_MISSING")), REPLY_DELETE_FAILED, REPLY_CODE_WRONG));
                    }
                    self.step = Delete::Verify;
                    api(Method::Post, "auth/phone/verify", Some(json!({ "phone": phone, "code": self.code })))
                }
                Err(f) => answer(reply_value(Some(&f), REPLY_DELETE_FAILED, REPLY_CODE_WRONG)),
            },
            Delete::Verify => match data_of(got).and_then(|v| session_of(&v.unwrap_or_default(), now)) {
                Ok(session) => {
                    let _ = app.auth.sessions.save(store, &session);
                    self.step = Delete::Remove;
                    api(Method::Delete, "me", None)
                }
                Err(f) => answer(reply_value(Some(&f), REPLY_DELETE_FAILED, REPLY_CODE_WRONG)),
            },
            Delete::Remove => match data_of(got) {
                Ok(_) => {
                    self.step = Delete::Forget;
                    match self.forget.step(app, store, now, Got::Start) {
                        Next::Done(_) => answer(ok()),
                        need => need,
                    }
                }
                Err(f) => answer(reply_value(Some(&f), REPLY_DELETE_FAILED, REPLY_LATER)),
            },
            Delete::Forget => match self.forget.step(app, store, now, got) {
                Next::Done(_) => answer(ok()),
                need => need,
            },
        }
    }
}

fn settle_reply(reply: Reply) -> Result<Settled, String> {
    match reply {
        Reply::Settled(result) => result,
        _ => Err(BILLING_FAILED.into()),
    }
}

struct SettleThen {
    settle: Settle,
    finish: Box<dyn FnMut(&mut App, Result<Settled, String>) -> Next + Send>,
}

impl Flow for SettleThen {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match self.settle.step(app, store, now, got) {
            Next::Done(reply) => (self.finish)(app, settle_reply(reply)),
            need => need,
        }
    }
}

struct FakeBuy {
    item: String,
    asked: bool,
}

impl Flow for FakeBuy {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if !self.asked {
            self.asked = true;
            return Next::Need(Need::Native(purchases::purchases_status()));
        }
        let none = matches!(got, Got::Native(ref o) if purchases::purchases_status_reply(o).is_ok_and(|s| s.store == "none"));
        if !none {
            return Next::Done(Reply::Answer(Ok(refused(BILLING_FAILED.into()))));
        }
        app.me.purchases.buy_fake(&self.item);
        Next::Done(Reply::Answer(Ok(ok())))
    }
}

pub fn start(app: &mut App, _store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    match source {
        "meHome" => flow(
            Steps::new(
                vec![
                    Fetch::new(Method::Get, "me/profile"),
                    Fetch::new(Method::Get, "billing"),
                    Fetch::new(Method::Get, "me/settings"),
                    Fetch::new(Method::Get, "me/memories"),
                ],
                |app, store, _, got| home(app, store, got),
            )
            .parallel(),
        ),
        "meSetTalk" => flow(write(
            Fetch::new(Method::Patch, "me/settings").body(json!({ text(args, 0): text(args, 1) })),
            None,
        )),
        "meBilling" | "mePlans" => {
            let plans = source == "mePlans";
            flow(Then::new(
                SettleThen {
                    settle: Settle::new(false),
                    finish: Box::new(|_, _| Next::Done(Reply::SignedOut)),
                },
                Steps::new(vec![Fetch::new(Method::Get, "billing")], move |app, store, _, mut got| {
                    if plans {
                        plans_value(got.remove(0))
                    } else {
                        billing_value(app, store, got.remove(0))
                    }
                }),
            ))
        }
        "meFakeBuy" => flow(FakeBuy {
            item: text(args, 0),
            asked: false,
        }),
        "meAccount" => flow(Steps::new(vec![Fetch::new(Method::Get, "me/profile")], |_, _, _, got| {
            Ok(shapes::MeAccount {
                id: got[0].clone().ok().flatten().map(|p| read::user_id(&p)).unwrap_or_default(),
            }
            .to_value())
        })),
        "meRecover" => {
            let sign_in = app.auth.sessions.sign_in();
            if !app.me.purchases.recover_now(sign_in) {
                return now_value(ok());
            }
            flow(SettleThen {
                settle: Settle::new(false),
                finish: Box::new(|app, result| {
                    if result.is_err() {
                        app.me.purchases.recovery_failed();
                    }
                    Next::Done(Reply::Answer(Ok(ok())))
                }),
            })
        }
        "meSettle" => {
            let (item, plan) = (text(args, 1), text(args, 2));
            flow(SettleThen {
                settle: Settle::new(flag(args, 0)),
                finish: Box::new(move |_, result| {
                    let value = match result {
                        Ok(s) => shapes::MeSettle {
                            ok: s.ok,
                            notice: if s.ok { deferred_notice(&item, &plan).into() } else { String::new() },
                            error: s.error,
                        },
                        Err(_) => shapes::MeSettle {
                            ok: false,
                            error: BILLING_FAILED.into(),
                            notice: String::new(),
                        },
                    };
                    Next::Done(Reply::Answer(Ok(value.to_value())))
                }),
            })
        }
        "meMemories" => flow(Steps::new(vec![Fetch::new(Method::Get, "me/memories")], |app, store, now, mut got| {
            let zone = app.time_zone(store);
            let rows = got.remove(0)?;
            Ok(shapes::MeMemories {
                loaded: true,
                items: list(rows.as_ref(), |m| {
                    Some(shapes::MeMemory {
                        id: json_text(m, "id"),
                        text: json_text(m, "text"),
                        ago: ago_text(&json_text(m, "updatedAt"), now, zone),
                    })
                }),
            }
            .to_value())
        })),
        "meEditMemory" => flow(write(
            Fetch::new(Method::Patch, format!("me/memories/{}", encode_uri_component(&text(args, 0)))).body(json!({ "text": text(args, 1) })),
            Some(Box::leak(failed_text(FAILED_MEMORY_UPDATE).into_boxed_str())),
        )),
        "meRemoveMemory" => flow(write(
            Fetch::new(Method::Delete, format!("me/memories/{}", encode_uri_component(&text(args, 0)))),
            Some(Box::leak(failed_text(FAILED_MEMORY_REMOVE).into_boxed_str())),
        )),
        "meClearMemories" => flow(write(
            Fetch::new(Method::Delete, "me/memories"),
            Some(Box::leak(failed_text(FAILED_MEMORY_REMOVE).into_boxed_str())),
        )),
        "meProfile" => flow(Steps::new(vec![Fetch::new(Method::Get, "me/profile")], |_, _, _, mut got| {
            profile_value(got.remove(0))
        })),
        "meSaveProfile" => {
            let section = text(args, 0);
            let body = match section.as_str() {
                "basic" => match parse_tenure(&text(args, 3)) {
                    Tenure::Invalid => return now_value(reply_value(Some(&invalid("TENURE_INVALID")), REPLY_LATER, REPLY_LATER)),
                    tenure => json!({
                        "displayName": text(args, 1),
                        "headline": text(args, 2),
                        "tenureYears": match tenure { Tenure::Years(y) => json!(y), _ => Json::Null },
                    }),
                },
                "intro" => json!({ "intro": text(args, 4) }),
                _ => {
                    let skills = skills_from_text(&text(args, 5));
                    if !skills_fit(&skills) {
                        return now_value(reply_value(Some(&invalid("SKILLS_INVALID")), REPLY_LATER, REPLY_LATER));
                    }
                    json!({ "skills": skills })
                }
            };
            flow(write(Fetch::new(Method::Patch, "me/profile").body(body), None))
        }
        "meSaveCareers" => {
            let drafts: Vec<CareerDraft> = match args.first() {
                Some(Value::List(items)) => items.iter().filter_map(draft_of).collect(),
                _ => vec![],
            };
            let Some(careers) = careers_from_drafts(&drafts) else {
                return now_value(reply_value(Some(&invalid("CAREER_INVALID")), REPLY_LATER, REPLY_LATER));
            };
            let careers: Vec<Json> = careers
                .iter()
                .map(|c| json!({ "company": c.company, "role": c.role, "startedOn": c.started_on, "endedOn": c.ended_on, "description": c.description }))
                .collect();
            flow(write(Fetch::new(Method::Patch, "me/profile").body(json!({ "careers": careers })), None))
        }
        "meInvites" => flow(Invites {
            step: 0,
            admitted: false,
            left: 0.0,
        }),
        "meCreateInvite" => flow(Steps::new(vec![Fetch::new(Method::Post, "me/bot-access/invites")], |_, _, _, got| {
            Ok(match &got[0] {
                Ok(invite) => shapes::MeInviteReply {
                    ok: true,
                    error: String::new(),
                    url: invite.as_ref().map(|i| json_text(i, "url")).unwrap_or_default(),
                },
                Err(f) => shapes::MeInviteReply {
                    ok: false,
                    error: reply_for(Some(f), REPLY_LATER, REPLY_LATER).error,
                    url: String::new(),
                },
            }
            .to_value())
        })),
        "meSettings" => flow(
            Steps::new(
                vec![
                    Fetch::new(Method::Get, "me/settings").or_stop(),
                    Fetch::new(Method::Get, "me/consents"),
                    Fetch::new(Method::Get, "me/profile"),
                ],
                |_, _, _, got| settings_value(got),
            )
            .parallel(),
        ),
        "meSetReference" => flow(write(
            Fetch::new(Method::Put, "me/consents").body(json!({ "referenceData": flag(args, 0) })),
            Some(FAILED_REFERENCE),
        )),
        "meSetMarketing" => {
            let on = flag(args, 0);
            flow(Steps::new(
                vec![Fetch::new(Method::Put, "me/consents/terms").body(json!({ "marketing": on }))],
                move |app, store, now, got| {
                    let zone = app.time_zone(store);
                    Ok(match &got[0] {
                        Ok(consent) => {
                            let terms = consent.as_ref().and_then(|c| c.get("terms")).cloned().unwrap_or_default();
                            let marketing = terms.get("marketing").and_then(Json::as_bool).unwrap_or(on);
                            shapes::MarketingReply {
                                ok: true,
                                error: String::new(),
                                message: marketing_result(marketing, terms.get("marketingAt").and_then(Json::as_str), &zone.at(now)),
                            }
                        }
                        Err(_) => shapes::MarketingReply {
                            ok: false,
                            error: FAILED_MARKETING.into(),
                            message: String::new(),
                        },
                    }
                    .to_value())
                },
            ))
        }
        "meSetNotify" => flow(write(
            Fetch::new(Method::Patch, "me/settings").body(json!({ text(args, 0): flag(args, 1) })),
            None,
        )),
        "meLogout" => flow(Then::new(SignOut::default(), Steps::new(vec![], |_, _, _, _| Ok(ok())))),
        "meSendCode" => flow(Phone {
            asked: 0,
            then: Box::new(|phone| api(Method::Post, "auth/phone/send", Some(json!({ "phone": phone })))),
            failed: Box::new(|f| Next::Done(Reply::Answer(Ok(reply_value(Some(f), REPLY_LATER, REPLY_LATER))))),
        }),
        "meDeleteAccount" => flow(DeleteAccount {
            code: text(args, 0),
            step: Delete::Contact,
            forget: AccountDeleted::default(),
        }),
        _ => None,
    }
}

struct Invites {
    step: u8,
    admitted: bool,
    left: f64,
}

impl Flow for Invites {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let done = |admitted: bool, left: f64, links: Vec<shapes::MeInviteLink>| {
            Next::Done(Reply::Answer(Ok(shapes::MeInvites {
                loaded: true,
                admitted,
                left,
                left_text: invites_left_text(left),
                links,
            }
            .to_value())))
        };
        match self.step {
            0 => {
                self.step = 1;
                api(Method::Get, "me/bot-access", None)
            }
            1 => match data_of(got) {
                Ok(access) => {
                    let access = access.unwrap_or_default();
                    self.admitted = status_of(&access) == BotAccessStatus::Admitted;
                    self.left = access
                        .get("invitesLeft")
                        .and_then(Json::as_f64)
                        .unwrap_or_default()
                        .min(INVITE_LIMIT as f64)
                        .max(0.0);
                    if !self.admitted {
                        return done(false, self.left, vec![]);
                    }
                    self.step = 2;
                    api(Method::Get, "me/bot-access/invites", None)
                }
                Err(f) => Next::Done(Reply::Answer(Err(f))),
            },
            _ => match data_of(got) {
                Ok(links) => done(
                    true,
                    self.left,
                    list(links.as_ref(), |l| {
                        Some(shapes::MeInviteLink {
                            code: json_text(l, "code"),
                            url: json_text(l, "url"),
                            used: l.get("usedAt").is_some_and(|u| !u.is_null()),
                        })
                    }),
                ),
                Err(f) => Next::Done(Reply::Answer(Err(f))),
            },
        }
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|f| data_failed(&f.message)),
        _ => Err(data_failed("not a me answer")),
    }
}
