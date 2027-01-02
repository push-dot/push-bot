use crate::features::my::{month_day_text_in, BillingLike, PlanKey};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::time::Zone;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditBanner {
    pub spent: bool,
    pub text: String,
    pub label: String,
}

pub fn refusal_cleared(at_refusal: &BillingLike, now: &BillingLike) -> bool {
    now.plan != at_refusal.plan || now.monthly_micro_credits > at_refusal.monthly_micro_credits || now.spent_micro_credits < at_refusal.spent_micro_credits
}

pub fn credit_banner(language: &str, billing: &BillingLike, zone: Zone) -> CreditBanner {
    let spent = billing.monthly_micro_credits > 0.0 && billing.spent_micro_credits >= billing.monthly_micro_credits;
    let open = billing.payments_enabled != Some(false);
    let spent_text = catalog_text(language, "chat.credits.spent", &[]);
    let banner = |text: String, label: &str| CreditBanner {
        spent,
        text,
        label: if open { label.into() } else { String::new() },
    };
    match billing.plan {
        None => CreditBanner {
            spent,
            text: spent_text,
            label: String::new(),
        },
        Some(PlanKey::Ultra) => banner(spent_text, &catalog_text(language, "billing.buyCredits", &[])),
        Some(_) => {
            let day = month_day_text_in(language, billing.credits_refill_at.as_deref(), zone);
            let text = if day.is_empty() {
                spent_text
            } else {
                let refill = catalog_text(language, "chat.credits.refill", &[("day", &day)]);
                format!("{spent_text}\n{refill}")
            };
            banner(text, &catalog_text(language, "bot.new.upgrade", &[]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KST: Zone = Zone::new(540);

    fn billing(plan: Option<PlanKey>) -> BillingLike {
        BillingLike {
            plan,
            monthly_micro_credits: 600_000.0,
            spent_micro_credits: 600_000.0,
            credits_refill_at: Some("2026-12-31T03:00:00Z".into()),
            ..BillingLike::default()
        }
    }

    const FREE: Option<PlanKey> = Some(PlanKey::Free);

    fn banner(spent: bool, text: &str, label: &str) -> CreditBanner {
        CreditBanner {
            spent,
            text: text.into(),
            label: label.into(),
        }
    }

    #[test]
    fn free_and_pro_name_the_refill_day_and_offer_the_plan() {
        assert_eq!(
            credit_banner("ko", &billing(FREE), KST),
            banner(true, "크레딧을 모두 썼어요\n12월 31일에 채워져요", "플랜 업그레이드")
        );
        let pro = BillingLike {
            credits_refill_at: None,
            ..billing(Some(PlanKey::Pro))
        };
        assert_eq!(credit_banner("ko", &pro, KST), banner(true, "크레딧을 모두 썼어요", "플랜 업그레이드"));
        assert!(credit_banner("en", &billing(FREE), KST).text.ends_with("Refills on 12/31"));
    }

    #[test]
    fn ultra_offers_credits_and_closed_payments_offer_nothing() {
        assert_eq!(
            credit_banner("ko", &billing(Some(PlanKey::Ultra)), KST),
            banner(true, "크레딧을 모두 썼어요", "크레딧 구매")
        );
        let closed = |plan| BillingLike {
            payments_enabled: Some(false),
            ..billing(plan)
        };
        assert_eq!(credit_banner("ko", &closed(FREE), KST).label, "");
        assert_eq!(credit_banner("ko", &closed(Some(PlanKey::Ultra)), KST).label, "");
    }

    #[test]
    fn credits_left_no_monthly_credits_an_unknown_plan_or_no_billing_are_not_spent() {
        assert!(
            !credit_banner(
                "ko",
                &BillingLike {
                    spent_micro_credits: 1.0,
                    ..billing(FREE)
                },
                KST
            )
            .spent
        );
        let none = BillingLike {
            monthly_micro_credits: 0.0,
            spent_micro_credits: 0.0,
            ..billing(FREE)
        };
        assert!(!credit_banner("ko", &none, KST).spent);
        let unknown = credit_banner("ko", &billing(None), KST);
        assert_eq!((unknown.text.as_str(), unknown.label.as_str()), ("크레딧을 모두 썼어요", ""));
    }

    #[test]
    fn a_refusal_stays_until_the_plan_its_allowance_or_the_spent_credits_move_the_right_way() {
        let spent = |plan, micro| BillingLike {
            spent_micro_credits: micro,
            ..billing(plan)
        };
        let at = spent(FREE, 599_000.0);
        assert!(!refusal_cleared(&at, &at));
        assert!(refusal_cleared(&at, &spent(Some(PlanKey::Pro), 599_000.0)));
        assert!(refusal_cleared(&at, &spent(FREE, 0.0)));
        assert!(!refusal_cleared(&at, &spent(FREE, 600_000.0)));
    }
}
