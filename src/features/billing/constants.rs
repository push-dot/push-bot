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
pub const PAID_TERMS_URL: &str = "https://push.devcyjoon.tech/paid-terms";

pub const SUBSCRIPTION_TERMS: [&str; 6] = [
    "PRO와 ULTRA는 1개월 구독이에요. 해지하지 않으면 매달 같은 금액이 자동으로 결제돼요.",
    "해지는 iPhone 설정 › Apple ID › 구독에서 할 수 있어요. 해지해도 결제한 기간이 끝날 때까지 쓸 수 있어요.",
    "결제한 날부터 7일 안에 청약을 철회할 수 있어요. 다만 이미 쓴 사용량은 디지털 콘텐츠라서 철회할 수 없어요.",
    "환불은 App Store에 요청해 주세요.",
    "미성년자가 법정대리인의 동의 없이 결제하면 본인이나 법정대리인이 결제를 취소할 수 있어요.",
    "크레딧은 Bot이 일한 양에 따라 줄어요. 플랜마다 쓰는 AI 모델이 달라서 같은 크레딧으로 할 수 있는 대화 수는 달라질 수 있어요.",
];

pub const CREDIT_TERMS: [&str; 4] = [
    "크레딧은 한 번만 결제하는 상품이에요. 사용 기한이 없고 플랜이 끝나도 남아 있어요.",
    "결제한 날부터 7일 안에 쓰지 않은 크레딧은 철회할 수 있어요. 이미 쓴 크레딧은 철회할 수 없어요.",
    "환불되면 그 결제로 받은 크레딧만큼 잔액에서 회수해요.",
    "미성년자가 법정대리인의 동의 없이 결제하면 본인이나 법정대리인이 결제를 취소할 수 있어요.",
];
