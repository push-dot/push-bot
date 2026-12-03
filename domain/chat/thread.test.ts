import { describe, expect, test } from 'bun:test'
import type { Turn } from '../../data/api/contract/bot-contract'
import { cardOfFrame, rawFixture } from '../../tests/a2ui-fixtures'
import { surfaceView } from '../a2ui/view'
import { keepHangulWords } from '../text'
import { plainOf, splitBotText } from './bot-text'
import { emptyChat, reduce } from './reducer'
import { elapsedText, errorText, READ_OFF_TEXT, threadOf, turnFailed } from './thread'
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
      { text: '토스', bold: true, route: '', mark: 0 },
      { text: ' 공고를 봤어요.', bold: false, route: '', mark: 0 },
    ])
    expect(blocks[2]?.lines[1]?.parts.at(-1)).toEqual({ text: '공고', bold: false, route: '/postings/p1', mark: 0 })
    expect(blocks[3]).toMatchObject({ head: ['항목', '내 이력'], rows: [{ cells: [{ parts: [{ text: '경력' }] }, { parts: [{ text: '5년', bold: true }] }] }] })
    expect(plainOf(splitBotText('**굵게** 그리고 [링크](/x)\n\n| 항목 | 값 |\n| --- | --- |\n| 경력 | **5년** |'))).toBe('굵게 그리고 링크 항목 값 경력 5년')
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
    const rows = threadOf(s, 0).rows
    expect(rows.map((r) => `${r.kind}:${r.text}`)).toEqual([
      'user:안녕',
      'notice:중지했어요. 고치던 내용은 반영하지 않았어요.',
      'user:정리해 줘',
      'notice:읽지 못했어요',
      'bot:정리했어요',
    ])
    expect(rows.at(-1)?.sources).toEqual([{ key: 'file-f1', title: keepHangulWords('이력서'), path: '/materials/file/f1' }])
    expect(s.run.phase).toBe('idle')
  })

  test('names show as fo-mobile displayName: a file card without its extension, a sent message with its chips', () => {
    const sent = reduce(emptyChat, { type: 'send', id: 'u1', text: '봐 줘', at: 0, chips: ['resume.pdf', '토스 공고'] })
    const done = reduce(sent, {
      type: 'frame',
      event: { type: 'file', name: '이력서_토스.pdf', mime: 'application/pdf', fileId: 'f7', documentId: null, downloadUrl: '/a', seq: 1, at: AT, turn: 'j1' },
    })
    const rows = threadOf(done, 0).rows
    expect(rows.map((r) => [r.kind, r.text, r.label])).toEqual([
      ['user', '봐 줘', 'resume, 토스 공고'],
      ['file', '이력서_토스.pdf', '이력서_토스'],
    ])
    expect(threadOf(reduce(emptyChat, { type: 'send', id: 'u1', text: '봐 줘', at: 0 }), 0).rows[0]?.label).toBe('')
  })

  test('a streamed answer keeps one parsed entry however many frames it takes, and the last frame is drawn', () => {
    const other = reduce(reduce(emptyChat, { type: 'send', id: 'u0', text: '짧게', at: 0 }), {
      type: 'frame',
      event: { type: 'token', text: '먼저 그린 답', seq: 1, at: AT, turn: 'j0' },
    })
    const drawnBefore = threadOf(other, 0).rows.at(-1)?.blocks
    let s = reduce(emptyChat, { type: 'send', id: 'u1', text: '길게 답해 줘', at: 0 })
    for (let seq = 1; seq <= 600; seq++) {
      s = reduce(s, { type: 'frame', event: { type: 'token', text: '경력 요건을 비교했어요. ', seq, at: AT, turn: 'j1' } })
      threadOf(s, 0)
    }
    // 600 frames of one answer did not push the earlier answer out of the 500 kept: it is not parsed again.
    expect(threadOf(other, 0).rows.at(-1)?.blocks).toBe(drawnBefore as never)
    const last = threadOf(s, 0)
      .rows.at(-1)
      ?.blocks[0]?.lines[0]?.parts.map((p) => p.text)
      .join('')
    expect(last).toBe(keepHangulWords('경력 요건을 비교했어요. '.repeat(600).trim()))
  })

  test('a frame that leaves a card alone reuses its drawn view; one that changes its edits or the run draws it again', () => {
    const c = rawFixture('choice-single', 'v0.9.1')
    const shown = reduce(reduce(emptyChat, { type: 'send', id: 'u1', text: '골라 줘', at: 0 }), {
      type: 'frame',
      event: { type: 'a2ui', kind: c.kind, surfaceId: c.surfaceId, messages: c.messages as unknown[], seq: 1, at: AT, turn: 'j1' },
    })
    const cardIn = (s: typeof shown, edits = new Map()) => threadOf(s, 0, edits).rows.find((r) => r.kind === 'surface')?.card[0]
    const first = cardIn(shown)
    const later = reduce(shown, { type: 'frame', event: { type: 'token', text: '골라 주세요', seq: 2, at: AT, turn: 'j1' } })
    expect(cardIn(later)).toBe(first)
    const edited = cardIn(later, new Map([[c.surfaceId, [{ path: '/selected', kind: 'json', value: '{"q":["ready"]}' }]]]))
    expect(edited).not.toBe(first)
    expect(edited).toEqual(
      surfaceView({
        ...cardOfFrame(c),
        edits: [{ path: '/selected', kind: 'json', value: '{"q":["ready"]}' }],
        interactive: false,
        busy: true,
        newestResult: '',
      }),
    )
  })

  test("a bot bubble is read without Markdown marks: its label is the answer's plain words", () => {
    const s = reduce(reduce(emptyChat, { type: 'send', id: 'u1', text: '봐 줘', at: 0 }), {
      type: 'frame',
      event: { type: 'token', text: '**토스** 공고는 [여기](/postings/p1)에 있어요', seq: 1, at: AT, turn: 'j1' },
    })
    expect(threadOf(s, 0).rows.at(-1)).toMatchObject({ kind: 'bot', label: '토스 공고는 여기에 있어요' })
  })

  test("a card's send waits while messages are queued, as fo-mobile's runSurfaceAction does", () => {
    const f = rawFixture('result-save-failed', 'v0.9.1')
    const shown = reduce(reduce(emptyChat, { type: 'send', id: 'u1', text: '저장해 줘', at: 0 }), {
      type: 'frame',
      event: { type: 'a2ui', kind: f.kind, surfaceId: f.surfaceId, messages: f.messages as unknown[], seq: 1, at: AT, turn: 'j1' },
    })
    const idle = reduce(shown, { type: 'frame', event: { type: 'done', operation: null, seq: 2, at: AT, turn: 'j1' } })
    const retryOf = (queued: boolean) =>
      threadOf(idle, 0, new Map(), queued)
        .rows.find((r) => r.kind === 'surface')
        ?.card[0]?.nodes.find((n) => n.type === 'PushDocument')?.document[0]?.actions[0]?.press
    expect(retryOf(false)?.effect).toMatchObject({ type: 'send' })
    expect(retryOf(true)?.kind).toBe('ignore')
  })

  test('a reply with no stored tokens still shows its text', () => {
    const rows = threadOf(restoreTurns([turn({ assistant: { messageId: 'a1', text: '답', sources: [] } })]), 0).rows
    expect(rows.map((r) => r.id)).toEqual(['m1', 't1:reply'])
  })
})

