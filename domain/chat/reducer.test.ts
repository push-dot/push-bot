import { describe, expect, it } from 'bun:test'
import { emptyChat, reduce } from './reducer'
import type { ChatAction, ChatState, StreamEvent } from './types'

const T0 = Date.parse('2026-11-25T21:00:00Z')
const iso = (ms: number) => new Date(T0 + ms).toISOString()

type Body = StreamEvent extends infer E ? (E extends StreamEvent ? Omit<E, 'seq' | 'at' | 'turn'> : never) : never

const ev = (seq: number, body: Body, turn = 'turn-1'): ChatAction => ({ type: 'frame', event: { ...body, seq, at: iso(seq * 1_000), turn } as StreamEvent })

const send: ChatAction = { type: 'send', id: 'u1', text: '안녕', at: T0 }

const run = (actions: ChatAction[], from: ChatState = emptyChat) => actions.reduce(reduce, from)

const texts = (s: ChatState) => s.items.flatMap((i) => (i.type === 'agentText' ? [i.text] : []))

describe('reduce frames', () => {
  it('updates a running tool in place when it finishes', () => {
    const s = run([
      send,
      ev(1, { type: 'tool', name: 'read_posting', state: 'run', summary: '공고 읽는 중' }),
      ev(2, { type: 'token', text: '읽고 있어요' }),
      ev(3, { type: 'tool', name: 'read_posting', state: 'ok', summary: '공고 읽음', resultLine: '필수 3 · 우대 2' }),
    ])
    expect(s.items.map((i) => i.type)).toEqual(['user', 'tool', 'agentText'])
    expect(s.items[1]).toMatchObject({ state: 'ok', action: '공고 읽음', result: '필수 3 · 우대 2' })
  })

  it('a profile change line offers its undo, and the next tokens start a new line', () => {
    const s = run([
      send,
      ev(1, { type: 'tool', name: 'update_my_profile', state: 'run', summary: '프로필 고치는 중' }),
      ev(2, { type: 'tool', name: 'update_my_profile', state: 'ok', summary: '프로필 고침', result: { changeId: 'c1' } }),
      ev(3, { type: 'token', text: '고쳤어요' }),
    ])
    expect(s.items.map((i) => [i.type, i.type === 'agentText' ? (i.undo ?? '') : ''])).toEqual([
      ['user', ''],
      ['tool', ''],
      ['agentText', 'c1'],
      ['agentText', ''],
    ])
    expect(texts(s)).toEqual(['프로필을 고쳤어요.', '고쳤어요'])
    const failed = run([send, ev(1, { type: 'tool', name: 'update_my_profile', state: 'err', summary: 'x', result: { changeId: 'c2', error: 'no' } })])
    expect(failed.items.some((i) => i.type === 'agentText')).toBe(false)
  })

  it('takes the run start from the status frame, so a reopened chat shows the real elapsed time', () => {
    const s = run([
      { type: 'follow', turn: 'turn-1', after: 0, at: T0 + 9_000 },
      ev(1, { type: 'status', text: '강화 중', phase: 'working', since: iso(5_000) }),
    ])
    expect(s.run).toMatchObject({ phase: 'running', startedAt: T0 + 5_000, status: { text: '강화 중', ahead: null } })
    const queued = reduce(s, ev(2, { type: 'status', text: '대기 중', phase: 'queued', since: iso(5_000), ahead: 2 }))
    expect(queued.run).toMatchObject({ startedAt: T0 + 5_000, status: { text: '대기 중', ahead: 2 } })
    const waiting = reduce(s, ev(2, { type: 'status', text: '답을 기다려요', phase: 'waiting', since: iso(20_000), for: 'answer', cardId: 'a1' }))
    expect(waiting.run).toMatchObject({ startedAt: T0 + 5_000, waitingOn: 'a1' })
  })

  it('appends streamed tokens to the last agent line only', () => {
    const s = run([
      send,
      ev(1, { type: 'token', text: '좋' }),
      ev(2, { type: 'status', text: '생각 중', phase: 'thinking', since: iso(0) }),
      ev(3, { type: 'token', text: '아요' }),
      ev(4, { type: 'tool', name: 'read_resume', state: 'ok', summary: '이력서 읽음' }),
      ev(5, { type: 'token', text: '다음' }),
    ])
    expect(texts(s)).toEqual(['좋아요', '다음'])
    expect(s.items.find((i) => i.type === 'agentText')?.id).toBe('turn-1:1')
  })

  it('keeps earlier item references stable when appending tokens', () => {
    let s = run([send])
    const userRef = s.items[0]
    s = reduce(s, ev(1, { type: 'token', text: '안녕' }))
    const midRef = s.items[1]
    s = reduce(s, ev(2, { type: 'token', text: '하세요' }))
    expect(s.items[0]).toBe(userRef)
    expect(s.items[1]).not.toBe(midRef)
    expect(s.items[1]).toMatchObject({ type: 'agentText', text: '안녕하세요' })
  })

  it('cancel ends the run with one notice line and the next send clears it', () => {
    const s = run([
      send,
      ev(1, { type: 'tool', name: 'fit', state: 'run', summary: '적합도 계산 중' }),
      ev(2, { type: 'cancelled', resumable: false }),
      { type: 'stopped', resumable: true },
    ])
    expect(s.run).toEqual({ phase: 'idle', interrupted: true })
    expect(s.items.filter((i) => i.type === 'notice')).toHaveLength(1)
    expect(s.items.at(-1)).toMatchObject({ type: 'notice', notice: { kind: 'stopped', resumable: true } })
    expect(reduce(s, { ...send, id: 'u2' }).run.phase).toBe('running')
  })

  it('done adds the worked line with elapsed seconds and attaches sources', () => {
    const sources = [{ kind: 'posting' as const, id: 'p1', title: '백엔드 개발자' }]
    const s = run([send, ev(1, { type: 'token', text: '끝' }), ev(72, { type: 'done', operation: null, sources })])
    expect(s.run).toEqual({ phase: 'idle', interrupted: false })
    expect(s.link).toEqual({ phase: 'closed' })
    expect(s.items.at(-1)).toMatchObject({ type: 'worked', seconds: 72 })
    expect(s.items[1]).toMatchObject({ type: 'agentText', sources })
  })

  it('done that awaits an answer pauses on the card the server named, else the last card of the run', () => {
    const card = (seq: number, id: string) => ev(seq, { type: 'a2ui', kind: 'approval', surfaceId: id, messages: [] })
    const named = run([
      send,
      card(1, 'a1'),
      card(2, 'a2'),
      ev(3, { type: 'status', text: '답을 기다려요', phase: 'waiting', since: iso(0), for: 'answer', cardId: 'a1' }),
      ev(4, { type: 'done', operation: null, awaiting: 'approval' }),
    ])
    expect(named.run).toEqual({ phase: 'awaiting', awaiting: 'approval', surfaceId: 'a1' })
    const unnamed = run([send, card(1, 'a1'), card(2, 'a2'), ev(3, { type: 'done', operation: null, awaiting: 'choice' })])
    expect(unnamed.run).toEqual({ phase: 'awaiting', awaiting: 'choice', surfaceId: 'a2' })
  })

  it('merges later frames of the same card into one surface', () => {
    const s = run([
      send,
      ev(1, { type: 'a2ui', kind: 'approval', surfaceId: 'a1', messages: [{ createSurface: { surfaceId: 'a1' } }, { updateComponents: 1 }] }),
      ev(2, { type: 'a2ui', kind: 'approval', surfaceId: 'a1', messages: [{ createSurface: { surfaceId: 'a1' } }, { updateDataModel: 2 }] }),
    ])
    expect(s.items.filter((i) => i.type === 'surface')).toEqual([
      { type: 'surface', id: 'a1', kind: 'approval', messages: [{ createSurface: { surfaceId: 'a1' } }, { updateComponents: 1 }, { updateDataModel: 2 }] },
    ])
  })

  it('error ends the run and shows the server error', () => {
    const s = run([send, ev(1, { type: 'error', error: { code: 'CREDITS_SHORT', message: 'not enough credits' } })])
    expect(s.run).toEqual({ phase: 'idle', interrupted: false })
    expect(s.link).toEqual({ phase: 'closed' })
    expect(s.items.at(-1)).toMatchObject({ type: 'error', code: 'CREDITS_SHORT' })
  })

  it('ignores a frame it already applied and anything after the run ended', () => {
    const once = run([send, ev(1, { type: 'token', text: '안' }), ev(2, { type: 'token', text: '녕' })])
    expect(reduce(once, ev(2, { type: 'token', text: '녕' }))).toBe(once)
    expect(reduce(once, ev(1, { type: 'token', text: '안' }))).toBe(once)
    const ended = reduce(once, ev(3, { type: 'done', operation: null }))
    expect(reduce(ended, ev(4, { type: 'token', text: '늦게' }))).toBe(ended)
  })

  it('follows a live run from the transcript seq without repeating what the transcript holds', () => {
    const restored: ChatState = { ...emptyChat, items: [{ type: 'agentText', id: 'turn-1:3', text: '변경 후 ' }] }
    const s = run(
      [
        { type: 'follow', turn: 'turn-1', after: 5, at: T0 },
        ev(5, { type: 'token', text: '중복' }),
        ev(6, { type: 'token', text: '역할' }),
        ev(7, { type: 'done', operation: null }),
      ],
      restored,
    )
    expect(texts(s)).toEqual(['변경 후 역할'])
  })
})
