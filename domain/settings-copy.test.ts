import { describe, expect, test } from 'bun:test'
import { businessLines, LEGAL_OPERATOR, marketingResult, toneRowLabel } from './settings-copy'

describe('settings copy', () => {
  test('marketing result names the day and the answer', () => {
    const at = new Date(2026, 10, 9, 12).toISOString()
    expect(marketingResult(true, at, new Date())).toBe('2026년 11월 9일, Push 혜택·이벤트 알림을 받기로 했어요')
    expect(marketingResult(false, at, new Date())).toBe('2026년 11월 9일, Push 혜택·이벤트 알림을 받지 않기로 했어요')
    expect(marketingResult(false, null, new Date(2026, 0, 2))).toBe('2026년 1월 2일, Push 혜택·이벤트 알림을 받지 않기로 했어요')
  })
  test('row labels', () => {
    expect(toneRowLabel('그대로')).toBe('말투 그대로')
  })
  test('business lines list a business operator and none for an individual', () => {
    expect(businessLines(LEGAL_OPERATOR)[0]).toBe('상호 데브씨와이준')
    expect(businessLines({ kind: 'individual', displayName: '홍길동', contactEmail: 'a@b.c' })).toEqual([])
  })
})
