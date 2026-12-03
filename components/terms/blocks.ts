import { tableOf } from './table'

// fo-mobile LegalDocument model: loose blocks before the first "## " heading, then articles (heading + blocks).
export type TermsItem = { id: number; marker: string; text: string }
export type TermsBlock = {
  id: number
  kind: 'paragraph' | 'list' | 'table'
  text: string
  items: TermsItem[]
  rows: { id: number; name: string; details: string[] }[]
}
export type TermsArticle = { id: number; heading: string; blocks: TermsBlock[] }

const ORDERED = /^\d+\. /
const BULLET = '•'

// fo-mobile tableCell: with two or more value columns each detail is labelled by its column.
const detailsOf = (header: string[], cells: string[]) => {
  const labels = header.slice(1)
  return cells.slice(1).map((value, i) => (labels.length > 1 ? `${labels[i]}: ${value}` : value))
}

const blockOf = (text: string, id: number): TermsBlock => {
  const table = tableOf(text)
  if (table) {
    return {
      id,
      kind: 'table',
      text: '',
      items: [],
      rows: table.rows.map((r) => ({ id: r.id, name: r.cells[0] ?? '', details: detailsOf(table.header, r.cells) })),
    }
  }
  const lines = text.split('\n')
  const ordered = ORDERED.test(lines[0] ?? '')
  if (ordered || (lines[0] ?? '').startsWith('- ')) {
    const items = lines.map((line, i) => ({ id: i, marker: ordered ? `${i + 1}.` : BULLET, text: line.replace(ordered ? ORDERED : /^- /, '') }))
    return { id, kind: 'list', text: '', items, rows: [] }
  }
  return { id, kind: 'paragraph', text, items: [], rows: [] }
}

export const structure = (texts: string[]): { intro: TermsBlock[]; articles: TermsArticle[] } => {
  const intro: TermsBlock[] = []
  const articles: TermsArticle[] = []
  texts.forEach((text, id) => {
    if (text.startsWith('## ')) articles.push({ id, heading: text.slice(3), blocks: [] })
    else (articles.at(-1)?.blocks ?? intro).push(blockOf(text, id))
  })
  return { intro, articles }
}
