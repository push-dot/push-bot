use serde_json::Value as Json;

use crate::contract::read::{flag, list, number, opt_number, opt_text, text};
use crate::features::billing::BillingSource;
use crate::features::me::{BillingLike, BotUsageWire, Career, PlanKey};

pub fn billing(v: &Json) -> BillingSource {
    BillingSource {
        billing: BillingLike {
            plan: v.get("plan").and_then(Json::as_str).and_then(PlanKey::of),
            monthly_micro_credits: number(v, "monthlyMicroCredits"),
            spent_micro_credits: number(v, "spentMicroCredits"),
            credits_refill_at: opt_text(v, "creditsRefillAt"),
            payments_enabled: v.get("paymentsEnabled").and_then(Json::as_bool),
            usage_by_bot: v.get("usageByBot").filter(|u| u.is_array()).map(|u| {
                list(Some(u), |w| {
                    Some(BotUsageWire {
                        id: text(w, "id"),
                        name: text(w, "name"),
                        used_micro_credits: number(w, "usedMicroCredits"),
                    })
                })
            }),
        },
        source: opt_text(v, "source"),
        source_bundle_id: opt_text(v, "sourceBundleId"),
    }
}

pub fn careers(v: &Json) -> Vec<Career> {
    list(v.get("careers"), |c| {
        Some(Career {
            company: text(c, "company"),
            role: text(c, "role"),
            started_on: opt_text(c, "startedOn"),
            ended_on: opt_text(c, "endedOn"),
            description: text(c, "description"),
        })
    })
}

pub fn skills(v: &Json) -> Vec<String> {
    list(v.get("skills"), |s| s.as_str().map(str::to_string))
}

pub fn tenure(v: &Json) -> Option<f64> {
    opt_number(v, "tenureYears")
}

pub fn has_avatar(v: &Json) -> bool {
    v.get("avatarUrl").and_then(Json::as_str).is_some_and(|a| !a.is_empty())
}

pub fn on(v: &Json, name: &str) -> bool {
    flag(v, name)
}

pub fn user_id(v: &Json) -> String {
    text(v, "userId")
}
