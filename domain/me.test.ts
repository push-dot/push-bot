import { describe, expect, test } from 'bun:test'
import { DomainError } from './errors'
import {
  agoText,
  careerPeriod,
  careersFromDrafts,
  currentRole,
  monthDayText,
  parseTenure,
  parseYm,
  refillText,
  replyFor,
  skillsFit,
  skillsFromText,
  tenureText,
  toCareer,
  toCareerDraft,
  toE164,
  usageByBot,
  usagePercent,
} from './me'

const CREDIT = 6000

describe('usage', () => {
  test('percent rounds credits and clamps to 0..100', () => {
    expect(usagePercent(30 * CREDIT, 100 * CREDIT)).toBe(30)
    expect(usagePercent(150 * CREDIT, 100 * CREDIT)).toBe(100)
    expect(usagePercent(-5 * CREDIT, 100 * CREDIT)).toBe(0)
  })
  test('a plan without monthly credits has no percent', () => {
    expect(usagePercent(0, 0)).toBe(-1)
  })
  test('per Bot percent follows the same total', () => {
    const rows = usageByBot({
      plan: 'PRO',
      monthlyMicroCredits: 100 * CREDIT,
      spentMicroCredits: 0,
      usageByBot: [{ id: 'b', name: 'Bot A', usedMicroCredits: 25 * CREDIT }],
    })
    expect(rows).toEqual([{ name: 'Bot A', percent: 25 }])
    expect(usageByBot({ plan: 'FREE', monthlyMicroCredits: 0, spentMicroCredits: 0, usageByBot: [{ id: 'b', name: 'x', usedMicroCredits: 1 }] })).toEqual([])
  })
})

describe('copy', () => {
  test('tenure, refill and day text', () => {
    expect(tenureText(3)).toBe('3년차')
    expect(tenureText(null)).toBe('연차')
    expect(monthDayText('2026-12-05T00:00:00')).toBe('12월 5일')
    expect(monthDayText(undefined)).toBe('')
    expect(refillText('12월 5일')).toBe('12월 5일에 다시 채워져요.')
    expect(refillText('')).toBe('')
  })
  test('ago text', () => {
    const now = Date.parse('2026-12-03T12:00:00Z')
    expect(agoText('2026-12-03T11:59:30Z', now)).toBe('방금')
    expect(agoText('2026-12-03T11:30:00Z', now)).toBe('30분 전')
    expect(agoText('2026-12-03T09:00:00Z', now)).toBe('3시간 전')
    expect(agoText('2026-12-02T10:00:00Z', now)).toBe('어제')
  })
})

describe('profile', () => {
  test('current role is the open career, else the headline', () => {
    expect(currentRole({ headline: 'H', careers: [{ role: 'old', endedOn: '2020-01' }, { role: 'now' }] })).toBe('now')
    expect(currentRole({ headline: 'H', careers: [] })).toBe('H')
  })
  test('skills are trimmed and unique', () => {
    expect(skillsFromText('React, Go,\nreact, , Go')).toEqual(['React', 'Go', 'react'])
  })
})

describe('phone', () => {
  test('national and E.164 forms map to E.164', () => {
    expect(toE164('010-1234-5678')).toBe('+821012345678')
    expect(toE164('+821012345678')).toBe('+821012345678')
    expect(toE164('02-123-4567')).toBe('')
  })
})

describe('reply failure', () => {
  const fail = (status: number, code: string, kind: 'network' | 'forbidden' | 'conflict' | 'invalid' | 'rateLimited' | 'server') =>
    new DomainError({ kind, status, code, message: code, details: null })
  test('maps push-be codes to copy', () => {
    expect(replyFor(fail(403, 'REAUTH_REQUIRED', 'forbidden')).error).toContain('10분')
    expect(replyFor(fail(409, 'INVITE_LIMIT', 'conflict')).error).toBe('초대 링크를 모두 만들었어요.')
    expect(replyFor(fail(0, 'NETWORK_ERROR', 'network')).error).toContain('네트워크')
    expect(replyFor(fail(429, 'RATE_LIMITED', 'rateLimited')).ok).toBe(false)
    expect(replyFor(new Error('x')).error).toBe('잠시 뒤에 다시 시도해 주세요.')
  })
})

