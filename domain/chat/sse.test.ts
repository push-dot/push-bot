import { describe, expect, it } from 'bun:test'
import { STREAM_ERROR } from './constants'
import { parseData } from './sse'
import type { StreamEvent } from './types'

const stamp = (seq: number) => ({ seq, at: '2026-11-25T21:26:38Z', turn: 'turn-1' })

const parse = (event: unknown) => parseData(JSON.stringify(event))

const PARSE_ERROR = { type: 'error', error: { code: STREAM_ERROR.parse } }

describe('parseData', () => {
  it('parses every frame type of the bot contract', () => {
    const events: StreamEvent[] = [
      { type: 'token', text: '안녕', ...stamp(1) },
      { type: 'tool', name: 'draft_posting', state: 'ok', summary: '공고 초안을 저장해요', result: { draft: { id: 'p1' } }, ...stamp(2) },
      { type: 'a2ui', kind: 'approval', surfaceId: 'a1', messages: [{ version: 'v0.9.1', createSurface: { surfaceId: 'a1' } }], ...stamp(3) },
      { type: 'status', text: '대기 중', phase: 'queued', since: '2026-11-25T21:26:30Z', ahead: 2, ...stamp(4) },
      { type: 'status', text: '답을 기다려요', phase: 'waiting', since: '2026-11-25T21:26:30Z', for: 'answer', cardId: 'a1', ...stamp(5) },
      { type: 'think', seconds: 3, phase: 'plan', ...stamp(6) },
      { type: 'file', name: '05_final_resume.md', mime: 'text/markdown', fileId: 'f1', documentId: 'd1', downloadUrl: '/files/f1', ...stamp(7) },
      { type: 'notice', text: '사이트를 읽지 못했어요', ...stamp(8) },
      { type: 'cancelled', resumable: true, ...stamp(9) },
      { type: 'done', operation: null, awaiting: 'approval', ...stamp(10) },
    ]
    for (const event of events) expect(parse(event)).toEqual(event)
  })

  it('takes an error frame without a stamp, as the stream itself raises it', () => {
    expect(parse({ type: 'error', error: { code: 'FEATURE_DISABLED', message: '' } })).toEqual({
      type: 'error',
      error: { code: 'FEATURE_DISABLED', message: '' },
    })
  })

  it('turns unreadable JSON into a stream parse error', () => {
    expect(parseData('{"type":"tok')).toMatchObject(PARSE_ERROR)
    expect(parseData('[1,2]')).toMatchObject(PARSE_ERROR)
  })

  it('rejects a known frame whose fields break the contract', () => {
    expect(parse({ type: 'token', text: 'a' })).toMatchObject(PARSE_ERROR)
    expect(parse({ type: 'token', text: 1, ...stamp(1) })).toMatchObject(PARSE_ERROR)
    expect(parse({ type: 'status', text: 'x', phase: 'waiting', since: '2026-11-25T21:26:30Z', ...stamp(1) })).toMatchObject(PARSE_ERROR)
    expect(parse({ type: 'status', text: 'x', phase: 'queued', since: '2026-11-25T21:26:30Z', ...stamp(1) })).toMatchObject(PARSE_ERROR)
    expect(parse({ type: 'error', error: { message: 'no code' } })).toMatchObject(PARSE_ERROR)
  })

  it('rejects values outside the contract: bad dates, tool states, status phases, awaiting kinds', () => {
    expect(parse({ type: 'token', text: 'a', ...stamp(1), at: 'yesterday' })).toMatchObject(PARSE_ERROR)
    expect(parse({ type: 'status', text: 'x', phase: 'working', since: 'now', ...stamp(1) })).toMatchObject(PARSE_ERROR)
    expect(parse({ type: 'status', text: 'x', phase: 'sleeping', since: '2026-11-25T21:26:30Z', ...stamp(1) })).toMatchObject(PARSE_ERROR)
    expect(parse({ type: 'tool', name: 'x', state: 'done', summary: 'x', ...stamp(1) })).toMatchObject(PARSE_ERROR)
    expect(parse({ type: 'done', operation: null, awaiting: 'payment', ...stamp(1) })).toMatchObject(PARSE_ERROR)
  })

  it('skips a frame type it does not know yet', () => {
    expect(parse({ type: 'heartbeat', ...stamp(1) })).toBeNull()
  })
})
