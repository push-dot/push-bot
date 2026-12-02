// The document review sheet's rows: a diff's lines read as a résumé (title, headline, section, role with its dates,
// text), each changed line with its sign and the numbers or moved words it changed in bold.
// Port of fo-mobile features/chat/utils/review-doc.ts and review-rows.ts (9d2047a4).

export type ReviewSign = '+' | '-' | ''

/** A line of a PushDiff (domain/a2ui DiffLine); fo-mobile also reads `~`, a moved line, as an added one. */
export type ReviewLine = { sign: string; text: string }

export type ReviewKind = 'title' | 'headline' | 'section' | 'role' | 'text'

export type ReviewPart = { text: string; strong: boolean }

export type ReviewRow = { kind: ReviewKind; sign: ReviewSign; parts: ReviewPart[]; date: string }

/** A row as the sheet draws it: `pull` tucks an added line under the removed one it replaces. */
export type ReviewRowView = ReviewRow & { key: string; text: string; pull: boolean; label: string }

export const REVIEW_COPY = { title: 'Push 프로필', close: '닫기', added: '새 줄', removed: '이전 줄', plus: '+', minus: '−' } as const

const UNIT = '(?:ms|%|배|건|명|원|초|분|시간|개월|일|년|회|만|억)'
const DATE_RANGE = /^(.*?)[\s·|]*(\d{4}\.\d{2}\s*[–-]\s*(?:현재|\d{4}\.\d{2}))$/
const MARK = { section: '## ', title: '# ' } as const
const NUM = `\\d[\\d,.]*\\s?${UNIT}?`
const CHANGED_NUMBER = new RegExp(`${NUM}(?:\\s?→\\s?${NUM})?`, 'g')
const ENDS_IN_UNIT = new RegExp(`${UNIT}$`)
const WORD = /[^\s·]+/g

const lcsLength = (a: string[], b: string[]) => {
  const row = new Array<number>(b.length + 1).fill(0)
  for (const x of a) {
    let diag = 0
    for (let j = 1; j <= b.length; j++) {
      const up = row[j] ?? 0
      row[j] = x === b[j - 1] ? diag + 1 : Math.max(up, row[j - 1] ?? 0)
      diag = up
    }
  }
  return row[b.length] ?? 0
}

const movedWords = (text: string, before: string) => {
  const now: string[] = text.match(WORD) ?? []
  const old: string[] = before.match(WORD) ?? []
  const common = lcsLength(old, now)
  if (common * 2 < Math.min(now.length, old.length)) return new Set<string>()
  return new Set(
    now.filter(
      (w) =>
        old.includes(w) &&
        lcsLength(
          old.filter((o) => o !== w),
          now.filter((n) => n !== w),
        ) === common,
    ),
  )
}

export const strongParts = (text: string, before?: string): ReviewPart[] => {
  if (!before) return [{ text, strong: false }]
  const marks: { start: number; end: number }[] = []
  for (const m of text.matchAll(CHANGED_NUMBER)) {
    const shown = m[0].trimEnd()
    const prev = text[m.index - 1]
    const moved = shown.includes('→') || ENDS_IN_UNIT.test(shown)
    if (moved && !(prev && /[A-Za-z0-9.]/.test(prev)) && !before.includes(shown)) marks.push({ start: m.index, end: m.index + shown.length })
  }
  const moved = movedWords(text, before)
  for (const m of text.matchAll(WORD)) if (moved.has(m[0])) marks.push({ start: m.index, end: m.index + m[0].length })
  marks.sort((x, y) => x.start - y.start)
  const parts: ReviewPart[] = []
  let at = 0
  for (const { start, end } of marks) {
    if (start < at) continue
    if (start > at) parts.push({ text: text.slice(at, start), strong: false })
    parts.push({ text: text.slice(start, end), strong: true })
    at = end
  }
  if (at < text.length) parts.push({ text: text.slice(at), strong: false })
  return parts.length ? parts : [{ text, strong: false }]
}

const signOf = (sign: string): ReviewSign => (sign === '~' || sign === '+' ? '+' : sign === '-' ? '-' : '')

const textOf = (row: ReviewRow) => row.parts.map((p) => p.text).join('')

const plain = (kind: ReviewKind, sign: ReviewSign, text: string, date = ''): ReviewRow => ({ kind, sign, parts: [{ text, strong: false }], date })

const removedBefore = (rows: ReviewRow[], i: number) => {
  let at = i
  while (at > 0 && rows[at - 1]?.sign === '+') at--
  const removed: string[] = []
  while (at > 0 && rows[at - 1]?.sign === '-') removed.unshift(textOf(rows[--at] as ReviewRow))
  return removed.join(' ')
}

export const reviewRows = (lines: readonly ReviewLine[]): ReviewRow[] => {
  const rows: ReviewRow[] = []
  for (const line of lines) {
    const sign = signOf(line.sign)
    for (const raw of line.text.split('\n')) {
      const text = raw.trim().replace(/\*\*/g, '')
      if (!text) continue
      const prev = rows.at(-1)
      if (text.startsWith(MARK.section)) rows.push(plain('section', sign, text.slice(MARK.section.length).trim()))
      else if (text.startsWith(MARK.title)) rows.push(plain('title', sign, text.slice(MARK.title.length).trim()))
      else {
        const body = text.replace(/^[-•]\s+/, '')
        const role = DATE_RANGE.exec(body)
        if (role?.[1] && role[2]) rows.push(plain('role', sign, role[1], role[2]))
        else if (prev?.kind === 'title' && sign === '') rows.push(plain('headline', sign, body))
        else rows.push(plain('text', sign, body))
      }
    }
  }
  return rows.map((row, i) => (row.kind === 'text' && row.sign === '+' ? { ...row, parts: strongParts(textOf(row), removedBefore(rows, i)) } : row))
}

export const reviewView = (lines: readonly ReviewLine[]): ReviewRowView[] => {
  const rows = reviewRows(lines)
  return rows.map((row, i) => ({
    ...row,
    key: String(i),
    text: textOf(row),
    pull: row.sign === '+' && rows[i - 1]?.sign === '-',
    label: row.sign ? `${row.sign === '+' ? REVIEW_COPY.added : REVIEW_COPY.removed}, ${[textOf(row), row.date].filter(Boolean).join(' ')}` : '',
  }))
}
