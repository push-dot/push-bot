pub const BOT_BUNDLE_ID: &str = "app.push.bot";
pub const PRODUCT_PRO: &str = "push.bot.pro.monthly";
pub const PRODUCT_ULTRA: &str = "push.bot.ultra.monthly";
pub const PRODUCT_TOPUP: &str = "push.bot.credits.topup";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallbackProduct {
    pub item_id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub display_price: &'static str,
}

pub const FALLBACK_PRODUCTS: [FallbackProduct; 3] = [
    FallbackProduct {
        item_id: PRODUCT_ULTRA,
        title: "ULTRA",
        description: "",
        display_price: "₩149,000",
    },
    FallbackProduct {
        item_id: PRODUCT_PRO,
        title: "PRO",
        description: "",
        display_price: "₩44,000",
    },
    FallbackProduct {
        item_id: PRODUCT_TOPUP,
        title: "크레딧 1,500",
        description: "1,500 크레딧을 충전해요",
        display_price: "₩14,000",
    },
];
pub const MANAGE_SUBSCRIPTIONS_URL: &str = "https://apps.apple.com/account/subscriptions";
pub const APP_STORE: &str = "APP_STORE";
pub const INVALID_PURCHASE: &str = "purchase is not valid";

pub const BILLING_FAILED: &str = "결제하지 못했어요. 잠시 후 다시 시도해 주세요.";
pub const BILLING_CLOSED: &str = "지금은 결제할 수 없어요. 잠시 뒤에 다시 해 주세요.";
pub const BILLING_OTHER_ACCOUNT: &str = "다른 계정에 연결된 구독이에요. 구독한 Apple 계정으로 로그인해 주세요.";
pub const BILLING_DEFERRED_PRO: &str = "다음 결제일부터 PRO로 바뀌어요.";
pub const BILLING_RESTORED: &str = "구매 항목을 복원했어요.";

pub const PLAN_HEADER: &str = "Push 업그레이드하기";
pub const PLAN_CURRENT: &str = "지금 쓰는 중";
pub const PLAN_RECOMMENDED: &str = "추천";
pub const PLAN_ULTRA_ACTIVE: &str = "지금 ULTRA를 쓰고 있어요";
pub const PLAN_UPGRADE: &str = "ULTRA로 업그레이드";
pub const PLAN_BUY_CREDITS: &str = "크레딧 구매";
pub const PLAN_RESTORE: &str = "구매 항목 복원";

pub const PRICE_PER_MONTH: &str = " / 1개월 (부가세 포함)";
pub const VAT_INCLUDED: &str = " (부가세 포함)";
pub const PRICE_FREE: &str = "무료";
pub const PAID_TERMS_URL: &str = "https://push.devcyjoon.tech/paid-terms";
pub const REFUND_NOTICE: &str = "쓰기 시작한 크레딧과 사용량은 청약철회가 안 돼요. 환불은 App Store나 support@push.devcyjoon.tech로 요청해 주세요.";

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
