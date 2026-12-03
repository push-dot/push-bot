import { describe, expect, test } from 'bun:test'
import type { AppNotification } from '../../data/api/wire'
import { keepHangulWords } from '../text'
import { bellLabel, notificationRows, timeLabel, unreadCount } from './notifications'

const NOW = new Date('2026-12-03T15:00:00')
const n = (id: string, createdAt: string, over: Partial<AppNotification> = {}): AppNotification => ({
  id,
  type: 'AI_DONE',
  title: '토스 Bot',
  body: '작업을 마쳤어요',
  target: { kind: 'bot', id: 'b1' },
  readAt: null,
  createdAt,
  ...over,
})

describe('bot notifications', () => {
  test('rows group by day with the first of each group marked', () => {
    const rows = notificationRows(
      [n('1', '2026-12-03T14:50:00'), n('2', '2026-12-03T09:00:00'), n('3', '2026-12-01T09:00:00'), n('4', '2026-11-01T09:00:00')],
      NOW,
    )
    expect(rows.map((r) => [r.id, r.group, r.groupStart])).toEqual([
      ['1', '오늘', true],
      ['2', '오늘', false],
      ['3', '이번 주', true],
      ['4', '이전', true],
    ])
  })
  test('rows carry the route a tap opens, or the posting that leaves the app', () => {
    const rows = notificationRows(
      [
        n('1', '2026-12-03T14:50:00', { target: { kind: 'bot', id: 'b1' } }),
        n('2', '2026-12-03T14:50:00', { target: { kind: 'posting', id: 'p9' } }),
        n('3', '2026-12-03T14:50:00', { target: { kind: 'post', id: 'x' } }),
        n('4', '2026-12-03T14:50:00', { target: { kind: 'conversation', id: 'c' } }),
      ],
      NOW,
    )
    expect(rows.map((r) => [r.targetKind, r.targetId, r.path])).toEqual([
      ['route', '', '/bots/b1'],
      ['posting', 'p9', ''],
      ['none', '', ''],
      ['route', '', '/'],
    ])
  })
  test('a deadline notification gets the fixed title and unread ones are spoken first', () => {
    const [row] = notificationRows([n('1', '2026-12-03T14:50:00', { type: 'DEADLINE', target: { kind: 'posting', id: 'p' } })], NOW)
    expect(row?.title).toBe(keepHangulWords('마감 임박 공고'))
    expect(row?.a11y).toBe('안 읽음, 마감 임박 공고, 작업을 마쳤어요, 10분 전')
    expect(row?.targetKind).toBe('posting')
  })
  test('time labels and bell label', () => {
    expect(timeLabel('2026-12-03T09:05:00', NOW)).toBe('오전 9:05')
    expect(timeLabel('2026-12-02T09:05:00', NOW)).toBe('어제')
    expect(timeLabel('2026-11-20T09:05:00', NOW)).toBe('11월 20일')
    expect(unreadCount([n('1', '2026-12-03T14:50:00'), n('2', '2026-12-03T14:50:00', { readAt: '2026-12-03T14:55:00' })])).toBe(1)
    expect(bellLabel(0)).toBe('알림')
    expect(bellLabel(2)).toBe('알림 2개')
  })
})
