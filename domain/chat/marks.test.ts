import { describe, expect, test } from 'bun:test'
import { splitBotText } from './bot-text'
import { hitOrdinal, markRow, splitMarks } from './marks'
import type { ChatRow } from './thread'

describe('find marks', () => {
  test('a query splits a text into plain and hit pieces, case blind and word joiner tolerant', () => {
    expect(splitMarks('Push 앱의 push', 'push')).toEqual([
      { text: 'Push', hit: true },
      { text: ' 앱의 ', hit: false },
      { text: 'push', hit: true },
    ])
    expect(splitMarks('토\u2060스 공고', '토스')).toEqual([
      { text: '토\u2060스', hit: true },
      { text: ' 공고', hit: false },
    ])
    expect(splitMarks('a.b', 'a.b')).toEqual([{ text: 'a.b', hit: true }])
    expect(splitMarks('그대로', '  ')).toEqual([{ text: '그대로', hit: false }])
  })

  test('the matches of a message are numbered in reading order from the server list, newest first', () => {
    const ids = ['m2', 'm1', 'm1', 'm1']
    expect([0, 1, 2, 3].map((i) => hitOrdinal(ids, i))).toEqual([0, 2, 1, 0])
  })

  test('a bot row marks hits across bold, link and table runs and numbers the current one in order', () => {
    const row: ChatRow = {
      id: 'r',
      kind: 'bot',
      text: '',
      blocks: splitBotText('**토스** 공고와 [토스 링크](/x)\n\n| 회사 |\n| --- |\n| 토스 |'),
      sources: [],
      surfaceKind: '',
      url: '',
      marked: { parts: [] },
      live: false,
      card: [],
      undo: '',
      label: '',
    }
    const marked = markRow(row, '토스', 2)
    const texts = marked.blocks
      .flatMap((b) => [...b.lines, ...b.rows.flatMap((r) => r.cells)])
      .flatMap((l) => l.parts.filter((p) => p.mark > 0).map((p) => p.mark))
    expect(texts).toEqual([1, 1, 2])
    expect(markRow({ ...row, kind: 'notice' }, '토스', 0)).toEqual({ ...row, kind: 'notice' })
  })
})
