use crate::features::billing::constants::*;
use serde_json::{json, Value as Json};

use crate::features::my::{BillingLike, PlanKey};
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::catalog::catalog_text;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BillingSource {
    pub billing: BillingLike,
    pub source: Option<String>,
    pub source_bundle_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanOrigin {
    None,
    Here,
    OtherAppStore,
    Elsewhere,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Footer {
    Upgrade,
    UltraActive,
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanCardView {
    pub key: PlanKey,
    pub price_text: String,
    pub price_unavailable: bool,
    pub badge: String,
    pub current: bool,
    pub buyable: bool,
    pub item_id: String,
    pub features: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanView {
    pub header: String,
    pub plan: PlanKey,
    pub open: bool,
    pub cards: Vec<PlanCardView>,
    pub footer: Footer,
    pub notice_title: String,
    pub notice_body: String,
    pub manage_url: String,
    pub subscription_terms: Vec<String>,
    pub credits: CreditsView,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StorePrice {
    pub item_id: String,
    pub title: String,
    pub display_price: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreditsView {
    pub price_text: String,
    pub price_unavailable: bool,
    pub buyable: bool,
    pub terms: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Final,
    Subscribed,
    Retry,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StoreItem {
    pub item_id: String,
    pub purchase_token: String,
    pub purchased: bool,
    pub jws: Option<String>,
    pub account: Option<String>,
}

const PLANS: [PlanKey; 3] = [PlanKey::Ultra, PlanKey::Pro, PlanKey::Free];

fn store_price<'a>(prices: &'a [StorePrice], item_id: &str) -> Option<&'a StorePrice> {
    prices.iter().find(|p| p.item_id == item_id && !p.display_price.is_empty())
}

fn fallback(item_id: &str) -> Option<&'static FallbackProduct> {
    FALLBACK_PRODUCTS.iter().find(|p| p.item_id == item_id)
}

fn plan_price(key: PlanKey, prices: &[StorePrice]) -> (String, bool) {
    plan_price_in("ko", key, prices)
}

fn plan_price_in(language: &str, key: PlanKey, prices: &[StorePrice]) -> (String, bool) {
    match key {
        PlanKey::Free => (catalog_text(language, "billing.free", &[]), false),
        _ => {
            let item_id = product_of(key);
            let price = store_price(prices, item_id)
                .map(|p| p.display_price.as_str())
                .or_else(|| fallback(item_id).map(|p| p.display_price))
                .unwrap_or_default();
            (format!("{price}{}", catalog_text(language, "billing.pricePerMonth", &[])), false)
        }
    }
}

fn plan_features_in(language: &str, key: PlanKey) -> Vec<String> {
    let keys: &[&str] = match key {
        PlanKey::Ultra => &["billing.features.proAll", "billing.features.proCredits"],
        PlanKey::Pro => &["billing.features.freeAll", "billing.features.freeCredits", "billing.features.code"],
        PlanKey::Free => &["billing.features.basic"],
    };
    keys.iter().map(|key| catalog_text(language, key, &[])).collect()
}

pub fn credits_view(prices: &[StorePrice]) -> CreditsView {
    credits_view_in("ko", prices)
}

pub fn credits_view_in(language: &str, prices: &[StorePrice]) -> CreditsView {
    let price = store_price(prices, PRODUCT_TOPUP);
    let fallback = fallback(PRODUCT_TOPUP);
    let vat = catalog_text(language, "billing.vatIncluded", &[]);
    CreditsView {
        price_text: price.map_or_else(
            || {
                let fallback = fallback.expect("a fallback for the credit pack");
                let title = catalog_text(language, "billing.fallback.creditsTitle", &[]);
                format!("{title} · {}{vat}", fallback.display_price)
            },
            |p| {
                if p.title.is_empty() {
                    format!("{}{vat}", p.display_price)
                } else {
                    format!("{} · {}{vat}", p.title, p.display_price)
                }
            },
        ),
        price_unavailable: false,
        buyable: true,
        terms: CREDIT_TERMS.iter().map(|key| catalog_text(language, key, &[])).collect(),
    }
}

pub fn is_consumable(item_id: &str) -> bool {
    item_id == PRODUCT_TOPUP
}

fn plan_of(b: &BillingSource) -> PlanKey {
    b.billing.plan.unwrap_or(PlanKey::Free)
}

pub fn plan_origin(b: &BillingSource) -> PlanOrigin {
    let source = b.source.as_deref().filter(|s| !s.is_empty());
    match source {
        None => PlanOrigin::None,
        Some(_) if plan_of(b) == PlanKey::Free => PlanOrigin::None,
        Some(APP_STORE) if b.source_bundle_id.as_deref() == Some(BOT_BUNDLE_ID) => PlanOrigin::Here,
        Some(APP_STORE) => PlanOrigin::OtherAppStore,
        Some(_) => PlanOrigin::Elsewhere,
    }
}

pub fn payments_open(b: &BillingLike) -> bool {
    b.payments_enabled != Some(false)
}

fn plan_badge_in(language: &str, key: PlanKey, current: PlanKey) -> String {
    if key == current {
        catalog_text(language, "billing.current", &[])
    } else if key == PlanKey::Ultra {
        catalog_text(language, "billing.recommended", &[])
    } else {
        String::new()
    }
}

fn product_of(key: PlanKey) -> &'static str {
    match key {
        PlanKey::Free => "",
        PlanKey::Pro => PRODUCT_PRO,
        PlanKey::Ultra => PRODUCT_ULTRA,
    }
}

pub fn plan_view(b: &BillingSource, prices: &[StorePrice]) -> PlanView {
    plan_view_in("ko", b, prices)
}

fn origin_notice_in(language: &str, origin: PlanOrigin) -> Option<(String, String, bool)> {
    match origin {
        PlanOrigin::OtherAppStore => Some((
            catalog_text(language, "billing.notice.appStoreTitle", &[]),
            catalog_text(language, "billing.notice.appStoreBody", &[]),
            true,
        )),
        PlanOrigin::Elsewhere => Some((
            catalog_text(language, "billing.notice.pushTitle", &[]),
            catalog_text(language, "billing.notice.pushBody", &[]),
            false,
        )),
        PlanOrigin::None | PlanOrigin::Here => None,
    }
}

pub fn plan_view_in(language: &str, b: &BillingSource, prices: &[StorePrice]) -> PlanView {
    let plan = plan_of(b);
    let notice = origin_notice_in(language, plan_origin(b));
    let cards: Vec<PlanCardView> = PLANS
        .iter()
        .map(|key| {
            let (price_text, price_unavailable) = plan_price_in(language, *key, prices);
            PlanCardView {
                key: *key,
                price_text,
                price_unavailable,
                features: plan_features_in(language, *key),
                badge: plan_badge_in(language, *key, plan),
                current: *key == plan,
                buyable: notice.is_none() && *key != PlanKey::Free && *key != plan,
                item_id: product_of(*key).into(),
            }
        })
        .collect();
    PlanView {
        header: catalog_text(language, "billing.planHeader", &[]),
        plan,
        open: payments_open(&b.billing),
        cards,
        footer: match (notice.as_ref(), plan) {
            (Some(_), _) => Footer::None,
            (None, PlanKey::Ultra) => Footer::UltraActive,
            (None, _) => Footer::Upgrade,
        },
        notice_title: notice.as_ref().map(|(title, _, _)| title.clone()).unwrap_or_default(),
        notice_body: notice.as_ref().map(|(_, body, _)| body.clone()).unwrap_or_default(),
        manage_url: if notice.as_ref().is_some_and(|(_, _, manage)| *manage) {
            MANAGE_SUBSCRIPTIONS_URL.into()
        } else {
            String::new()
        },
        subscription_terms: if notice.is_none() {
            SUBSCRIPTION_TERMS.iter().map(|key| catalog_text(language, key, &[])).collect()
        } else {
            vec![]
        },
        credits: credits_view_in(language, prices),
    }
}

pub fn verify_failure_text_in(language: &str, failure: Option<&ApiFailure>) -> String {
    let key = match failure.map(|f| f.code.as_str()) {
        Some("PAYMENTS_DISABLED") => "billing.closed",
        Some("CONFLICT") => "billing.otherAccount",
        _ => "billing.failed",
    };
    catalog_text(language, key, &[])
}

pub fn refusal_of(failure: Option<&ApiFailure>, item_id: &str) -> Refusal {
    let Some(f) = failure else { return Refusal::Retry };
    match f.code.as_str() {
        "CONFLICT" => Refusal::Final,
        "ALREADY_SUBSCRIBED" => Refusal::Subscribed,
        "VALIDATION_ERROR" if f.details.is_none() && f.message == INVALID_PURCHASE && !is_consumable(item_id) => Refusal::Final,
        _ => Refusal::Retry,
    }
}

fn plan_of_product(item_id: &str) -> Option<PlanKey> {
    match item_id {
        PRODUCT_PRO => Some(PlanKey::Pro),
        PRODUCT_ULTRA => Some(PlanKey::Ultra),
        _ => None,
    }
}

pub fn reflects(b: &BillingSource, item_id: &str) -> bool {
    b.source.as_deref() == Some(APP_STORE)
        && b.source_bundle_id.as_deref() == Some(BOT_BUNDLE_ID)
        && plan_of_product(item_id).is_some_and(|plan| b.billing.plan == Some(plan))
}

pub fn deferred_notice_in(language: &str, item_id: &str, plan: &str) -> String {
    if item_id == PRODUCT_PRO && plan == "ULTRA" {
        catalog_text(language, "billing.deferredPro", &[])
    } else {
        String::new()
    }
}

pub fn verify_body(item_id: &str, jws: &str) -> Json {
    json!({ "platform": APP_STORE, "productId": item_id, "signedTransaction": jws })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::api::errors::ErrorKind;

    fn billing(plan: Option<PlanKey>, source: Option<&str>, bundle: Option<&str>) -> BillingSource {
        BillingSource {
            billing: BillingLike {
                plan,
                ..BillingLike::default()
            },
            source: source.map(str::to_string),
            source_bundle_id: bundle.map(str::to_string),
        }
    }

    const PRO: Option<PlanKey> = Some(PlanKey::Pro);

    fn has_hangul(text: &str) -> bool {
        text.chars().any(|c| ('\u{ac00}'..='\u{d7a3}').contains(&c))
    }

    fn price(item_id: &str, title: &str, display_price: &str) -> StorePrice {
        StorePrice {
            item_id: item_id.into(),
            title: title.into(),
            display_price: display_price.into(),
        }
    }

    fn priced() -> Vec<StorePrice> {
        vec![
            price(PRODUCT_ULTRA, "ULTRA", "₩149,000"),
            price(PRODUCT_PRO, "PRO", "₩44,000"),
            price(PRODUCT_TOPUP, "크레딧 1,500", "₩14,000"),
        ]
    }

    #[test]
    fn plan_prices_are_the_storekit_display_price_for_one_month() {
        let v = plan_view(&billing(None, None, None), &priced());
        let prices: Vec<&str> = v.cards.iter().map(|c| c.price_text.as_str()).collect();
        assert_eq!(prices, ["₩149,000 / 1개월 (부가세 포함)", "₩44,000 / 1개월 (부가세 포함)", "무료"]);
        assert!(v.cards.iter().all(|c| !c.price_unavailable));
        assert_eq!(v.credits.price_text, "크레딧 1,500 · ₩14,000 (부가세 포함)");
        assert!(!v.credits.price_unavailable);
        assert!(v.credits.buyable);
        assert_eq!(v.subscription_terms.len(), SUBSCRIPTION_TERMS.len());
        assert_eq!(v.credits.terms.len(), CREDIT_TERMS.len());
    }

    #[test]
    fn the_subscription_and_credit_terms_follow_the_app_language() {
        let en = plan_view_in("en", &billing(None, None, None), &priced());
        let en_lines: Vec<&str> = en
            .subscription_terms
            .iter()
            .chain(&en.credits.terms)
            .map(String::as_str)
            .collect();
        assert_eq!(en_lines.len(), 10);
        assert!(en_lines.iter().all(|line| !has_hangul(line)), "{en_lines:?}");

        let ko = plan_view_in("ko", &billing(None, None, None), &priced());
        assert_eq!(
            ko.subscription_terms,
            [
                "PRO와 ULTRA는 1개월 구독이에요. 해지하지 않으면 매달 같은 금액이 자동으로 결제돼요.",
                "해지는 iPhone 설정 › Apple ID › 구독에서 할 수 있어요. 해지해도 결제한 기간이 끝날 때까지 쓸 수 있어요.",
                "결제한 날부터 7일 안에 청약을 철회할 수 있어요. 다만 이미 쓴 사용량은 디지털 콘텐츠라서 철회할 수 없어요.",
                "환불은 App Store에 요청해 주세요.",
                "미성년자가 법정대리인의 동의 없이 결제하면 본인이나 법정대리인이 결제를 취소할 수 있어요.",
                "크레딧은 Bot이 일한 양에 따라 줄어요. 플랜마다 쓰는 AI 모델이 달라서 같은 크레딧으로 할 수 있는 대화 수는 달라질 수 있어요.",
            ]
        );
        assert_eq!(
            ko.credits.terms,
            [
                "크레딧은 한 번만 결제하는 상품이에요. 사용 기한이 없고 플랜이 끝나도 남아 있어요.",
                "결제한 날부터 7일 안에 쓰지 않은 크레딧은 철회할 수 있어요. 이미 쓴 크레딧은 철회할 수 없어요.",
                "환불되면 그 결제로 받은 크레딧만큼 잔액에서 회수해요.",
                "미성년자가 법정대리인의 동의 없이 결제하면 본인이나 법정대리인이 결제를 취소할 수 있어요.",
            ]
        );
    }

    #[test]
    fn without_a_storekit_price_the_fallback_price_shows_and_the_item_can_be_bought() {
        let v = plan_view(
            &billing(None, None, None),
            &[price(PRODUCT_PRO, "PRO", "₩44,000"), price(PRODUCT_ULTRA, "ULTRA", "")],
        );
        let ultra = &v.cards[0];
        assert_eq!(
            (ultra.price_text.as_str(), ultra.price_unavailable, ultra.buyable),
            ("₩149,000 / 1개월 (부가세 포함)", false, true)
        );
        assert!(v.cards[1].buyable);
        assert_eq!(
            (v.credits.price_text.as_str(), v.credits.price_unavailable, v.credits.buyable),
            ("크레딧 1,500 · ₩14,000 (부가세 포함)", false, true)
        );
        let none = plan_view(&billing(None, None, None), &[]);
        let buyable: Vec<bool> = none.cards.iter().map(|c| c.buyable).collect();
        assert_eq!(buyable, [true, true, false]);
        assert_eq!(none.subscription_terms.len(), SUBSCRIPTION_TERMS.len());
    }

    #[test]
    fn the_fallback_catalog_carries_the_credit_pack() {
        let credit = fallback(PRODUCT_TOPUP).expect("credit fallback");
        assert_eq!(credit.display_price, "₩14,000");
    }

    #[test]
    fn a_credit_price_without_a_title_is_the_price_alone() {
        assert_eq!(credits_view(&[price(PRODUCT_TOPUP, "", "$9.99")]).price_text, "$9.99 (부가세 포함)");
    }

    #[test]
    fn storekit_prices_replace_the_fallback_prices() {
        let prices = [
            price(PRODUCT_ULTRA, "ULTRA", "$100.00"),
            price(PRODUCT_PRO, "PRO", "$30.00"),
            price(PRODUCT_TOPUP, "Credits", "$9.99"),
        ];
        let v = plan_view(&billing(None, None, None), &prices);
        let shown: Vec<&str> = v.cards.iter().map(|c| c.price_text.as_str()).collect();
        assert_eq!(shown, ["$100.00 / 1개월 (부가세 포함)", "$30.00 / 1개월 (부가세 포함)", "무료"]);
        assert!(!shown.iter().any(|p| p.contains("₩")));
        assert_eq!(v.credits.price_text, "Credits · $9.99 (부가세 포함)");
        assert!(!v.credits.price_text.contains("₩14,000"));
    }

    #[test]
    fn subscribed_elsewhere_drops_the_subscription_terms_but_keeps_the_credit_terms() {
        let v = plan_view(&billing(PRO, Some("APP_STORE"), Some("app.push.mobile")), &priced());
        assert!(v.subscription_terms.is_empty());
        assert_eq!(v.credits.terms.len(), CREDIT_TERMS.len());
        let here = plan_view(&billing(Some(PlanKey::Ultra), Some("APP_STORE"), Some(BOT_BUNDLE_ID)), &priced());
        assert_eq!(here.subscription_terms.len(), SUBSCRIPTION_TERMS.len());
        assert!(!here.cards[0].buyable);
    }

    fn refusal(status: u16, code: &str) -> ApiFailure {
        ApiFailure {
            kind: ErrorKind::Invalid,
            status,
            code: code.into(),
            message: code.into(),
            user_message: None,
            details: None,
        }
    }

    #[test]
    fn reads_where_the_plan_was_bought_from_source_and_source_bundle_id() {
        assert_eq!(plan_origin(&billing(PRO, None, None)), PlanOrigin::None);
        assert_eq!(plan_origin(&billing(PRO, Some("APP_STORE"), Some("app.push.bot"))), PlanOrigin::Here);
        assert_eq!(
            plan_origin(&billing(PRO, Some("APP_STORE"), Some("app.push.mobile"))),
            PlanOrigin::OtherAppStore
        );
        assert_eq!(plan_origin(&billing(PRO, Some("APP_STORE"), None)), PlanOrigin::OtherAppStore);
        assert_eq!(plan_origin(&billing(PRO, Some("GOOGLE_PLAY"), Some("app.push.mobile"))), PlanOrigin::Elsewhere);
        assert_eq!(plan_origin(&billing(PRO, Some("STRIPE"), None)), PlanOrigin::Elsewhere);
    }

    #[test]
    fn a_free_plan_with_a_store_row_left_active_is_not_another_apps_subscription() {
        assert_eq!(
            plan_origin(&billing(Some(PlanKey::Free), Some("APP_STORE"), Some("app.push.mobile"))),
            PlanOrigin::None
        );
        assert_eq!(plan_origin(&billing(None, Some("APP_STORE"), Some("app.push.mobile"))), PlanOrigin::None);
        assert_eq!(
            plan_view(&billing(None, Some("APP_STORE"), Some("app.push.mobile")), &priced()).footer,
            Footer::Upgrade
        );
    }

    #[test]
    fn free_pro_and_ultra_can_be_bought_ultra_is_recommended_the_foot_upgrades() {
        let v = plan_view(&billing(None, None, None), &priced());
        assert_eq!(v.plan, PlanKey::Free);
        let cards: Vec<(PlanKey, bool, &str, &str)> = v.cards.iter().map(|c| (c.key, c.buyable, c.badge.as_str(), c.item_id.as_str())).collect();
        assert_eq!(
            cards,
            [
                (PlanKey::Ultra, true, "추천", PRODUCT_ULTRA),
                (PlanKey::Pro, true, "", PRODUCT_PRO),
                (PlanKey::Free, false, "지금 쓰는 중", "")
            ]
        );
        assert_eq!(v.footer, Footer::Upgrade);
        assert!(v.open);
        assert_eq!(v.header, catalog_text("ko", "billing.planHeader", &[]));
        assert_eq!(v.cards[0].features, ["PRO의 모든 혜택", "PRO의 4배 월간 크레딧"]);
        assert_eq!(v.cards[1].features, ["무료 플랜의 모든 혜택", "무료 플랜의 15배 월간 크레딧", "Push Code 사용"]);
        assert_eq!(v.cards[2].features, ["기본 사용량"]);
    }

    #[test]
    fn ultra_the_current_card_is_not_a_buy_and_the_foot_says_ultra_is_in_use() {
        let v = plan_view(&billing(Some(PlanKey::Ultra), Some("APP_STORE"), Some("app.push.bot")), &priced());
        let card = |key| v.cards.iter().find(|c| c.key == key).unwrap().buyable;
        assert!(!card(PlanKey::Ultra));
        assert!(card(PlanKey::Pro));
        assert_eq!(v.footer, Footer::UltraActive);
        assert_eq!(v.notice_title, "");
    }

    #[test]
    fn a_plan_from_the_push_apps_app_store_subscription_takes_the_buy_buttons_away_and_links_to_subscriptions() {
        let v = plan_view(&billing(PRO, Some("APP_STORE"), Some("app.push.mobile")), &priced());
        assert!(v.cards.iter().all(|c| !c.buyable));
        assert_eq!(v.footer, Footer::None);
        assert_eq!(v.notice_title, "Push 앱에서 구독 중이에요");
        assert_eq!(v.manage_url, MANAGE_SUBSCRIPTIONS_URL);
    }

    #[test]
    fn a_plan_bought_on_the_web_says_so_without_a_link() {
        let v = plan_view(&billing(PRO, Some("STRIPE"), None), &priced());
        assert_eq!(
            (v.footer, v.notice_title.as_str(), v.manage_url.as_str()),
            (Footer::None, "Push에서 구독 중이에요", "")
        );
    }

    #[test]
    fn closed_payments_keep_the_buttons_the_press_says_so() {
        let mut closed = billing(PRO, None, None);
        closed.billing.payments_enabled = Some(false);
        assert!(!plan_view(&closed, &priced()).open);
    }

    #[test]
    fn names_fo_mobiles_refusals_and_says_the_rest_failed() {
        assert_eq!(
            verify_failure_text_in("ko", Some(&refusal(503, "PAYMENTS_DISABLED"))),
            catalog_text("ko", "billing.closed", &[])
        );
        assert_eq!(
            verify_failure_text_in("ko", Some(&refusal(409, "CONFLICT"))),
            catalog_text("ko", "billing.otherAccount", &[])
        );
        assert_eq!(
            verify_failure_text_in("ko", Some(&refusal(400, "VALIDATION_ERROR"))),
            catalog_text("ko", "billing.failed", &[])
        );
        assert_eq!(verify_failure_text_in("ko", None), catalog_text("ko", "billing.failed", &[]));
    }

    #[test]
    fn a_downgrade_to_pro_from_ultra_starts_at_the_next_renewal() {
        assert_eq!(deferred_notice_in("ko", PRODUCT_PRO, "ULTRA"), catalog_text("ko", "billing.deferredPro", &[]));
        assert_eq!(deferred_notice_in("ko", PRODUCT_PRO, "FREE"), "");
        assert_eq!(deferred_notice_in("ko", PRODUCT_ULTRA, "PRO"), "");
    }

    fn held() -> BillingSource {
        billing(Some(PlanKey::Ultra), Some("APP_STORE"), Some(BOT_BUNDLE_ID))
    }

    #[test]
    fn the_same_plan_from_push_bot_app_store_subscription_is_applied() {
        assert!(reflects(&held(), PRODUCT_ULTRA));
    }

    #[test]
    fn another_plan_is_not() {
        let mut b = held();
        b.billing.plan = PRO;
        assert!(!reflects(&b, PRODUCT_ULTRA));
    }

    #[test]
    fn the_push_app_subscription_is_not() {
        let mut b = held();
        b.source_bundle_id = Some("app.push.mobile".into());
        assert!(!reflects(&b, PRODUCT_ULTRA));
    }

    #[test]
    fn a_stripe_subscription_is_not() {
        let mut b = held();
        b.source = Some("STRIPE".into());
        assert!(!reflects(&b, PRODUCT_ULTRA));
    }

    #[test]
    fn a_top_up_is_not() {
        assert!(!reflects(&held(), PRODUCT_TOPUP));
    }

    #[test]
    fn a_refused_verify_is_final_only_for_a_void_plan_purchase() {
        let mut invalid = refusal(400, "VALIDATION_ERROR");
        invalid.message = INVALID_PURCHASE.into();
        assert_eq!(refusal_of(Some(&invalid), PRODUCT_PRO), Refusal::Final);
        assert_eq!(refusal_of(Some(&invalid), PRODUCT_TOPUP), Refusal::Retry);
        assert_eq!(refusal_of(Some(&refusal(409, "CONFLICT")), PRODUCT_TOPUP), Refusal::Final);
        assert_eq!(refusal_of(Some(&refusal(409, "ALREADY_SUBSCRIBED")), PRODUCT_PRO), Refusal::Subscribed);
        assert_eq!(refusal_of(None, PRODUCT_PRO), Refusal::Retry);
        assert_eq!(
            verify_body("p", "jws"),
            json!({ "platform": "APP_STORE", "productId": "p", "signedTransaction": "jws" })
        );
    }
}
