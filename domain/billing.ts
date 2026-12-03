import { DomainError } from './errors'
import type { BillingLike, PlanKey } from './me'

// Port of fo-mobile features/billing (constants.ts, utils/settle.ts) and features/chat utils/plan.ts (9d2047a4) for
// push-bot's own App Store products (push-be #489: APPLE_BOT_BUNDLE_ID, IAP_BOT_PRODUCT_*).

export const BOT_BUNDLE_ID = 'app.push.bot'

export const PRODUCTS = {
  PRO: 'push.bot.pro.monthly',
  ULTRA: 'push.bot.ultra.monthly',
  TOPUP: 'push.bot.credits.topup',
} as const

export const isConsumable = (itemId: string) => itemId === PRODUCTS.TOPUP

export const BILLING_COPY = {
  failed: '결제하지 못했어요. 잠시 후 다시 시도해 주세요.',
  closed: '지금은 결제할 수 없어요. 잠시 뒤에 다시 해 주세요.',
  otherAccount: '다른 계정에 연결된 구독이에요. 그 계정으로 로그인해 주세요.',
  deferredPro: '다음 결제일부터 PRO로 바뀌어요.',
} as const

export const PLAN_COPY = {
  header: '플랜마다\n쓸 수 있는 양이 달라요',
  current: '지금 쓰는 중',
  recommended: '추천',
  ultraActive: '지금 ULTRA를 쓰고 있어요',
  upgrade: 'ULTRA로 업그레이드',
  buyCredits: '크레딧 구매',
  restore: '구매 복원',
} as const

export const PLANS = [
  { key: 'ULTRA', price: '$100 / 월', features: ['PRO의 4배 사용량', '역량 보완 프로젝트 무제한'] },
  { key: 'PRO', price: '$30 / 월', features: ['FREE의 15배 사용량'] },
  { key: 'FREE', price: '무료', features: ['기본 사용량'] },
] as const satisfies readonly { key: PlanKey; price: string; features: readonly string[] }[]

/** Apple's page for the person's subscriptions, every app's; iOS opens it in the App Store. */
export const MANAGE_SUBSCRIPTIONS_URL = 'https://apps.apple.com/account/subscriptions'

export type StoreSource = 'STRIPE' | 'TOSS' | 'APP_STORE' | 'GOOGLE_PLAY'
export type BillingSource = BillingLike & { source?: StoreSource | null; sourceBundleId?: string | null }

/** Where the plan's subscription was bought: here, another app's App Store subscription (managed in iOS), or elsewhere. */
export type PlanOrigin = 'none' | 'here' | 'otherAppStore' | 'elsewhere'

/** A FREE plan is never another app's: push-be may keep an expired store row ACTIVE when its EXPIRED notice was missed. */
export const planOrigin = (b: BillingSource): PlanOrigin => {
  if (!b.source || (b.plan ?? 'FREE') === 'FREE') return 'none'
  if (b.source === 'APP_STORE') return b.sourceBundleId === BOT_BUNDLE_ID ? 'here' : 'otherAppStore'
  return 'elsewhere'
}

export const ORIGIN_NOTICE: Record<PlanOrigin, { title: string; body: string; manage: boolean } | null> = {
  none: null,
  here: null,
  otherAppStore: { title: 'Push 앱에서 구독 중이에요', body: '플랜은 구독 관리에서 바꿀 수 있어요.', manage: true },
  elsewhere: { title: 'Push에서 구독 중이에요', body: '플랜은 구독한 곳에서 바꿀 수 있어요.', manage: false },
}

/** fo-mobile paymentsOpen: closed only when push-be says so (PAYMENTS_ENABLED off). */
export const paymentsOpen = (b: Pick<BillingLike, 'paymentsEnabled'>) => b.paymentsEnabled !== false

export const planBadge = (key: PlanKey, current: PlanKey) => (key === current ? PLAN_COPY.current : key === 'ULTRA' ? PLAN_COPY.recommended : '')

export type PlanCardView = { key: PlanKey; price: string; badge: string; current: boolean; buyable: boolean; itemId: string; features: string[] }

export type PlanView = {
  header: string
  plan: PlanKey
  open: boolean
  cards: PlanCardView[]
  /** The footer: buy ULTRA, or the disabled 지금 ULTRA를 쓰고 있어요 on ULTRA; empty under a notice. */
  footer: 'upgrade' | 'ultraActive' | 'none'
  noticeTitle: string
  noticeBody: string
  manageUrl: string
}

