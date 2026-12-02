import { describe, expect, test } from 'bun:test'
import type { Turn } from '../../data/api/contract/bot-contract'
import { plainOf, splitBotText } from './bot-text'
import { emptyChat, reduce } from './reducer'
import { threadOf } from './thread'
import { restoreTurns } from './transcript'

const AT = '2026-11-25T21:00:00Z'

describe('bot text', () => {
  test('a reply splits into headings, lists, links and a table with inline bold and app links', () => {
    const blocks = splitBotText(
      [
        '## 요약',
        '**토스** 공고를 봤어요.',
        '- 필수 3개',
        '- 우대 [공고](/postings/p1)',
        '',
        '| 항목 | 내 이력 |',
        '| --- | --- |',
        '| 경력 | **5년** |',
        '> 출처 메모',
      ].join('\n'),
    )
    expect(blocks.map((b) => b.kind)).toEqual(['heading', 'paragraph', 'list', 'table', 'sub'])
    expect(blocks[1]?.lines[0]?.parts).toEqual([
      { text: '토스', bold: true, route: '' },
      { text: ' 공고를 봤어요.', bold: false, route: '' },
    ])
    expect(blocks[2]?.lines[1]?.parts.at(-1)).toEqual({ text: '공고', bold: false, route: '/postings/p1' })
    expect(blocks[3]).toMatchObject({ head: ['항목', '내 이력'], rows: [{ cells: [{ parts: [{ text: '경력' }] }, { parts: [{ text: '5년', bold: true }] }] }] })
    expect(plainOf('**굵게** 그리고 [링크](/x)')).toBe('굵게  그리고  링크')
  })

  test('a lone app link line keeps its tail', () => {
    expect(splitBotText('[자료 보기](/materials/file/f1) 에서 확인')[0]).toMatchObject({ kind: 'link', route: '/materials/file/f1' })
  })
})

describe('transcript restore', () => {
  const turn = (over: Partial<Turn>): Turn => ({
    id: 't1',
    status: 'DONE',
    createdAt: AT,
    user: { messageId: 'm1', text: '안녕', attachments: [] },
    answer: null,
    events: [],
    assistant: null,
    ...over,
  })

  test('stored frames replay into the same rows the stream drew, with the reply sources', () => {
    const s = restoreTurns([
      turn({
        id: 't2',
        user: { messageId: 'm2', text: '정리해 줘', attachments: [] },
        events: [
          { type: 'tool', name: 'read', state: 'err', summary: '읽기', result: { error: '읽지 못했어요' }, seq: 1, at: AT },
          { type: 'token', text: '정리했어요', seq: 2, at: AT },
        ] as Turn['events'],
        assistant: { messageId: 'a2', text: '정리했어요', sources: [{ kind: 'file', id: 'f1', title: '이력서.pdf' }] },
      }),
      turn({ events: [{ type: 'cancelled', resumable: false, seq: 1, at: AT }] as Turn['events'] }),
    ])
    const rows = threadOf(s).rows
    expect(rows.map((r) => `${r.kind}:${r.text}`)).toEqual([
      'user:안녕',
      'notice:중지했어요. 고치던 내용은 반영하지 않았어요.',
      'user:정리해 줘',
      'notice:읽지 못했어요',
      'bot:정리했어요',
    ])
    expect(rows.at(-1)?.sources).toEqual([{ key: 'file-f1', title: '이력서.pdf', path: '/materials/file/f1' }])
    expect(s.run.phase).toBe('idle')
  })

  test('a reply with no stored tokens still shows its text', () => {
    const rows = threadOf(restoreTurns([turn({ assistant: { messageId: 'a1', text: '답', sources: [] } })])).rows
    expect(rows.map((r) => r.id)).toEqual(['m1', 't1:reply'])
  })
})

describe('thread status', () => {
  const running = reduce(emptyChat, { type: 'send', id: 'u1', text: '해 줘', at: 0 })
  const status = (text: string, phase: string, extra: Record<string, unknown> = {}) =>
    threadOf(reduce(running, { type: 'frame', event: { type: 'status', text, phase, since: AT, seq: 1, at: AT, turn: 'j', ...extra } as never }))

  test('the mascot and status line follow the run phase', () => {
    expect(threadOf(running)).toMatchObject({ running: true, status: '생각 중', mascot: 'think', link: 'open' })
    expect(status('공고 읽는 중…', 'working')).toMatchObject({ status: '공고 읽는 중', mascot: 'work' })
    expect(status('대기', 'queued', { ahead: 2 })).toMatchObject({ status: '순서를 기다리는 중 · 앞에 작업 2개', mascot: 'idle' })
    expect(status('답을 기다려요', 'waiting', { for: 'answer', cardId: 'c1' })).toMatchObject({ mascot: 'help' })
    expect(threadOf(emptyChat)).toMatchObject({ running: false, status: '', mascot: 'idle', link: 'closed' })
  })
})