describe('careers', () => {
  const draft = { key: 'k', company: ' A ', role: 'dev', start: '2020.3', end: '', current: true, description: ' x ' }
  test('parses year and month', () => {
    expect(parseYm('2024.02')).toBe('2024-02')
    expect(parseYm('2024-2')).toBe('2024-02')
    expect(parseYm('2024.13')).toBe('')
    expect(parseYm('24.02')).toBe('')
  })
  test('a draft becomes a career, or null when incomplete or reversed', () => {
    expect(toCareer(draft)).toEqual({ company: 'A', role: 'dev', startedOn: '2020-03-01', endedOn: null, description: 'x' })
    // push-be dateOf takes YYYY-MM-DD only; a bare YYYY-MM is a 400.
    const sent = toCareer({ ...draft, current: false, end: '2024.02' })
    expect(sent?.startedOn).toMatch(/^\d{4}-\d{2}-\d{2}$/)
    expect(sent?.endedOn).toBe('2024-02-29')
    expect(toCareer({ ...draft, current: false, end: '2019.01' })).toBeNull()
    expect(toCareer({ ...draft, current: false, end: '' })).toBeNull()
    expect(toCareer({ ...draft, role: ' ' })).toBeNull()
    expect(careersFromDrafts([draft, { ...draft, company: '' }])).toBeNull()
  })
  test('round trip keeps the period text', () => {
    const c = { company: 'A', role: 'dev', startedOn: '2020-03-01', endedOn: '2021-04-30', description: '' }
    expect(careerPeriod(c)).toBe('2020.03 – 2021.04')
    expect(toCareerDraft(c, 0).start).toBe('2020.03')
    expect(toCareer(toCareerDraft(c, 0))).toEqual(c)
  })
})

describe('careers without a start', () => {
  // push-be stores startedOn: null (a document applied to the profile), so the profile must still read and save.
  const c = { company: 'A', role: 'dev', startedOn: null, endedOn: null, description: '' }
  test('a null start reads as empty, a new row still asks for it', () => {
    expect(careerPeriod(c)).toBe('현재')
    expect(careerPeriod({ ...c, endedOn: '2024-02-10' })).toBe('– 2024.02')
    expect(toCareerDraft(c, 0).start).toBe('')
    expect(toCareer({ ...toCareerDraft(c, 0), key: 'new-0' })).toBeNull()
  })
  test('a saved row with no start saves without one, a row that had a start cannot drop it', () => {
    expect(toCareer(toCareerDraft(c, 0))).toEqual(c)
    expect(toCareer({ ...toCareerDraft(c, 0), start: '2020.03' })?.startedOn).toBe('2020-03-01')
    expect(toCareer({ ...toCareerDraft({ ...c, startedOn: '2020-03-01' }, 0), start: '' })).toBeNull()
  })
})

describe('careers keep the saved day', () => {
  const saved = { company: 'A', role: 'dev', startedOn: '2023-03-15', endedOn: '2024-02-10', description: '' }
  test('a row left alone saves the dates it had', () => {
    expect(careersFromDrafts([toCareerDraft(saved, 0)])).toEqual([saved])
  })
  test('a month changed gets the first or last day, a moved row keeps its own saved day', () => {
    const other = { ...saved, company: 'B', startedOn: '2019-05-20', endedOn: null }
    const drafts = [toCareerDraft(other, 1), { ...toCareerDraft(saved, 0), end: '2024.03' }]
    expect(careersFromDrafts(drafts)).toEqual([other, { ...saved, endedOn: '2024-03-31' }])
  })
  test('a draft judges its own row, however the profile has changed since', () => {
    // The key holds the dates the draft was made from: another device reordering the careers moves nothing here.
    const draft = toCareerDraft(saved, 5)
    expect(toCareer({ ...draft, key: draft.key.replace('-5:', '-0:') })).toEqual(saved)
  })
})

describe('tenure and send-code copy', () => {
  test('tenure is whole years 0..20, empty clears, anything else is refused', () => {
    expect(parseTenure('')).toBeNull()
    expect(parseTenure('3')).toBe(3)
    expect(parseTenure('20')).toBe(20)
    expect(parseTenure('3.5')).toBeUndefined()
    expect(parseTenure('21')).toBeUndefined()
    expect(parseTenure('abc')).toBeUndefined()
  })
  test('invalid means the code is wrong only where the caller says so', () => {
    const invalid = new DomainError({ kind: 'invalid', status: 400, code: 'X', message: 'x', details: null })
    expect(replyFor(invalid).error).toBe('잠시 뒤에 다시 시도해 주세요.')
    expect(replyFor(invalid, undefined, '인증번호가 맞지 않아요. 다시 확인해 주세요.').error).toContain('인증번호')
    expect(replyFor(new Error('x'), '탈퇴하지 못했어요. 잠시 후 다시 시도해 주세요.').error).toContain('탈퇴')
    expect(replyFor(new DomainError({ kind: 'invalid', status: 422, code: 'PHONE_MISSING', message: 'x', details: null })).error).toContain('전화번호')
  })
})

describe('skills limits', () => {
  test('fits push-be: 50 skills of 40 characters', () => {
    expect(skillsFit(Array.from({ length: 50 }, () => 'a'.repeat(40)))).toBe(true)
    expect(skillsFit(Array.from({ length: 51 }, (_, i) => `s${i}`))).toBe(false)
    expect(skillsFit(['a'.repeat(41)])).toBe(false)
  })
})

test('a skills list push-be refuses says the limits', () => {
  const refused = new DomainError({ kind: 'invalid', status: 422, code: 'SKILLS_INVALID', message: 'x', details: null })
  expect(replyFor(refused).error).toContain('50개')
})
