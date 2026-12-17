use crate::features::my::{month_day_text, BillingLike, PlanKey};
use crate::shared::utils::time::Zone;

pub const CREDITS_SPENT: &str = "사용량을 모두 썼어요";
const REFILL: &str = "에 채워져요";
const PLAN_LABEL: &str = "플랜 업그레이드";
const CREDITS_LABEL: &str = "크레딧 구매";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditBanner {
    pub spent: bool,
    pub text: String,
    pub label: String,
}

pub fn refusal_cleared(at_refusal: &BillingLike, now: &BillingLike) -> bool {
    now.plan != at_refusal.plan || now.monthly_micro_credits > at_refusal.monthly_micro_credits || now.spent_micro_credits < at_refusal.spent_micro_credits
}

pub fn credit_banner(billing: &BillingLike, zone: Zone) -> CreditBanner {
    let spent = billing.monthly_micro_credits > 0.0 && billing.spent_micro_credits >= billing.monthly_micro_credits;
    let open = billing.payments_enabled != Some(false);
    let banner = |text: String, label: &str| CreditBanner {
        spent,
        text,
        label: if open { label.into() } else { String::new() },
    };
    match billing.plan {
        None => CreditBanner {
            spent,
            text: CREDITS_SPENT.into(),
            label: String::new(),
        },
        Some(PlanKey::Ultra) => banner(CREDITS_SPENT.into(), CREDITS_LABEL),
        Some(_) => {
            let day = month_day_text(billing.credits_refill_at.as_deref(), zone);
            let text = if day.is_empty() {
                CREDITS_SPENT.into()
            } else {
                format!("{CREDITS_SPENT}\n{day}{REFILL}")
            };
            banner(text, PLAN_LABEL)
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
            credit_banner(&billing(FREE), KST),
            banner(true, "사용량을 모두 썼어요\n12월 31일에 채워져요", "플랜 업그레이드")
        );
        let pro = BillingLike {
            credits_refill_at: None,
            ..billing(Some(PlanKey::Pro))
        };
        assert_eq!(credit_banner(&pro, KST), banner(true, "사용량을 모두 썼어요", "플랜 업그레이드"));
    }

    #[test]
    fn ultra_offers_credits_and_closed_payments_offer_nothing() {
        assert_eq!(
            credit_banner(&billing(Some(PlanKey::Ultra)), KST),
            banner(true, "사용량을 모두 썼어요", "크레딧 구매")
        );
        let closed = |plan| BillingLike {
            payments_enabled: Some(false),
            ..billing(plan)
        };
        assert_eq!(credit_banner(&closed(FREE), KST).label, "");
        assert_eq!(credit_banner(&closed(Some(PlanKey::Ultra)), KST).label, "");
    }

    #[test]
    fn credits_left_no_monthly_credits_an_unknown_plan_or_no_billing_are_not_spent() {
        assert!(
            !credit_banner(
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
        assert!(!credit_banner(&none, KST).spent);
        let unknown = credit_banner(&billing(None), KST);
        assert_eq!((unknown.text.as_str(), unknown.label.as_str()), ("사용량을 모두 썼어요", ""));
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
