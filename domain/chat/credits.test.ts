import { describe, expect, test } from 'bun:test'
import { creditBanner } from './credits'

const billing = (over: Record<string, unknown> = {}) => ({
  plan: 'FREE' as const,
  monthlyMicroCredits: 600_000,
  spentMicroCredits: 600_000,
  creditsRefillAt: '2026-12-31T03:00:00Z',
  ...over,
})

describe('credit banner (fo-mobile creditBanner)', () => {
  test('FREE and PRO name the refill day and offer the plan', () => {
    expect(creditBanner(billing())).toEqual({ spent: true, text: '사용량을 모두 썼어요\n12월 31일에 채워져요', label: '플랜 업그레이드' })
    expect(creditBanner(billing({ plan: 'PRO', creditsRefillAt: undefined }))).toMatchObject({ text: '사용량을 모두 썼어요', label: '플랜 업그레이드' })
  })

  test('ULTRA offers credits, and closed payments offer nothing', () => {
    expect(creditBanner(billing({ plan: 'ULTRA' }))).toEqual({ spent: true, text: '사용량을 모두 썼어요', label: '크레딧 구매' })
    expect(creditBanner(billing({ paymentsEnabled: false })).label).toBe('')
    expect(creditBanner(billing({ plan: 'ULTRA', paymentsEnabled: false })).label).toBe('')
  })

  test('credits left, no monthly credits, an unknown plan or no billing are not spent', () => {
    expect(creditBanner(billing({ spentMicroCredits: 1 })).spent).toBe(false)
    expect(creditBanner(billing({ monthlyMicroCredits: 0, spentMicroCredits: 0 })).spent).toBe(false)
    expect(creditBanner(billing({ plan: null }))).toMatchObject({ text: '사용량을 모두 썼어요', label: '' })
    expect(creditBanner(null)).toEqual({ spent: false, text: '사용량을 모두 썼어요', label: '' })
  })
})
