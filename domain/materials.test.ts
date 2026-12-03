import { describe, expect, test } from 'bun:test'
import type { Material, MaterialDetail, MaterialsPage } from '../data/api/contract/bot-contract'
import { deleteCopy, detailView, fullLinkUrl, hostOf, isWebUrl, linkDraft, linkKindFromUrl, materialsView, searchEmptyTitle } from './materials'

const now = new Date(2026, 10, 9, 15, 0)
const iso = (m: number, d: number) => new Date(2026, m - 1, d, 15).toISOString()
const moapay = { id: 'b1', kind: 'company', displayName: '모아페이', color: 'teal' } as const

const file: Material = {
  kind: 'file',
  id: 'f1',
  title: '서준_이력서.pdf',
  mimeType: 'application/pdf',
  size: 312_000,
  pageCount: 2,
  origin: 'AI',
  createdBy: moapay,
  updatedAt: iso(11, 2),
}
const doc: Material = { kind: 'document', id: 'd1', title: '기본 이력서', docKind: 'RESUME', origin: 'UPLOAD', createdBy: null, updatedAt: iso(7, 15) }
const posting = (deadline: string | null): Material => ({
  kind: 'posting',
  id: 'p1',
  title: '서버 개발자',
  company: '도토리',
  deadline,
  closed: false,
  careerMin: 3,
  careerMax: null,
  employmentType: 'full_time',
  location: '서울',
  bookmarkedAt: iso(10, 30),
})
const link = (url: string, host: string, linkKind: 'github' | 'blog' | 'job'): Material => ({
  kind: 'link',
  id: 'l1',
  title: 'x',
  url,
  host,
  linkKind,
  addedAt: iso(10, 3),
  lastCheckedAt: null,
  lastCheckOk: null,
})

const page = (items: Material[][]): MaterialsPage => ({
  counts: { doc: 3, bookmark: 1, link: 1 },
  sections: (['doc', 'bookmark', 'link'] as const).map((section, i) => ({ section, items: items[i] ?? [], nextCursor: null })),
})

describe('materialsView', () => {
  test('rows are section headers followed by their materials, with fo-mobile copy', () => {
    const view = materialsView(page([[file, doc], [posting('2026-11-12')], [link('https://github.com/seojun-kim', 'github.com', 'github')]]), 'all', '', now)
    expect(view.state).toBe('list')
    expect(view.rows.map((r) => [r.type, r.title, r.sub, r.count])).toEqual([
      ['section', '서류', '', 3],
      ['material', '서준_이력서', '11월 2일 · 모아페이 Bot이 만듦', 0],
      ['material', '기본 이력서', 'Push 프로필 · 7월 15일', 0],
      ['section', '북마크', '', 1],
      ['material', '도토리 · 서버 개발자', '공고 · 마감 11월 12일(D-3) · 북마크 10월 30일', 0],
      ['section', '링크', '', 1],
      ['material', 'github.com/seojun-kim', '링크 · GitHub · 10월 3일 추가', 0],
    ])
  })

  test('a row carries its delete question and confirmation', () => {
    const row = materialsView(page([[file]]), 'all', '', now).rows[1]
    expect(row).toMatchObject({ askTitle: '‘서준_이력서’를 삭제할까요?', done: '서류를 삭제했어요' })
  })

  test('a posting without a deadline is always open; a far deadline has no countdown', () => {
    expect(materialsView(page([[], [posting(null)]]), 'all', '', now).rows[1]?.sub).toBe('공고 · 상시 채용 · 북마크 10월 30일')
    expect(materialsView(page([[], [posting('2026-12-20')]]), 'all', '', now).rows[1]?.sub).toBe('공고 · 마감 12월 20일 · 북마크 10월 30일')
  })

  test('LinkedIn hosts get their own label', () => {
    const rows = materialsView(page([[], [], [link('https://linkedin.com/in/a', 'linkedin.com', 'job')]]), 'all', '', now).rows
    expect(rows[1]?.sub).toBe('링크 · LinkedIn · 10월 3일 추가')
  })

  test('empty states name the next step per tab; a search shows its own copy', () => {
    expect(materialsView(page([]), 'link', '', now)).toMatchObject({
      state: 'empty',
      title: '저장한 링크가 없어요',
      action: 'link',
      actionLabel: '링크 추가',
    })
    expect(materialsView(page([]), 'bookmark', '', now)).toMatchObject({ action: 'browse', actionLabel: '공고 둘러보기' })
    expect(materialsView(page([]), 'all', ' 토스 ', now)).toMatchObject({ state: 'empty', title: '‘토스’와 맞는 자료가 없어요', actionLabel: '' })
  })
})

