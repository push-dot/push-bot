pub const BOT_BUNDLE_ID: &str = "app.push.bot";
pub const PRODUCT_PRO: &str = "push.bot.pro.monthly";
pub const PRODUCT_ULTRA: &str = "push.bot.ultra.monthly";
pub const PRODUCT_TOPUP: &str = "push.bot.credits.topup";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallbackProduct {
    pub item_id: &'static str,
    pub display_price: &'static str,
}

pub const FALLBACK_PRODUCTS: [FallbackProduct; 3] = [
    FallbackProduct {
        item_id: PRODUCT_ULTRA,
        display_price: "₩149,000",
    },
    FallbackProduct {
        item_id: PRODUCT_PRO,
        display_price: "₩44,000",
    },
    FallbackProduct {
        item_id: PRODUCT_TOPUP,
        display_price: "₩14,000",
    },
];
pub const MANAGE_SUBSCRIPTIONS_URL: &str = "https://apps.apple.com/account/subscriptions";
pub const APP_STORE: &str = "APP_STORE";
pub const INVALID_PURCHASE: &str = "purchase is not valid";
pub const VERIFY_MAX_BYTES: u32 = 1 << 20;
pub const PAID_TERMS_URL: &str = "https://push.devcyjoon.tech/paid-terms";

pub const SUBSCRIPTION_TERMS: [&str; 6] = [
    "billing.terms.subscription.1",
    "billing.terms.subscription.2",
    "billing.terms.subscription.3",
    "billing.terms.subscription.4",
    "billing.terms.subscription.5",
    "billing.terms.subscription.6",
];

pub const CREDIT_TERMS: [&str; 4] = [
    "billing.terms.credit.1",
    "billing.terms.credit.2",
    "billing.terms.credit.3",
    "billing.terms.credit.4",
];
