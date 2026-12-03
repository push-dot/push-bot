import { describe, expect, test } from 'bun:test'
import { BILLING_COPY, BOT_BUNDLE_ID, deferredNotice, MANAGE_SUBSCRIPTIONS_URL, PRODUCTS, planOrigin, planView, reflects, verifyFailureText } from './billing'
import { DomainError } from './errors'

const billing = { plan: 'PRO' as const, monthlyMicroCredits: 0, spentMicroCredits: 0 }
const refusal = (status: number, code: string) => new DomainError({ kind: 'invalid', status, code, message: code, details: null })

describe('planOrigin', () => {
  test('reads where the plan was bought from source and sourceBundleId (push-be #489)', () => {
    expect(planOrigin({ ...billing, source: null })).toBe('none')
    expect(planOrigin({ ...billing, source: 'APP_STORE', sourceBundleId: 'app.push.bot' })).toBe('here')
    expect(planOrigin({ ...billing, source: 'APP_STORE', sourceBundleId: 'app.push.mobile' })).toBe('otherAppStore')
    expect(planOrigin({ ...billing, source: 'APP_STORE' })).toBe('otherAppStore')
    expect(planOrigin({ ...billing, source: 'GOOGLE_PLAY', sourceBundleId: 'app.push.mobile' })).toBe('elsewhere')
    expect(planOrigin({ ...billing, source: 'STRIPE', sourceBundleId: null })).toBe('elsewhere')
  })

  test("a FREE plan with a store row left ACTIVE is not another app's subscription", () => {
    expect(planOrigin({ ...billing, plan: 'FREE', source: 'APP_STORE', sourceBundleId: 'app.push.mobile' })).toBe('none')
    expect(planOrigin({ ...billing, plan: null, source: 'APP_STORE', sourceBundleId: 'app.push.mobile' })).toBe('none')
    expect(planView({ ...billing, plan: null, source: 'APP_STORE', sourceBundleId: 'app.push.mobile' }).footer).toBe('upgrade')
  })
})

describe('planView', () => {
  test('FREE: PRO and ULTRA can be bought, ULTRA is recommended, the foot upgrades', () => {
    const v = planView({ ...billing, plan: null })
    expect(v.plan).toBe('FREE')
    expect(v.cards.map((c) => [c.key, c.buyable, c.badge, c.itemId])).toEqual([
      ['ULTRA', true, '추천', PRODUCTS.ULTRA],
      ['PRO', true, '', PRODUCTS.PRO],
      ['FREE', false, '지금 쓰는 중', ''],
    ])
    expect(v.footer).toBe('upgrade')
    expect(v.open).toBe(true)
  })

  test('ULTRA: the current card is not a buy and the foot says ULTRA is in use', () => {
    const v = planView({ ...billing, plan: 'ULTRA', source: 'APP_STORE', sourceBundleId: 'app.push.bot' })
    expect(v.cards.find((c) => c.key === 'ULTRA')?.buyable).toBe(false)
    expect(v.cards.find((c) => c.key === 'PRO')?.buyable).toBe(true)
    expect(v.footer).toBe('ultraActive')
    expect(v.noticeTitle).toBe('')
  })

  test("a plan from the Push app's App Store subscription takes the buy buttons away and links to subscriptions", () => {
    const v = planView({ ...billing, source: 'APP_STORE', sourceBundleId: 'app.push.mobile' })
    expect(v.cards.every((c) => !c.buyable)).toBe(true)
    expect(v.footer).toBe('none')
    expect(v.noticeTitle).toBe('Push 앱에서 구독 중이에요')
    expect(v.manageUrl).toBe(MANAGE_SUBSCRIPTIONS_URL)
  })

  test('a plan bought on the web says so without a link', () => {
    const v = planView({ ...billing, source: 'STRIPE' })
    expect(v.footer).toBe('none')
    expect(v.noticeTitle).toBe('Push에서 구독 중이에요')
    expect(v.manageUrl).toBe('')
  })

  test('closed payments keep the buttons; the press says so (fo-mobile usePaidAction)', () => {
    expect(planView({ ...billing, paymentsEnabled: false }).open).toBe(false)
  })
})

describe('verifyFailureText', () => {
  test("names fo-mobile's refusals and says the rest failed", () => {
    expect(verifyFailureText(refusal(503, 'PAYMENTS_DISABLED'))).toBe(BILLING_COPY.closed)
    expect(verifyFailureText(refusal(409, 'CONFLICT'))).toBe(BILLING_COPY.otherAccount)
    expect(verifyFailureText(refusal(400, 'VALIDATION_ERROR'))).toBe(BILLING_COPY.failed)
    expect(verifyFailureText(new Error('offline'))).toBe(BILLING_COPY.failed)
  })
})

test('a downgrade to PRO from ULTRA starts at the next renewal', () => {
  expect(deferredNotice(PRODUCTS.PRO, 'ULTRA')).toBe(BILLING_COPY.deferredPro)
  expect(deferredNotice(PRODUCTS.PRO, 'FREE')).toBe('')
  expect(deferredNotice(PRODUCTS.ULTRA, 'PRO')).toBe('')
})

describe('reflects', () => {
  const held = { plan: 'ULTRA' as const, monthlyMicroCredits: 0, spentMicroCredits: 0, source: 'APP_STORE' as const, sourceBundleId: BOT_BUNDLE_ID }
  test('the same plan from push-bot App Store subscription is applied', () => {
    expect(reflects(held, PRODUCTS.ULTRA)).toBe(true)
  })
  test.each([
    ['another plan', { ...held, plan: 'PRO' as const }, PRODUCTS.ULTRA],
    ['the Push app subscription', { ...held, sourceBundleId: 'app.push.mobile' }, PRODUCTS.ULTRA],
    ['a Stripe subscription', { ...held, source: 'STRIPE' as const }, PRODUCTS.ULTRA],
    ['a top-up', held, PRODUCTS.TOPUP],
  ])('%s is not', (_, b, itemId) => {
    expect(reflects(b, itemId)).toBe(false)
  })
})
