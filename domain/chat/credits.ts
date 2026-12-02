import { type BillingLike, monthDayText } from '../me'

// Port of fo-mobile features/chat/utils/header-state.ts creditBanner and hooks.ts useChatLimit (9d2047a4).

/**
 * `spent`: the plan's credits are used up; the chat also shows the banner when a send was refused for credits.
 * `label`: the button, "" for none. Both buttons open the plan screen: this app sells nothing in it yet.
 */
export type CreditBanner = { spent: boolean; text: string; label: string }

/** A refused send locks the composer until the plan changes, its allowance grows or credits come back (bought or refilled). */
export const refusalCleared = (atRefusal: BillingLike, now: BillingLike) =>
  now.plan !== atRefusal.plan || now.monthlyMicroCredits > atRefusal.monthlyMicroCredits || now.spentMicroCredits < atRefusal.spentMicroCredits

export const CREDIT_COPY = { spent: '사용량을 모두 썼어요', refill: '에 채워져요', plan: '플랜 업그레이드', credits: '크레딧 구매' } as const

export const creditBanner = (billing: BillingLike): CreditBanner => {
  const spent = billing.monthlyMicroCredits > 0 && billing.spentMicroCredits >= billing.monthlyMicroCredits
  // fo-mobile paymentsOpen: payments are open unless the server says they are not.
  const open = billing.paymentsEnabled !== false
  if (billing.plan === null) return { spent, text: CREDIT_COPY.spent, label: '' }
  if (billing.plan === 'ULTRA') return { spent, text: CREDIT_COPY.spent, label: open ? CREDIT_COPY.credits : '' }
  const day = monthDayText(billing.creditsRefillAt)
  return { spent, text: day ? `${CREDIT_COPY.spent}\n${day}${CREDIT_COPY.refill}` : CREDIT_COPY.spent, label: open ? CREDIT_COPY.plan : '' }
}
