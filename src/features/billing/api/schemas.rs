use serde_json::Value as Json;

use crate::features::billing::BillingSource;
use crate::features::my::{BillingLike, BotUsageWire, PlanKey};
use crate::shared::api::contract::read::{list, number, opt_text, text};

pub fn billing(v: &Json) -> BillingSource {
    BillingSource {
        billing: BillingLike {
            plan: v.get("plan").and_then(Json::as_str).and_then(PlanKey::of),
            monthly_micro_credits: number(v, "monthlyMicroCredits"),
            spent_micro_credits: number(v, "spentMicroCredits"),
            credits_refill_at: opt_text(v, "creditsRefillAt"),
            topup_micro_credits: number(v, "topupMicroCredits"),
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
