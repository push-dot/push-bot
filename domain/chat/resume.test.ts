import { describe, expect, it } from 'bun:test'
import { RESUME_DELAYS_MS, STREAM_ERROR } from './constants'
import { emptyChat, reduce } from './reducer'
import type { ChatAction, ChatState } from './types'

const T0 = Date.parse('2026-11-25T21:00:00Z')
const at = (seq: number) => new Date(T0 + seq * 1_000).toISOString()

const token = (seq: number, text: string): ChatAction => ({ type: 'frame', event: { type: 'token', text, seq, at: at(seq), turn: 'job-1' } })
const done = (seq: number): ChatAction => ({ type: 'frame', event: { type: 'done', operation: null, seq, at: at(seq), turn: 'job-1' } })
const send: ChatAction = { type: 'send', id: 'u1', text: '백엔드로 바꿔줘', at: T0 }
const ended: ChatAction = { type: 'closed', reason: { kind: 'ended' } }

const run = (actions: ChatAction[], from: ChatState = emptyChat) => actions.reduce(reduce, from)

const texts = (s: ChatState) => s.items.flatMap((i) => (i.type === 'agentText' ? [i.text] : []))

describe('a stream that closes', () => {
  it('closes quietly when the done frame came before the stream ended', () => {
    const s = run([send, token(1, '네'), done(2), ended])
    expect(s.link).toEqual({ phase: 'closed' })
    expect(s.items.some((i) => i.type === 'error')).toBe(false)
  })

  it('resumes after the last seq and keeps the rest of the answer in the same bubble', () => {
    const cut = run([send, token(36, '변경 후 역할을 '), ended])
    expect(cut.link).toEqual({ phase: 'resume', turn: 'job-1', seq: 36, retries: 1, delayMs: 1_000, refresh: false })
    expect(cut.run.phase).toBe('running')
    const s = run([token(36, '변경 후 역할을 '), token(37, '백엔드로 바꿨어요'), done(38), ended], cut)
    expect(texts(s)).toEqual(['변경 후 역할을 백엔드로 바꿨어요'])
    expect(s.run.phase).toBe('idle')
    expect(s.items.filter((i) => i.type === 'user')).toHaveLength(1)
  })

  it('waits 1s, 2s, then 4s between failed reconnects and gives up after the third', () => {
    let s = run([send, token(1, '안')])
    const delays: number[] = []
    for (let i = 0; i < RESUME_DELAYS_MS.length; i += 1) {
      s = reduce(s, ended)
      if (s.link.phase === 'resume') delays.push(s.link.delayMs)
    }
    expect(delays).toEqual([1_000, 2_000, 4_000])
    s = reduce(s, ended)
    expect(s.link).toEqual({ phase: 'closed' })
    expect(s.run.phase).toBe('idle')
    expect(s.items.at(-1)).toMatchObject({ type: 'error', code: STREAM_ERROR.lost })
  })

  it('counts reconnects again from one after a reconnect delivers a new frame', () => {
    const s = run([send, token(1, '안'), ended, ended, token(2, '녕'), ended])
    expect(s.link).toMatchObject({ phase: 'resume', seq: 2, retries: 1, delayMs: 1_000 })
  })

  it('renews the session and resumes at once on 401 instead of sending the message again', () => {
    const s = run([send, token(3, '안'), { type: 'closed', reason: { kind: 'unauthorized' } }])
    expect(s.link).toEqual({ phase: 'resume', turn: 'job-1', seq: 3, retries: 1, delayMs: 0, refresh: true })
    expect(s.items.map((i) => i.type)).toEqual(['user', 'agentText'])
  })

  it('fails instead of sending again when the send was cut before any frame', () => {
    const lost = run([send, ended])
    expect(lost.link).toEqual({ phase: 'closed' })
    expect(lost.items.at(-1)).toMatchObject({ type: 'error', code: STREAM_ERROR.lost })
  })

  it('sends once more after a 401 before any frame, and fails on a second 401', () => {
    const unauthorized: ChatAction = { type: 'closed', reason: { kind: 'unauthorized' } }
    const refused = run([send, unauthorized])
    expect(refused.link).toEqual({ phase: 'resend' })
    expect(refused.run.phase).toBe('running')
    expect(refused.items.some((i) => i.type === 'error')).toBe(false)
    expect(reduce(refused, token(1, '안'))).toBe(refused)
    const again = reduce(refused, { type: 'resent' })
    expect(again.link).toEqual({ phase: 'open', turn: null, seq: null, retries: 0, resend: false })
    const denied = reduce(again, unauthorized)
    expect(denied.items.at(-1)).toMatchObject({ type: 'error', code: STREAM_ERROR.unauthorized })
    expect(denied.link).toEqual({ phase: 'closed' })
  })

  it('asks for the transcript to be read again when a resume finds nothing running (204)', () => {
    const s = run([send, token(1, '안'), ended, { type: 'closed', reason: { kind: 'idle' } }])
    expect(s.link).toEqual({ phase: 'reload' })
    expect(s.run).toEqual({ phase: 'idle', interrupted: false })
    expect(s.items.some((i) => i.type === 'error')).toBe(false)
    expect(reduce(s, token(2, '녕'))).toBe(s)
    expect(reduce(s, ended)).toBe(s)
    const reopened = reduce(s, { type: 'follow', turn: 'job-2', after: null, at: T0 })
    expect(reopened.link).toEqual({ phase: 'open', turn: 'job-2', seq: null, retries: 0, resend: false })
  })

  it('keeps the reconnect count when the driver reconnects with follow, so the limit of three holds', () => {
    const reconnect: ChatAction = { type: 'follow', turn: 'job-1', after: 1, at: T0 }
    const once = run([send, token(1, '안'), ended, reconnect])
    expect(once.link).toEqual({ phase: 'open', turn: 'job-1', seq: 1, retries: 1, resend: false })
    const s = run([ended, reconnect, ended, reconnect, ended], once)
    expect(s.link).toEqual({ phase: 'closed' })
    expect(s.items.at(-1)).toMatchObject({ type: 'error', code: STREAM_ERROR.lost })
  })

  it('starts the count from zero when a chat opens and follows a live run', () => {
    const s = run([{ type: 'follow', turn: 'job-1', after: 4, at: T0 }])
    expect(s.link).toEqual({ phase: 'open', turn: 'job-1', seq: 4, retries: 0, resend: false })
  })

  it('shows the server error when a reconnect is refused', () => {
    const s = run([send, token(1, '안'), ended, { type: 'closed', reason: { kind: 'rejected', error: { code: 'FORBIDDEN', message: 'other member' } } }])
    expect(s.link).toEqual({ phase: 'closed' })
    expect(s.items.at(-1)).toMatchObject({ type: 'error', code: 'FORBIDDEN' })
  })

  it('ignores a close after the run already ended', () => {
    const s = run([send, done(1)])
    expect(reduce(s, ended)).toBe(s)
  })
})
