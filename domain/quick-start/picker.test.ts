import { describe, expect, test } from 'bun:test'
import { changeView, dday, docMeta, pickSections, postingMeta, withMaterial } from './picker'

const now = new Date(2026, 11, 3, 12)
const doc = (id: string, size = 120_400) => ({ id, fileName: `${id}.pdf`, size, createdAt: '2026-12-01T03:00:00Z' })
const posting = { id: 'p1', company: '토스', title: '서버 개발자', location: '서울', careerMin: 3, careerMax: 5, deadline: '2026-12-10' }

describe('자료 고르기', () => {
  test('rows read as fo-mobile: file size and day, posting place, career and D-day', () => {
    expect(docMeta(doc('a'))).toBe('120KB · 12월 1일')
    expect(docMeta(doc('a', 2_340_000))).toBe('2.3MB · 12월 1일')
    expect(postingMeta(posting, now)).toBe('서울 · 경력 3–5년 · D-7')
    expect(postingMeta({ ...posting, careerMin: 0, careerMax: null, deadline: null }, now)).toBe('서울 · 신입')
    expect(dday('2026-12-03T23:00:00', now)).toBe('D-Day')
    expect(dday('2026-12-01', now)).toBe('마감')
    expect(pickSections([doc('a')], [posting], now).map((s) => [s.title, s.rows[0]?.title])).toEqual([
      ['서류', 'a'],
      ['북마크', '토스 · 서버 개발자'],
    ])
  })

  test('a pick joins the draft after a space', () => {
    expect(withMaterial('', '이력서')).toBe('이력서')
    expect(withMaterial('이걸로', '이력서')).toBe('이걸로 이력서')
  })
})

describe('바꾸기', () => {
  test('the menu names the material and offers four places', () => {
    const v = changeView('menu', '포트폴리오.pdf', [], [], now)
    expect(v.title).toBe('어떤 자료로 바꿀까요?')
    expect(v.message).toBe('포트폴리오')
    expect(v.rows.map((r) => [r.label, r.chevron])).toEqual([
      ['내 서류에서', true],
      ['북마크한 공고에서', true],
      ['파일에서 고르기', false],
      ['링크 붙여넣기', true],
    ])
  })

  test('a list shows its three newest rows and 전체 보기 past them; an empty one says so', () => {
    const docs = changeView(
      'docs',
      '',
      ['a', 'b', 'c', 'd'].map((id) => doc(id)),
      [],
      now,
    )
    expect(docs.rows.map((r) => r.label)).toEqual(['a', 'b', 'c'])
    expect(docs.more).toBe(true)
    expect(changeView('bookmarks', '', [], [], now)).toEqual({ title: '북마크한 공고', message: '북마크한 공고가 아직 없어요', rows: [], more: false })
  })
})
