// Port of fo-mobile features/chat/utils/bot-text.ts and rich-text.ts (9d2047a4): a bot reply is a list of blocks
// with inline bold and app links, drawn by the view without a Markdown engine so tables get their own layout.
import { keepHangulWords, keepPartsWhole } from '../text'
import { columnPercents } from './table-columns'

/** `mark`: 0 plain, 1 a find hit, 2 the current find hit (domain/chat/marks.ts). */
export type Part = { text: string; bold: boolean; route: string; mark: number }

export type Line = { parts: Part[] }

export type TableRow = { cells: Line[] }

export type BlockKind = 'paragraph' | 'heading' | 'sub' | 'link' | 'bullets' | 'ordered' | 'list' | 'table'

/** One shape for every block so the view can switch on `kind`; fields a kind does not use stay empty. `widths`: a table's column widths as CSS percentages. */
export type Block = { kind: BlockKind; level: number; route: string; lines: Line[]; head: string[]; rows: TableRow[]; widths: string[] }

const LINE = {
  list: /^\s*[-*]\s+(.*\S)\s*$/,
  bullet: /^\s*•\s+(.*\S)\s*$/,
  link: /^\[([^\]]+)\]\((\/(?![/\\])[^)\s]*)\)(.*)$/,
  ordered: /^\s*\d+[.)]\s+(.*\S)\s*$/,
  heading: /^(#{1,6})\s+(.*\S)\s*$/,
  sub: /^>\s+(.*\S)\s*$/,
  table: /^\s*\|.*\|\s*$/,
  tableRule: /^\s*\|(\s*:?-{3,}:?\s*\|)+\s*$/,
} as const

// An app path only: `//host` and `/\host` are another site to a browser, so a model's answer cannot link out.
const RICH_PART = /(\*\*.+?\*\*|\[[^\]]+\]\(\/(?![/\\])[^)\s]*\))/g
const RICH_LINK = /^\[([^\]]+)\]\((\/(?![/\\])[^)\s]*)\)$/
const BOLD = '**'
const MINOR_HEADING_FROM = 3
const TABLE_BODY_OFFSET = 2

export const partsOf = (text: string): Part[] =>
  text
    .split(RICH_PART)
    .map((token, i): Part => {
      if (i % 2 === 0) return { text: token, bold: false, route: '', mark: 0 }
      const link = RICH_LINK.exec(token)
      if (link) return { text: link[1] ?? '', bold: false, route: link[2] ?? '', mark: 0 }
      return { text: token.slice(BOLD.length, -BOLD.length), bold: true, route: '', mark: 0 }
    })
    .filter((p) => p.text !== '')

const lineOf = (text: string): Line => ({ parts: partsOf(text) })

const cellsOf = (line: string) =>
  line
    .trim()
    .slice(1, -1)
    .split(/(?<!\\)\|/)
    .map((cell) => cell.trim().replaceAll('\\|', '|'))

const block = (kind: BlockKind, fields: Partial<Block>): Block => ({ kind, level: 0, route: '', lines: [], head: [], rows: [], widths: [], ...fields })

const listKind = (line: string): { kind: BlockKind; text: string } | null => {
  const ordered = LINE.ordered.exec(line)?.[1]
  if (ordered) return { kind: 'ordered', text: ordered }
  const bullet = LINE.bullet.exec(line)?.[1]
  if (bullet) return { kind: 'bullets', text: bullet }
  const item = LINE.list.exec(line)?.[1]
  return item ? { kind: 'list', text: item } : null
}

export const splitBotText = (text: string): Block[] => {
  const blocks: Block[] = []
  const lines = text.split('\n')
  for (let at = 0; at < lines.length; at++) {
    const line = lines[at] ?? ''
    if (LINE.table.test(line) && LINE.tableRule.test(lines[at + 1] ?? '')) {
      const rows: TableRow[] = []
      let end = at + TABLE_BODY_OFFSET
      while (LINE.table.test(lines[end] ?? '')) rows.push({ cells: cellsOf(lines[end++] ?? '').map(lineOf) })
      const head = cellsOf(line)
      const plain = rows.map((r) => r.cells.map((c) => c.parts.map((p) => p.text).join('')))
      blocks.push(block('table', { head, rows, widths: columnPercents(head, plain) }))
      at = end - 1
      continue
    }
    const heading = LINE.heading.exec(line)
    if (heading) {
      blocks.push(block('heading', { level: (heading[1] ?? '').length < MINOR_HEADING_FROM ? 1 : 2, lines: [lineOf(heading[2] ?? '')] }))
      continue
    }
    const sub = LINE.sub.exec(line)?.[1]
    if (sub) {
      const to = LINE.link.exec(sub)
      blocks.push(to ? block('sub', { route: to[2] ?? '', lines: [lineOf(`${to[1]}${to[3]}`)] }) : block('sub', { lines: [lineOf(sub)] }))
      continue
    }
    const link = LINE.link.exec(line.trim())
    if (link) {
      blocks.push(block('link', { route: link[2] ?? '', lines: [lineOf(link[1] ?? ''), lineOf((link[3] ?? '').trimEnd())] }))
      continue
    }
    const item = listKind(line)
    const last = blocks.at(-1)
    if (item) {
      if (last?.kind === item.kind) last.lines.push(lineOf(item.text))
      else blocks.push(block(item.kind, { lines: [lineOf(item.text)] }))
    } else if (line.trim()) {
      if (last?.kind === 'paragraph') last.lines.push(lineOf(line.trim()))
      else blocks.push(block('paragraph', { lines: [lineOf(line.trim())] }))
    }
  }
  return blocks
}

/** Every visible character of a reply, without Markdown marks: what find and a screen reader read. */
export const plainOf = (text: string) =>
  splitBotText(text)
    .flatMap((b) => [
      ...b.head,
      ...b.lines.flatMap((l) => l.parts.map((p) => p.text)),
      ...b.rows.flatMap((r) => r.cells.flatMap((c) => c.parts.map((p) => p.text))),
    ])
    .join(' ')

/** A line as it is drawn: Korean words kept whole across its runs (domain/text.ts), after the markdown is read. */
export const keepLineWords = (line: Line): Line => {
  const texts = keepPartsWhole(line.parts.map((p) => p.text))
  return { parts: line.parts.map((p, i) => ({ ...p, text: texts[i] ?? p.text })) }
}

export const keepBlockWords = (block: Block): Block => ({
  ...block,
  lines: block.lines.map(keepLineWords),
  head: block.head.map(keepHangulWords),
  rows: block.rows.map((r) => ({ cells: r.cells.map(keepLineWords) })),
})

/** One plain run of text, as a row that is not markdown draws it. */
export const plainLine = (text: string): Line => keepLineWords({ parts: [{ text, bold: false, route: '', mark: 0 }] })