describe('thread status', () => {
  const running = reduce(emptyChat, { type: 'send', id: 'u1', text: '해 줘', at: 0 })
  const status = (text: string, phase: string, extra: Record<string, unknown> = {}) =>
    threadOf(reduce(running, { type: 'frame', event: { type: 'status', text, phase, since: AT, seq: 1, at: AT, turn: 'j', ...extra } as never }), 0)

  test('the mascot and status line follow the run phase', () => {
    expect(threadOf(running, 0)).toMatchObject({ running: true, status: '생각 중', mascot: 'think', link: 'open' })
    expect(status('공고 읽는 중…', 'working')).toMatchObject({ status: '공고 읽는 중', mascot: 'work' })
    expect(status('대기', 'queued', { ahead: 2 })).toMatchObject({ status: '순서를 기다리는 중 · 앞에 작업 2개', mascot: 'idle' })
    expect(status('답을 기다려요', 'waiting', { for: 'answer', cardId: 'c1' })).toMatchObject({ mascot: 'help' })
    expect(threadOf(emptyChat, 0)).toMatchObject({ running: false, status: '', mascot: 'idle', link: 'closed' })
  })
})

describe('status copy', () => {
  test('a busy queue names the wait, and a billing lock says why', () => {
    expect(errorText('QUEUE_BUSY')).toBe('지금 요청이 많아요. 잠시 뒤에 다시 보내 주세요.')
    expect(errorText('QUEUE_BUSY', { retryAfterSec: 8.2 })).toBe('지금 요청이 많아요. 9초 뒤에 다시 보내 주세요.')
    expect(errorText('QUEUE_BUSY', { retryAfterSec: 30, reason: 'BILLING_LOCKED' })).toBe('결제 정보를 정리하고 있어요. 30초 뒤에 다시 보내 주세요.')
    expect(errorText('QUEUE_BUSY', { retryAfterSec: 0 })).toBe('지금 요청이 많아요. 잠시 뒤에 다시 보내 주세요.')
  })

  test('elapsed time reads in seconds, then minutes and seconds', () => {
    expect([0, 12, 59, 60, 65, 3600].map(elapsedText)).toEqual(['0초', '12초', '59초', '1분 0초', '1분 5초', '60분 0초'])
  })

  test('a running chat reports its seconds from the run start, an idle one none', () => {
    const running = reduce(emptyChat, { type: 'send', id: 'u1', text: '해 줘', at: 1_000 })
    expect(threadOf(running, 13_900).elapsed).toBe(12)
    expect(threadOf(running, 500).elapsed).toBe(0)
    expect(threadOf(emptyChat, 5_000).elapsed).toBe(-1)
  })
})