describe('copy helpers', () => {
  test('searchEmptyTitle picks 과 or 와 by the last syllable', () => {
    expect(searchEmptyTitle('이력서')).toBe('‘이력서’와 맞는 자료가 없어요')
    expect(searchEmptyTitle('공고')).toBe('‘공고’와 맞는 자료가 없어요')
    expect(searchEmptyTitle('북')).toBe('‘북’과 맞는 자료가 없어요')
  })

  test('deleteCopy picks 을 or 를 and names the noun', () => {
    expect(deleteCopy('file', '이력서 최종')).toMatchObject({
      title: '‘이력서 최종’을 삭제할까요?',
      body: '30일 뒤 완전히 지워져요.',
      done: '서류를 삭제했어요',
      failed: '서류를 삭제하지 못했어요',
    })
    expect(deleteCopy('link', 'github.com').title).toBe('‘github.com’를 삭제할까요?')
    expect(deleteCopy('posting', '도토리').done).toBe('북마크를 삭제했어요')
  })

  test.each([
    ['https://www.google.com/search?q=x', 'google.com'],
    ['http://user:pw@seojun.dev:8080/a#b', 'seojun.dev'],
    ['https://github.com/cyjoon68/pay-gw?tab=readme', 'github.com/cyjoon68'],
    ['https://gist.github.com/cyjoon68', 'gist.github.com'],
  ])('hostOf %s', (url, host) => expect(hostOf(url)).toBe(host))

  test('link helpers', () => {
    expect(isWebUrl('https://a.dev')).toBe(true)
    expect(isWebUrl('HTTPS://a.dev')).toBe(true)
    expect(linkDraft('HTTPS://A.dev/x', '')).toMatchObject({ full: 'https://A.dev/x', valid: true })
    expect(isWebUrl('https://nodot')).toBe(false)
    expect(isWebUrl('https://velog.io/@seojun')).toBe(true)
    expect(isWebUrl('https://medium.com/@a/b?x=1#c')).toBe(true)
    expect(isWebUrl('https://user@velog.io')).toBe(false)
    expect(isWebUrl('https://user@velog.io/@a')).toBe(false)
    expect(isWebUrl('https://a b.dev')).toBe(false)
    expect(linkDraft('velog.io/@seojun', '')).toMatchObject({ full: 'https://velog.io/@seojun', kind: 'blog', valid: true })
    expect(fullLinkUrl(' seojun.dev ', null)).toBe('https://seojun.dev')
    expect(fullLinkUrl('cyjoon68/push', 'github')).toBe('https://github.com/cyjoon68/push')
    expect(linkKindFromUrl('https://velog.io/@a')).toBe('blog')
    expect(linkKindFromUrl('https://example.com')).toBe('other')
  })
})

describe('detailView', () => {
  const detail = (m: Material, usedBy = [moapay]): MaterialDetail => ({ ...m, usedBy })

  test('file facts', () => {
    const v = detailView(detail(file), 'file', 'f1', now)
    expect(v).toMatchObject({ found: true, title: '서준_이력서', shareName: file.title, openLabel: '서류로 들어가기', openUrl: '' })
    expect(v.facts).toEqual([
      { label: '종류', value: '2쪽 · 312KB' },
      { label: '만든 곳', value: '모아페이 Bot' },
      { label: '수정', value: '11월 2일 오후 3:00' },
      { label: '쓰인 대화', value: '모아페이 Bot' },
    ])
  })

  test('posting facts show the countdown and employment type', () => {
    const v = detailView(detail(posting('2026-11-12')), 'posting', 'p1', now)
    expect(detailView(detail(posting('2026-11-12')), 'posting', 'p1', now, 'https://web/postings/p1', 'push://postings/p1')).toMatchObject({
      openLabel: '공고로 이동',
      openUrl: 'https://web/postings/p1',
      openAppUrl: 'push://postings/p1',
    })
    expect(v.facts).toEqual([
      { label: '마감', value: '11월 12일 (D-3)' },
      { label: '경력', value: '3년 이상 · 정규직' },
      { label: '위치', value: '서울' },
      { label: '북마크', value: '10월 30일' },
    ])
  })

  test('link detail keeps the title the person saw; a missing detail is not found', () => {
    expect(detailView(detail(link('https://seojun.dev/a', 'seojun.dev', 'blog')), 'link', 'l1', now, 'https://seojun.dev/a')).toMatchObject({
      title: 'x',
      openLabel: '바로가기',
      openUrl: 'https://seojun.dev/a',
    })
    expect(detailView(null, 'link', 'l9', now)).toMatchObject({ found: false, id: 'l9' })
  })
})

describe('paging', () => {
  test('a section tab offers more while a cursor remains; the all tab never does', () => {
    const withCursor = { ...page([[file]]), sections: page([[file]]).sections.map((s) => ({ ...s, nextCursor: 'c' })) }
    expect(materialsView(withCursor, 'doc', '', now).hasMore).toBe(true)
    expect(materialsView(withCursor, 'all', '', now).hasMore).toBe(false)
    expect(materialsView(page([[file]]), 'doc', '', now).hasMore).toBe(false)
  })
})

describe('empty buttons', () => {
  test('an empty list or 서류 tab offers 서류 올리기', () => {
    expect(materialsView(page([]), 'all', '', now)).toMatchObject({ state: 'empty', action: 'upload', actionLabel: '서류 올리기' })
    expect(materialsView(page([]), 'doc', '', now)).toMatchObject({ actionLabel: '서류 올리기' })
  })
})

describe('linkDraft', () => {
  test('guesses the kind from the address and adds https', () => {
    expect(linkDraft('github.com/cyjoon68', '')).toEqual({ full: 'https://github.com/cyjoon68', kind: 'github', valid: true })
    expect(linkDraft('httpbin.org', '')).toMatchObject({ full: 'https://httpbin.org', valid: true })
  })

  test('a picked kind wins and owner/repo expands for GitHub', () => {
    expect(linkDraft('cyjoon68/push', 'github')).toEqual({ full: 'https://github.com/cyjoon68/push', kind: 'github', valid: true })
    expect(linkDraft('seojun.dev', 'portfolio').kind).toBe('portfolio')
  })

  test('an empty or incomplete address is not valid and has no kind', () => {
    expect(linkDraft('', '')).toMatchObject({ kind: '', valid: false })
    expect(linkDraft('nodot', '').valid).toBe(false)
  })
})
