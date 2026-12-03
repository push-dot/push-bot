import { type Block, keepLineWords, type Line, type Part } from './bot-text'
import type { ChatRow } from './thread'

// Port of fo-mobile features/chat/utils/find.ts splitMarks, hitOf (9d2047a4): a find hit is marked word by word,
// the current hit stronger. The query tolerates the word joiners fo-mobile puts between characters.
const WORD_JOINER = '⁠'

export const MARK = { none: 0, hit: 1, current: 2 } as const

const escapeRegExp = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

const patternOf = (query: string) => new RegExp(`(${[...query].map(escapeRegExp).join(`${WORD_JOINER}*`)})`, 'gi')

export type Piece = { text: string; hit: boolean }

export const splitMarks = (text: string, query: string): Piece[] => {
  const q = query.trim()
  if (!q) return [{ text, hit: false }]
  return text
    .split(patternOf(q))
    .map((part, i) => ({ text: part, hit: i % 2 === 1 }))
    .filter((piece) => piece.text !== '')
}

/** The position, in reading order, of a match among its message's matches. The server lists them newest first. */
export const hitOrdinal = (messageIds: readonly string[], index: number) => {
  const id = messageIds[index]
  const total = messageIds.filter((m) => m === id).length
  const rank = messageIds.slice(0, index).filter((m) => m === id).length
  return total - 1 - rank
}

type Count = { next: number }

const markPart = (part: Part, query: string, current: number, count: Count): Part[] =>
  splitMarks(part.text, query).map((piece) => {
    if (!piece.hit) return { ...part, text: piece.text, mark: MARK.none }
    const mark = count.next === current ? MARK.current : MARK.hit
    count.next += 1
    return { ...part, text: piece.text, mark }
  })

const markLine = (line: Line, query: string, current: number, count: Count): Line => ({ parts: line.parts.flatMap((p) => markPart(p, query, current, count)) })

const markBlock = (block: Block, query: string, current: number, count: Count): Block => ({
  ...block,
  lines: block.lines.map((l) => markLine(l, query, current, count)),
  rows: block.rows.map((r) => ({ cells: r.cells.map((c) => markLine(c, query, current, count)) })),
})

/** Marks every hit of `query` in a user or bot row; `current` is the hit to stress (-1 for none). */
export const markRow = (row: ChatRow, query: string, current: number): ChatRow => {
  const count: Count = { next: 0 }
  if (row.kind === 'user')
    return { ...row, marked: keepLineWords(markLine({ parts: [{ text: row.text, bold: false, route: '', mark: MARK.none }] }, query, current, count)) }
  if (row.kind === 'bot') return { ...row, blocks: row.blocks.map((b) => markBlock(b, query, current, count)) }
  return row
}
