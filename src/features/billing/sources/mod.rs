#[cfg(test)]
mod screen_tests;
mod settle;
#[cfg(test)]
mod slow_verify_tests;

use exact_runner::{DataError, Store, Value};

pub use settle::{Purchases, Settle, Settled};

use super::api::{billing, get_billing};
use super::utils::{credits_view_in, deferred_notice_in, payments_open, plan_view_in, CreditsView, Footer};
use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::runtime::Start;
use crate::app::seq::Then;
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::my::get_profile;
use crate::features::my::{
    month_day_text_in, percent_text, refill_text_in, topup_text_in, usage_amount_text_in, usage_by_bot, usage_percent, usage_plan_text_in, user_id,
};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_text;
use crate::shared::infra::native::purchases;
use crate::shared::utils::catalog::catalog_text;

pub const SOURCES: [&str; 6] = ["meBilling", "mePlans", "meFakeBuy", "meAccount", "meRecover", "meSettle"];

#[derive(Debug, Default)]
pub struct Billing {
    pub purchases: Purchases,
    pub paid_plan_in: Option<u64>,
}

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn flag(args: &[Value], at: usize) -> bool {
    args.get(at).and_then(Value::as_bool).unwrap_or_default()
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

fn flow(f: impl Flow + 'static) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(f))))
}

fn now_value(value: Value) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Now(value)))
}

fn credits_shape(c: CreditsView) -> shapes::MyCredits {
    shapes::MyCredits {
        price_text: c.price_text,
        price_unavailable: c.price_unavailable,
        won_text: c.won_text,
        buyable: c.buyable,
        terms: c.terms,
    }
}

fn billing_value(app: &mut App, got: Fetched) -> Result<Value, ApiFailure> {
    let b = billing(&got?.unwrap_or_default());
    let percent = usage_percent(b.billing.spent_micro_credits, b.billing.monthly_micro_credits);
    let plan = b.billing.plan.map_or("", |p| p.as_str());
    app.billing.paid_plan_in = (!matches!(plan, "" | "FREE")).then(|| app.auth.sessions.sign_in());
    Ok(shapes::MyBilling {
        loaded: true,
        plan: plan.into(),
        has_usage: percent >= 0.0,
        percent: percent.max(0.0),
        percent_text: percent_text(percent.max(0.0)),
        amount_text: usage_amount_text_in(&app.language, b.billing.spent_micro_credits, b.billing.monthly_micro_credits),
        plan_line: usage_plan_text_in(&app.language, plan),
        refill: refill_text_in(
            &app.language,
            &month_day_text_in(&app.language, b.billing.credits_refill_at.as_deref(), app.unwatched_time_zone()),
        ),
        topup_text: topup_text_in(&app.language, b.billing.topup_micro_credits),
        open: payments_open(&b.billing),
        bots: usage_by_bot(&app.language, &b.billing)
            .into_iter()
            .map(|u| shapes::MyBotUsage {
                name: u.name,
                used: u.used,
                percent: percent_text(u.percent),
            })
            .collect(),
        credits: credits_shape(credits_view_in(&app.language)),
    }
    .to_value())
}

fn plans_value(language: &str, got: Fetched) -> Result<Value, ApiFailure> {
    let view = plan_view_in(language, &billing(&got?.unwrap_or_default()));
    Ok(shapes::MyPlans {
        loaded: true,
        header: view.header,
        plan: view.plan.as_str().into(),
        open: view.open,
        cards: view
            .cards
            .into_iter()
            .map(|c| shapes::MyPlanCard {
                key: c.key.as_str().into(),
                price_text: c.price_text,
                price_unavailable: c.price_unavailable,
                won_text: c.won_text,
                badge: c.badge,
                current: c.current,
                buyable: c.buyable,
                item_id: c.item_id,
                features: c.features,
                model_note: c.model_note,
                model_note_after: c.model_note_after,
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
        subscription_terms: view.subscription_terms,
        credits: credits_shape(view.credits),
    }
    .to_value())
}

fn settle_reply(language: &str, reply: Reply) -> Result<Settled, String> {
    match reply {
        Reply::Settled(result) => result,
        _ => Err(catalog_text(language, "billing.failed", &[])),
    }
}

struct SettleThen {
    settle: Settle,
    finish: Box<dyn FnMut(&mut App, Result<Settled, String>) -> Next + Send>,
}

impl Flow for SettleThen {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match self.settle.step(app, store, now, got) {
            Next::Done(reply) => {
                let result = settle_reply(&app.language, reply);
                (self.finish)(app, result)
            }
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
            return Next::Need(Need::Native(purchases::purchases_status().independent_http(1 << 20)));
        }
        let none = matches!(got, Got::Native(ref o) if purchases::purchases_status_reply(o).is_ok_and(|s| s.store == "none"));
        if !none {
            return Next::Done(Reply::Answer(Ok(refused(app_text(app, "billing.failed", &[])))));
        }
        app.billing.purchases.buy_fake(&self.item);
        Next::Done(Reply::Answer(Ok(ok())))
    }
}

pub fn start(app: &mut App, _store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    match source {
        "meBilling" | "mePlans" => {
            let plans = source == "mePlans";
            flow(Then::new(
                SettleThen {
                    settle: Settle::new(false),
                    finish: Box::new(|_, _| Next::Done(Reply::SignedOut)),
                },
                Steps::new(vec![get_billing()], move |app, store, _, mut got| {
                    if plans {
                        plans_value(&app.language, got.remove(0))
                    } else {
                        billing_value(app, got.remove(0))
                    }
                }),
            ))
        }
        "meBillingRead" => flow(Steps::new(vec![get_billing()], |app, _, _, mut got| billing_value(app, got.remove(0)))),
        "mePlansRead" => flow(Steps::new(vec![get_billing()], |app, _, _, mut got| plans_value(&app.language, got.remove(0)))),
        "meFakeBuy" => flow(FakeBuy {
            item: text(args, 0),
            asked: false,
        }),
        "meAccount" => flow(Steps::new(vec![get_profile()], |_, _, _, got| {
            Ok(shapes::MyAccount {
                id: got[0].clone().ok().flatten().map(|p| user_id(&p)).unwrap_or_default(),
            }
            .to_value())
        })),
        "meRecover" => {
            let sign_in = app.auth.sessions.sign_in();
            if !app.billing.purchases.recover_now(sign_in) {
                return now_value(ok());
            }
            flow(SettleThen {
                settle: Settle::new(false),
                finish: Box::new(|app, result| {
                    if result.is_err() {
                        app.billing.purchases.recovery_failed();
                    }
                    Next::Done(Reply::Answer(Ok(ok())))
                }),
            })
        }
        "meSettle" => {
            let (item, plan) = (text(args, 1), text(args, 2));
            let restore = flag(args, 0);
            flow(SettleThen {
                settle: Settle::new(restore),
                finish: Box::new(move |app, result| {
                    let value = match result {
                        Ok(s) => shapes::MySettle {
                            ok: s.ok,
                            notice: if s.ok {
                                if restore {
                                    app_text(app, "billing.restored", &[])
                                } else {
                                    deferred_notice_in(&app.language, &item, &plan)
                                }
                            } else {
                                String::new()
                            },
                            error: s.error,
                        },
                        Err(_) => shapes::MySettle {
                            ok: false,
                            error: app_text(app, "billing.failed", &[]),
                            notice: String::new(),
                        },
                    };
                    Next::Done(Reply::Answer(Ok(value.to_value())))
                }),
            })
        }
        _ => None,
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|f| data_failed(&f.message)),
        _ => Err(data_failed("not a billing answer")),
    }
}
