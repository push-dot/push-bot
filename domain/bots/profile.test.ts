import { describe, expect, test } from 'bun:test'
import type * as C from '../../data/api/contract/bot-contract'
import { toBots } from './bot'
import { companyNames, deadlineValue, profileGroups, toProfile } from './profile'

const base = {
  kind: 'company',
  hasPosting: true,
  deadline: new Date(2026, 11, 25),
  fitScore: 82,
  materialCount: 4,
  companyCount: 0,
  allowedCount: 2,
  scheduleCount: 1,
} as const
const ids = (groups: ReturnType<typeof profileGroups>) => groups.map((g) => g.map((r) => r.id))

describe('profile groups', () => {
  test('a company bot lists facts, documents, preferences and delete', () => {
    expect(ids(profileGroups(base))).toEqual([['posting', 'fit'], ['materials', 'allowed'], ['schedules', 'color', 'notify'], ['delete']])
  })
  test('the Push Bot has companies instead of color and delete', () => {
    expect(ids(profileGroups({ ...base, kind: 'push', hasPosting: false, fitScore: null, materialCount: null, allowedCount: 0, companyCount: 3 }))).toEqual([
      ['companies'],
      ['schedules', 'notify'],
    ])
  })
  test('rows the server cannot fill yet are left out', () => {
    expect(ids(profileGroups({ ...base, fitScore: null, materialCount: null, allowedCount: 0, scheduleCount: null }))).toEqual([
      ['posting'],
      ['color', 'notify'],
      ['delete'],
    ])
  })
  test('values read like fo-mobile', () => {
    const rows = profileGroups(base).flat()
    expect(rows.find((r) => r.id === 'posting')?.value).toBe('12월 25일 마감')
    expect(rows.find((r) => r.id === 'materials')?.value).toBe('4개')
    expect(deadlineValue(null)).toBe('상시 채용')
  })
})

describe('toProfile', () => {
  const detail = (over: Partial<C.BotDetail>): C.BotDetail => ({
    id: 'b1',
    kind: 'company',
    displayName: '토스',
    companyName: '토스',
    color: 'sky',
    postingId: 'p1',
    notificationsMuted: false,
    revision: 1,
    createdAt: '2026-12-01T00:00:00Z',
    lastActivityAt: '2026-12-02T00:00:00Z',
    lastMessage: null,
    unread: false,
    activity: null,
    outcome: null,
    posting: { id: 'p1', title: '서버 개발자', deadline: '2026-12-25', closed: false },
    fit: { score: 82 },
    ...over,
  })
  test('allowed sites carry their date line and kind', () => {
    const profile = toProfile(
      detail({
        allowedSites: [
          { id: 's1', host: 'toss.im', allowedAt: '2026-12-02T09:00:00', kind: 'company' },
          { id: 's2', host: 'a.io', allowedAt: 'bad', kind: 'other' },
        ],
      }),
    )
    expect(profile?.allowedSites).toEqual([{ id: 's1', host: 'toss.im', line: '12월 2일 허용 · 회사 소개' }])
    expect(profile?.posting?.deadline?.getDate()).toBe(25)
  })
  test('missing counts stay null until the server sends them', () => {
    const profile = toProfile(detail({}))
    expect(profile?.materialCount).toBeNull()
    expect(profile?.allowedSites).toBeNull()
  })
  test('an unreadable bot gives no profile', () => {
    expect(toProfile(detail({ lastActivityAt: 'x' }))).toBeNull()
  })
})

test('company names are unique and skip the Push Bot', () => {
  const b = (id: string, name: string, kind: 'push' | 'company') =>
    ({
      id,
      kind,
      displayName: name,
      companyName: name,
      color: kind === 'push' ? null : 'teal',
      postingId: null,
      notificationsMuted: false,
      revision: 1,
      createdAt: '2026-01-01T00:00:00Z',
      lastActivityAt: '2026-01-01T00:00:00Z',
      lastMessage: null,
      unread: false,
      activity: null,
      outcome: null,
    }) as C.Bot
  expect(companyNames(toBots([b('1', 'Push Bot', 'push'), b('2', '토스', 'company'), b('3', '토스', 'company'), b('4', '당근', 'company')]))).toEqual([
    '토스',
    '당근',
  ])
})