describe('fo-mobile parity: limit, read-off, awaiting, header lamp', () => {
  const running = reduce(emptyChat, { type: 'send', id: 'u1', text: '해 줘', at: 0 })
  const frame = (event: Record<string, unknown>) => reduce(running, { type: 'frame', event: { seq: 1, at: AT, turn: 'j', ...event } as never })
  const refused = (code: string) => frame({ type: 'error', error: { code, message: 'no' } })

  test('a send refused for credits draws no line and marks the chat out of credits', () => {
    const v = threadOf(refused('INSUFFICIENT_CREDITS'), 0)
    expect(v.rows.map((r) => r.kind)).toEqual(['user'])
    expect(v).toMatchObject({ creditsOut: true, failed: true })
    expect(threadOf(refused('FEATURE_DISABLED'), 0).creditsOut).toBe(true)
    expect(threadOf(running, 0).creditsOut).toBe(false)
  })

  test('FILES_READ_OFF is its own row with fo-mobile words', () => {
    const v = threadOf(refused('FILES_READ_OFF'), 0)
    expect(v.rows.at(-1)).toMatchObject({ kind: 'readOff', text: READ_OFF_TEXT })
    expect(v.failed).toBe(true)
  })

  test('a busy queue or an upload refusal does not light the lamp red; a stop does not either', () => {
    expect(threadOf(refused('QUEUE_BUSY'), 0).failed).toBe(false)
    expect(threadOf(refused('UPLOAD_FAILED'), 0).failed).toBe(false)
    expect(threadOf(reduce(running, { type: 'stopped', resumable: true }), 0).failed).toBe(false)
    expect(threadOf(frame({ type: 'status', text: '답을 기다려요', phase: 'waiting', since: AT, for: 'answer', cardId: 'c1' }), 0).failed).toBe(true)
  })

  test('a run that ends on a card says what it waits for, with a tail that counts from the line', () => {
    const done = (awaiting: string) => threadOf(frame({ type: 'done', operation: null, awaiting }), 9_000)
    expect(done('approval')).toMatchObject({ awaiting: true, running: false, status: '확인을 기다리고 있어요', mascot: 'help', elapsed: 0 })
    expect(done('choice')).toMatchObject({ status: '답을 기다리고 있어요' })
    expect(done('approval').failed).toBe(false)
    const card = reduce(frame({ type: 'a2ui', kind: 'choice', surfaceId: 'c1', messages: [] }), {
      type: 'frame',
      event: { type: 'done', operation: null, awaiting: 'choice', seq: 2, at: AT, turn: 'j' } as never,
    })
    expect(threadOf(card, 0)).toMatchObject({ awaiting: true, answerable: 'c1', failed: true })
    expect(threadOf(frame({ type: 'done', operation: null }), 0)).toMatchObject({ awaiting: false, status: '', elapsed: -1 })
  })

  test('a turn failure counts only after the last message', () => {
    expect(
      turnFailed([
        { type: 'error', id: 'e', code: 'X', message: '' },
        { type: 'user', id: 'u', text: '다시' },
      ]),
    ).toBe(false)
    expect(
      turnFailed([
        { type: 'user', id: 'u', text: '해 줘' },
        { type: 'tool', id: 't', name: 'r', action: 'r', state: 'err', error: '안 돼요' },
      ]),
    ).toBe(true)
  })
})
