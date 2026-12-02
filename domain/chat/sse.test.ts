import { describe, expect, it } from 'bun:test'
import { STREAM_ERROR } from './constants'
import { parseData, parseFrame, parseLine } from './sse'
import type { StreamEvent } from './types'

const stamp = (seq: number) => ({ seq, at: '2026-11-25T21:26:38Z', turn: 'turn-1' })

const frame = (event: unknown) => parseFrame(`id: 7\ndata: ${JSON.stringify(event)}`)

const PARSE_ERROR = { type: 'error', error: { code: STREAM_ERROR.parse } }

describe('parseFrame', () => {
  it('yields no events for a comment-only ping frame', () => {
    expect(parseFrame(': ping')).toEqual([])
    expect(parseFrame('retry: 400')).toEqual([])
  })

  it('parses tool, a2ui, file, status, and done frames as typed events', () => {
    const events: StreamEvent[] = [
      { type: 'tool', name: 'draft_posting', state: 'ok', summary: '공고 초안을 저장해요', result: { draft: { id: 'p1' } }, ...stamp(1) },
      { type: 'a2ui', kind: 'approval', surfaceId: 'a1', messages: [{ version: 'v0.9.1', createSurface: { surfaceId: 'a1' } }], ...stamp(2) },
      { type: 'status', text: '답을 기다려요', phase: 'waiting', since: '2026-11-25T21:26:30Z', for: 'answer', cardId: 'a1', ...stamp(3) },
      { type: 'file', name: '05_final_resume.md', mime: 'text/markdown', fileId: 'f1', documentId: 'd1', downloadUrl: '/files/f1', ...stamp(4) },
      { type: 'done', operation: null, awaiting: 'approval', ...stamp(6) },
    ]
    for (const event of events) expect(frame(event)).toEqual([event])
  })

  it('reads every data line of a frame with either line ending', () => {
    const a = JSON.stringify({ type: 'token', text: '안', ...stamp(1) })
    const b = JSON.stringify({ type: 'token', text: '녕', ...stamp(2) })
    expect(parseFrame(`data: ${a}\r\ndata:${b}`).map((e) => (e.type === 'token' ? e.text : e.type))).toEqual(['안', '녕'])
  })

  it('takes an error frame without a stamp, as the stream itself raises it', () => {
    expect(frame({ type: 'error', error: { code: 'FEATURE_DISABLED', message: '' } })).toEqual([
      { type: 'error', error: { code: 'FEATURE_DISABLED', message: '' } },
    ])
  })
})

describe('parseData', () => {
  it('turns unreadable JSON into a stream parse error', () => {
    expect(parseData('{"type":"tok')).toMatchObject(PARSE_ERROR)
    expect(parseData('[1,2]')).toMatchObject(PARSE_ERROR)
  })

  it('rejects a known frame that breaks the contract', () => {
    expect(parseData(JSON.stringify({ type: 'token', text: 'a' }))).toMatchObject(PARSE_ERROR)
    expect(parseData(JSON.stringify({ type: 'token', text: 1, ...stamp(1) }))).toMatchObject(PARSE_ERROR)
    expect(parseData(JSON.stringify({ type: 'status', text: 'x', phase: 'waiting', since: 'now', ...stamp(1) }))).toMatchObject(PARSE_ERROR)
    expect(parseData(JSON.stringify({ type: 'error', error: { message: 'no code' } }))).toMatchObject(PARSE_ERROR)
  })

  it('skips a frame type it does not know yet', () => {
    expect(parseData(JSON.stringify({ type: 'heartbeat', ...stamp(1) }))).toBeNull()
  })
})

describe('parseLine', () => {
  it('reads only data lines', () => {
    expect(parseLine('event: done')).toBeNull()
    expect(parseLine(`data: ${JSON.stringify({ type: 'token', text: 'a', ...stamp(1) })}`)).toMatchObject({ type: 'token', text: 'a' })
  })
})
