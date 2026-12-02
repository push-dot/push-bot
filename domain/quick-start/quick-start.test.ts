import { describe, expect, test } from 'bun:test'
import { quickStartsFor } from './catalog'
import { docChoices, HUB_DOC_ID, itemsOf, pickedOf } from './items'
import { filterMentions, insertMention, mentionQuery, startMention } from './mention'
import { NO_INPUT, startOf } from './start'

const now = new Date('2026-12-03T00:00:00Z')
const posting = (id: string, company = '토스') => ({ id, company, title: '백엔드', location: '서울', careerMin: 3, careerMax: 5 })

describe('catalog', () => {
  test('a Push Bot offers every quick start and a company Bot four, in fo-mobile order', () => {
    expect(quickStartsFor('push')).toHaveLength(13)
    expect(quickStartsFor('company').map((q) => q.key)).toEqual(['fit', 'gap', 'boost', 'exp'])
  })
})

describe('items', () => {
  test('fit lists bookmarks first with the first preselected, and the recent postings as a second segment', () => {
    const data = itemsOf('fit', { bookmarks: [posting('p1'), posting('p2')], recent: [posting('p3', '당근')] }, now)
    expect(data.segments).toEqual(['북마크 2', '최근 본 공고'])
    expect(data.items.map((i) => [i.id, i.seg, i.selected])).toEqual([
      ['p1', 0, true],
      ['p2', 0, false],
      ['p3', 1, false],
    ])
    expect(data.items[0]?.sub).toBe('서울 · 경력 3–5년')
  })

  test('status splits active applications from all and preselects the ones under way', () => {
    const app = (id: string, stage: string) =>
      ({ id, jobId: id, company: '토스', title: '백엔드', stage, appliedAt: null, createdAt: '2026-10-01T00:00:00Z' }) as never
    const data = itemsOf('status', { applications: [app('a1', 'APPLIED'), app('a2', 'REJECTED')] }, now)
    expect(data.segments).toEqual(['진행 중 1', '전체 2'])
    expect(data.items.filter((i) => i.seg === 0).map((i) => i.id)).toEqual(['a1'])
    expect(data.items.filter((i) => i.selected).map((i) => i.id)).toEqual(['a1'])
    expect(pickedOf(data.items, ['a1', 'a2']).map((i) => i.id)).toEqual(['a1', 'a2'])
  })

  test('reply keeps unanswered offers and marks a new one', () => {
    const offer = (id: string, status: string) => ({
      id,
      status,
      message: '커피챗 어때요',
      createdAt: '2026-12-02T00:00:00Z',
      sender: { displayName: '김푸시' },
      posting: null,
    })
    const data = itemsOf('reply', { offers: [offer('o1', 'SENT'), offer('o2', 'ACCEPTED'), offer('o3', 'READ')] }, now)
    expect(data.items.map((i) => [i.id, i.badge])).toEqual([
      ['o1', '새 제안'],
      ['o3', ''],
    ])
  })

  test('the hub profile leads the document choices', () => {
    expect(docChoices([{ id: 'd1', title: '이력서' }])).toEqual([
      { id: HUB_DOC_ID, name: '허브 프로필' },
      { id: 'd1', name: '이력서' },
    ])
  })
})

describe('start', () => {
  test('a link needs a real address and names the document with the right particle', () => {
    expect(startOf('link', { ...NO_INPUT, url: 'toss' })).toBeNull()
    const sent = startOf('link', { ...NO_INPUT, url: 'https://toss.im/jobs/1', doc: '이력서' })
    expect(sent?.intent).toBe('match_posting')
    expect(sent?.message).toBe('https://toss.im/jobs/1 공고에 맞춰 이력서를 고쳐 주세요')
  })

  test('boost needs a job and a document, and carries the document id', () => {
    const job = itemsOf('boost', { bookmarks: [posting('p1')] }, now).items
    expect(startOf('boost', { ...NO_INPUT, picked: job })).toBeNull()
    expect(startOf('boost', { ...NO_INPUT, picked: job, doc: '이력서', documentId: 'd1' })).toMatchObject({
      intent: 'boost',
      documentId: 'd1',
      title: '토스 점수 올리기',
    })
  })

  test('deadline sends with no input and calendar falls back to the week', () => {
    expect(startOf('deadline', NO_INPUT)?.intent).toBe('deadline_postings')
    expect(startOf('calendar', { ...NO_INPUT, task: '이번 주 정리하기' })?.title).toBe('이번 주 일정 정리')
  })
})

describe('mention', () => {
  test('only a trailing @ opens it, and a pick replaces the typed query', () => {
    expect(mentionQuery('이 공고 @')).toBe('')
    expect(mentionQuery('이 공고 @토')).toBe('토')
    expect(mentionQuery('메일 a@b.com')).toBeNull()
    expect(mentionQuery('@토스 보고')).toBeNull()
    expect(insertMention('이 공고 @토', '백엔드')).toBe('이 공고 @백엔드 ')
    expect(startMention('이 공고')).toBe('이 공고 @')
    expect(startMention('')).toBe('@')
  })

  test('the filter matches the title or the company line', () => {
    const items = [
      { id: 'p1', title: '백엔드', sub: '토스 · 서울', mark: '토', color: '#000' },
      { id: 'p2', title: '디자이너', sub: '당근 · 서울', mark: '당', color: '#000' },
    ]
    expect(filterMentions(items, '토스').map((i) => i.id)).toEqual(['p1'])
    expect(filterMentions(items, '').length).toBe(2)
  })
})
