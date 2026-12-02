import { describe, expect, test } from 'bun:test'
import { businessLines, LEGAL_OPERATOR, legalSubtitle, marketingResult, themeRowLabel, toneRowLabel } from './settings-copy'

describe('settings copy', () => {
  test('marketing result names the day and the answer', () => {
    const at = new Date(2026, 10, 9, 12).toISOString()
    expect(marketingResult(true, at, new Date())).toBe('2026년 11월 9일, Push 혜택·이벤트 알림을 받기로 했어요')
    expect(marketingResult(false, at, new Date())).toBe('2026년 11월 9일, Push 혜택·이벤트 알림을 받지 않기로 했어요')
    expect(marketingResult(false, null, new Date(2026, 0, 2))).toBe('2026년 1월 2일, Push 혜택·이벤트 알림을 받지 않기로 했어요')
  })
  test('row labels', () => {
    expect(themeRowLabel('라이트')).toBe('라이트 테마')
    expect(toneRowLabel('그대로')).toBe('말투 그대로')
  })
  test('business lines list the operator; the operator name shows only for an individual', () => {
    expect(businessLines(LEGAL_OPERATOR)[0]).toBe('상호 데브씨와이준')
    expect(businessLines({ kind: 'individual', displayName: '홍길동', contactEmail: 'a@b.c' })).toEqual([])
    expect(legalSubtitle('privacyPolicy', '시행일 2026년 11월 9일 · 버전 1.0')).toBe('시행일 2026년 11월 9일 · 버전 1.0')
    expect(legalSubtitle('privacyPolicy', '시행일', { kind: 'individual', displayName: '홍길동', contactEmail: 'a@b.c' })).toBe('시행일 · 운영자 홍길동')
    expect(legalSubtitle('marketingConsent', '시행일', { kind: 'individual', displayName: '홍길동', contactEmail: 'a@b.c' })).toBe('시행일')
  })
})
