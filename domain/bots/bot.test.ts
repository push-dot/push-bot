import { describe, expect, test } from 'bun:test'
import type * as C from '../../data/api/contract/bot-contract'
import { keepHangulWords } from '../text'
import { botRow, homeView, mascotOf, menuOf, pollMsOf, rowTime, toBot, toBots } from './bot'

const NOW = new Date('2026-12-03T12:00:00')
const dto = (over: Partial<C.Bot> = {}): C.Bot => ({
  id: 'b1',
  kind: 'company',
  displayName: '토스',
  companyName: '토스',
  color: 'violet',
  postingId: 'p1',
  notificationsMuted: false,
  revision: 3,
  createdAt: '2026-12-01T00:00:00Z',
  lastActivityAt: '2026-12-03T11:30:00',
  lastMessage: { preview: '서류 마감이 내일이에요', at: '2026-12-03T11:30:00', fromBot: true },
  unread: false,
  activity: null,
  outcome: null,
  ...over,
})
const must = <T>(value: T | null | undefined): T => {
  if (value == null) throw new Error('expected a value')
  return value
}
const since = '2026-12-03T11:59:00'

describe('mascot state', () => {
  const bot = (over: Partial<C.Bot>) => must(toBot(dto(over)))
  test('help beats done beats work beats think', () => {
    expect(mascotOf(bot({ activity: { phase: 'waiting', since, for: 'answer', cardId: 'c', cardTitle: '고르세요', expiresAt: null }, unread: true }))).toBe(
      'help',
    )
    expect(mascotOf(bot({ outcome: { kind: 'failed', at: since } }))).toBe('help')
    expect(mascotOf(bot({ unread: true, activity: { phase: 'working', since, label: '찾는 중' } }))).toBe('done')
    expect(mascotOf(bot({ activity: { phase: 'working', since, label: '찾는 중' } }))).toBe('work')
    expect(mascotOf(bot({ activity: { phase: 'queued', since, ahead: 1 } }))).toBe('think')
    expect(mascotOf(bot({}))).toBe('idle')
  })
  test('an expired outcome is not a failure', () => {
    expect(mascotOf(bot({ outcome: { kind: 'expired', at: since } }))).toBe('idle')
  })
})

describe('row', () => {
  test('a working bot shows its label, a waiting bot its card, a failed idle bot the failure line', () => {
    expect(botRow(must(toBot(dto({ activity: { phase: 'working', since, label: '공고 읽는 중' } }))), NOW).line).toBe(keepHangulWords('공고 읽는 중'))
    expect(
      botRow(must(toBot(dto({ activity: { phase: 'waiting', since, for: 'confirm', cardId: 'c', cardTitle: '이력서를 바꿀까요?', expiresAt: null } }))), NOW)
        .line,
    ).toBe(keepHangulWords('이력서를 바꿀까요?'))
    expect(botRow(must(toBot(dto({ outcome: { kind: 'failed', at: since } }))), NOW).line).toBe(keepHangulWords('작업을 끝내지 못했어요. 다시 시도해 주세요.'))
    expect(botRow(must(toBot(dto())), NOW).line).toBe(keepHangulWords('서류 마감이 내일이에요'))
  })
  test('accessibility label speaks name, state, line and time', () => {
    expect(botRow(must(toBot(dto({ unread: true }))), NOW).a11y).toBe('토스 Bot, 완료, 안 읽음, 서류 마감이 내일이에요, 30분 전')
  })
  test('company rows carry their palette and the Push Bot follows the theme', () => {
    expect(botRow(must(toBot(dto())), NOW).body).toBe('#8B6FE8')
    const push = botRow(must(toBot(dto({ kind: 'push', color: null, displayName: 'Push Bot' }))), NOW)
    expect(push.body).toBe('push.t1')
    expect(push.a11y).toBe('Push Bot, 대기')
  })
  test('an unknown color falls back to gray', () => {
    expect(must(toBot(dto({ color: 'neon' as C.BotColor }))).color).toBe('gray')
  })
})

describe('rowTime', () => {
  const at = (iso: string) => rowTime(new Date(iso), NOW)
  test('relative up to a day, then yesterday, then dates', () => {
    expect(at('2026-12-03T11:59:40')).toBe('방금')
    expect(at('2026-12-03T11:10:00')).toBe('50분 전')
    expect(at('2026-12-03T05:00:00')).toBe('7시간 전')
    expect(at('2026-12-02T01:00:00')).toBe('어제')
    expect(at('2026-11-20T01:00:00')).toBe('11월 20일')
    expect(at('2025-11-20T01:00:00')).toBe('2025. 11. 20.')
  })
})

describe('list', () => {
  test('a row the app cannot read is dropped, not the list', () => {
    expect(toBots([dto(), dto({ id: 'b2', lastActivityAt: 'not a date' })]).map((b) => b.id)).toEqual(['b1'])
  })
  test('the Push Bot is the hero and companies keep server order', () => {
    const view = homeView(toBots([dto({ id: 'a' }), dto({ id: 'p', kind: 'push', color: null }), dto({ id: 'b' })]), NOW)
    expect(view.push?.id).toBe('p')
    expect(view.companies.map((r) => r.id)).toEqual(['a', 'b'])
  })
  test('polls only while a bot runs', () => {
    expect(pollMsOf(toBots([dto()]))).toBeNull()
    expect(pollMsOf(toBots([dto({ activity: { phase: 'thinking', since, label: null } })]))).toBe(3000)
    expect(pollMsOf(toBots([dto({ activity: { phase: 'waiting', since, for: 'answer', cardId: 'c', cardTitle: 't', expiresAt: null } })]))).toBeNull()
  })
})

describe('menu', () => {
  test('a company bot has five items, mute flips its label, delete is destructive', () => {
    const items = menuOf('company', true)
    expect(items.map((i) => i.key)).toEqual(['profile', 'find', 'read', 'mute', 'delete'])
    expect(items.find((i) => i.key === 'mute')?.label).toBe('알림 켜기')
    expect(items.find((i) => i.key === 'delete')?.destructive).toBe(true)
  })
  test('the Push Bot can only find and mark read', () => {
    expect(menuOf('push', false).map((i) => i.key)).toEqual(['find', 'read'])
  })
})
