import { describe, expect, test } from 'bun:test'
import { keepHangulWords } from '../text'
import { asLink, limitCopy, linkResult, postingMeta, postingRow } from './create'

describe('create', () => {
  test('a link is recognised with or without the scheme', () => {
    expect(asLink(' https://wanted.co.kr/wd/1 ')).toBe('https://wanted.co.kr/wd/1')
    expect(asLink('wanted.co.kr/wd/1')).toBe('https://wanted.co.kr/wd/1')
    expect(asLink('토스 백엔드')).toBeNull()
    expect(asLink('toss.im')).toBeNull()
  })
  test('posting meta joins deadline, career and location', () => {
    const deadline = new Date(2026, 11, 25)
    expect(postingMeta({ deadline, careerMin: 0, careerMax: 0 })).toBe('마감 12월 25일 · 신입 가능')
    expect(postingMeta({ deadline: null, careerMin: 3, careerMax: 5, location: '서울' }, true)).toBe('상시 채용 · 경력 3–5년 · 서울')
    expect(postingMeta({ deadline: null, careerMin: 2, careerMax: null })).toBe('상시 채용 · 경력 2년 이상')
  })
  test('a found link becomes a posting row with its host; anything else is not a posting', () => {
    const found = linkResult({
      status: 'found',
      postingId: 'p',
      company: '토스',
      title: '서버',
      deadline: null,
      careerMin: 0,
      careerMax: null,
      location: '서울',
      host: 'toss.im',
    })
    expect(found).toEqual({
      status: 'found',
      row: { postingId: 'p', company: '토스', title: '서버', meta: '상시 채용 · 신입 가능 · 서울', line: keepHangulWords('토스 · 서버'), host: 'toss.im' },
    })
    expect(linkResult({ status: 'not_a_posting' })).toEqual({ status: 'notAPosting' })
    expect(postingRow({ id: 'p', company: '토스', title: '서버', deadline: '2026-12-25', careerMin: 1, careerMax: 3 }).meta).toBe('마감 12월 25일 · 경력 1–3년')
  })
  test('the limit view marks the current plan and says unlimited', () => {
    const copy = limitCopy({ plan: 'PRO', max: 10, used: 10, table: { FREE: 3, PRO: 10, ULTRA: null } })
    expect(copy.title).toBe(keepHangulWords('Bot을 10개까지 만들 수 있어요'))
    expect(copy.rows).toEqual([
      { plan: 'FREE', value: '3개', current: false },
      { plan: 'PRO', value: '10개', current: true },
      { plan: 'ULTRA', value: '무제한', current: false },
    ])
    expect(limitCopy({ plan: 'ULTRA', max: null, used: 1, table: { FREE: 3, PRO: 10, ULTRA: null } }).title).toBe(
      keepHangulWords('Bot을 무제한으로 만들 수 있어요'),
    )
  })
})
