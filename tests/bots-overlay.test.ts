import { describe, expect, test } from 'bun:test'
import type { Args, Result, Source, Write } from '../app.contract.d.ts'
import { botsOverlay } from '../screens/bots/sources'

const row = (id: string, over: Record<string, unknown> = {}) => ({
  id,
  name: id === 'p' ? 'Push Bot' : `Bot ${id}`,
  push: id === 'p',
  mascot: 'idle',
  unreadDot: false,
  readMascot: 'idle',
  readA11y: '',
  line: '',
  time: '방금',
  a11y: `Bot ${id}, 대기`,
  muted: false,
  revision: 1,
  body: '#8B6FE8',
  foldDark: '#564590',
  foldLight: '#C5B7F4',
  ...over,
})
const home = (): Result<'bots'> =>
  ({
    loaded: true,
    failed: false,
    hasPush: true,
    push: row('p', { unreadDot: true, mascot: 'done', a11y: 'Push Bot, 완료 안 읽음', readA11y: 'Push Bot, 대기' }),
    companies: [
      row('b1', { unreadDot: true, mascot: 'done', a11y: 'Bot b1, 완료, 안 읽음, 방금', readMascot: 'work', readA11y: 'Bot b1, 작업 중, 방금' }),
      row('b2'),
    ],
    companyNames: ['Bot b1', 'Bot b2'],
    existing: [
      { postingId: 'p1', botId: 'b1' },
      { postingId: 'p2', botId: 'b2' },
    ],
  }) as Result<'bots'>
const profile = (): Result<'botProfile'> =>
  ({
    id: 'b1',
    push: false,
    muted: false,
    colorName: 'violet',
    body: '#8B6FE8',
    foldDark: '#564590',
    foldLight: '#C5B7F4',
    sites: [
      { id: 's1', host: 'toss.im', line: '' },
      { id: 's2', host: 'a.com', line: '' },
    ],
  }) as Result<'botProfile'>

let next = 0
const write = <S extends Source>(source: S, args: Args<S>, reply?: { ok: boolean }): Write =>
  ({ id: ++next, mutation: 'm', source, args, reply, answered: false, keep() {} }) as unknown as Write
const shown = <S extends Source>(source: S, args: Args<S>, answer: Result<S>, ...writes: Write[]) => botsOverlay(source, args, answer, writes) as Result<S>
const refused = { ok: false }

describe('botsOverlay: a write in flight shows on the home like fo-mobile writeBot', () => {
  test('mute and color change the row, the Push Bot ignores a color', () => {
    const out = shown('bots', [], home(), write('patchBot', ['b1', 1, 'true', 'red']), write('patchBot', ['p', 1, 'true', 'red']))
    expect(out.companies[0]).toMatchObject({ muted: true, body: '#E5484D' })
    expect(out.companies[1]).toMatchObject({ muted: false, body: '#8B6FE8' })
    expect(out.push).toMatchObject({ muted: true, body: '#8B6FE8' })
  })
  test('a color-only patch leaves the mute alone', () => {
    const base = home()
    base.companies[0] = row('b1', { muted: true }) as never
    expect(shown('bots', [], base, write('patchBot', ['b1', 1, '', 'sky'])).companies[0]).toMatchObject({ muted: true, body: '#5BC0EB' })
  })
  test('delete drops the row, its name and its posting', () => {
    const out = shown('bots', [], home(), write('deleteBot', ['b1']))
    expect(out.companies.map((r) => r.id)).toEqual(['b2'])
    expect(out.companyNames).toEqual(['Bot b2'])
    expect(out.existing).toEqual([{ postingId: 'p2', botId: 'b2' }])
  })
  test('mark read clears the dot and the spoken state', () => {
    const out = shown('bots', [], home(), write('markBotRead', ['b1']), write('markBotRead', ['p']))
    expect(out.companies[0]).toMatchObject({ unreadDot: false, mascot: 'work', a11y: 'Bot b1, 작업 중, 방금' })
    expect(out.push).toMatchObject({ unreadDot: false, mascot: 'idle', a11y: 'Push Bot, 대기' })
  })
  test('a refused reply stops showing, so the server Bot is back at once', () => {
    const out = shown('bots', [], home(), write('deleteBot', ['b1'], refused), write('patchBot', ['b2', 1, 'true', ''], refused))
    expect(out).toEqual(home())
  })
  test('an answered ok write keeps showing until a refreshed answer replaces it', () => {
    expect(shown('bots', [], home(), write('deleteBot', ['b1'], { ok: true })).companies).toHaveLength(1)
  })
  test('writes in send order compose', () => {
    const out = shown('bots', [], home(), write('patchBot', ['b2', 1, 'true', '']), write('patchBot', ['b2', 2, 'false', '']))
    expect(out.companies[1]?.muted).toBe(false)
  })
})

describe('botsOverlay: the profile and the schedules', () => {
  test('mute and color show on that Bot only', () => {
    expect(shown('botProfile', ['b1'], profile(), write('patchBot', ['b1', 1, 'true', 'teal']), write('patchBot', ['b2', 1, 'true', 'red']))).toMatchObject({
      muted: true,
      colorName: 'teal',
      body: '#2BB5A0',
    })
  })
  test('the alias push reaches the Push Bot own writes', () => {
    const push = { ...profile(), id: 'real', push: true }
    expect(shown('botProfile', ['push'], push, write('patchBot', ['real', 1, 'true', '']), write('revokeSite', ['real', 'a.com']))).toMatchObject({
      muted: true,
      sites: [{ host: 'toss.im' }],
    })
  })
  test('a revoked host leaves the sites, a refused revoke does not', () => {
    expect(shown('botProfile', ['b1'], profile(), write('revokeSite', ['b1', 'toss.im'])).sites.map((s) => s.host)).toEqual(['a.com'])
    expect(shown('botProfile', ['b1'], profile(), write('revokeSite', ['b1', 'toss.im'], refused)).sites).toHaveLength(2)
  })
  test('a toggle and a delete show on that Bot schedules', () => {
    const rows = {
      loaded: true,
      failed: false,
      rows: [
        { id: 'sc1', enabled: true },
        { id: 'sc2', enabled: true },
      ],
    } as unknown as Result<'botSchedules'>
    const out = shown('botSchedules', ['b1'], rows, write('setScheduleEnabled', ['b1', 'sc1', false]), write('deleteSchedule', ['b1', 'sc2']))
    expect(out.rows).toEqual([{ id: 'sc1', enabled: false }] as never)
    expect(shown('botSchedules', ['b2'], rows, write('deleteSchedule', ['b1', 'sc2'])).rows).toHaveLength(2)
  })
  test('other sources show their answers', () => {
    expect(botsOverlay('materials', ['all', '', 0], {} as never, [write('deleteBot', ['b1'])])).toBeUndefined()
  })
})