export const planView = (b: BillingSource): PlanView => {
  const plan = b.plan ?? 'FREE'
  const notice = ORIGIN_NOTICE[planOrigin(b)]
  const productOf = (key: PlanKey) => (key === 'FREE' ? '' : PRODUCTS[key])
  return {
    header: PLAN_COPY.header,
    plan,
    open: paymentsOpen(b),
    cards: PLANS.map((p) => ({
      key: p.key,
      price: p.price,
      features: [...p.features],
      badge: planBadge(p.key, plan),
      current: p.key === plan,
      buyable: !notice && p.key !== 'FREE' && p.key !== plan,
      itemId: productOf(p.key),
    })),
    footer: notice ? 'none' : plan === 'ULTRA' ? 'ultraActive' : 'upgrade',
    noticeTitle: notice?.title ?? '',
    noticeBody: notice?.body ?? '',
    manageUrl: notice?.manage ? MANAGE_SUBSCRIPTIONS_URL : '',
  }
}

const VERIFY_ERROR_TEXT: Readonly<Record<string, string>> = {
  PAYMENTS_DISABLED: BILLING_COPY.closed,
  CONFLICT: BILLING_COPY.otherAccount,
}

/** fo-mobile verifyFailedMessage: why POST billing/iap/verify refused a purchase. */
export const verifyFailureText = (error: unknown) =>
  error instanceof DomainError ? (VERIFY_ERROR_TEXT[error.failure.code] ?? BILLING_COPY.failed) : BILLING_COPY.failed

/** push-be verifyIap's refusal of a purchase that is itself void: expired, REPLACED, or a sandbox one it does not take. */
const INVALID_PURCHASE = 'purchase is not valid'

/**
 * What a refused verify means for the transaction (push-be develop verifyIap). `final`: no later verify changes it, so
 * it is finished and stops coming back. `subscribed`: 409 ALREADY_SUBSCRIBED, which push-be also answers to a renewal it
 * already applied, so the settle reads billing before it decides. `retry`: everything else stays unfinished, so a
 * server-side fault (a request field, a signature or root certificate, a product or bundle setting) never costs a paid
 * purchase. A top-up is never final on `purchase is not valid`: push-be answers that to a missing bundle setting too, and
 * consuming one cannot be undone, while a finished plan stays in the store for a restore.
 */
export type Refusal = 'final' | 'subscribed' | 'retry'

export const refusalOf = (error: unknown, itemId: string): Refusal => {
  if (!(error instanceof DomainError)) return 'retry'
  const { code, details, message } = error.failure
  if (code === 'CONFLICT') return 'final'
  if (code === 'ALREADY_SUBSCRIBED') return 'subscribed'
  const invalid = code === 'VALIDATION_ERROR' && details === null && message === INVALID_PURCHASE
  return invalid && !isConsumable(itemId) ? 'final' : 'retry'
}

const PLAN_OF_PRODUCT: Readonly<Record<string, PlanKey>> = { [PRODUCTS.PRO]: 'PRO', [PRODUCTS.ULTRA]: 'ULTRA' }

/** Billing already holds this plan from push-bot's own App Store subscription: the purchase is applied. */
export const reflects = (b: BillingSource, itemId: string) =>
  b.source === 'APP_STORE' && b.sourceBundleId === BOT_BUNDLE_ID && PLAN_OF_PRODUCT[itemId] !== undefined && b.plan === PLAN_OF_PRODUCT[itemId]

/** A downgrade to PRO in the same App Store group starts at the next renewal. */
export const deferredNotice = (itemId: string, plan: string) => (itemId === PRODUCTS.PRO && plan === 'ULTRA' ? BILLING_COPY.deferredPro : '')

/**
 * A store transaction as the settle loop needs it; `jws` is App Store's signedTransaction (null under Exact's agent store),
 * `account` the user id it was bought for (Apple's appAccountToken, lower case), absent when it was bought without one.
 */
export type StoreItem = { itemId: string; purchaseToken: string; purchased: boolean; jws: string | null; account?: string }

export type VerifyBody = { platform: 'APP_STORE'; productId: string; signedTransaction: string }

export const verifyBody = (item: StoreItem & { jws: string }): VerifyBody => ({ platform: 'APP_STORE', productId: item.itemId, signedTransaction: item.jws })
