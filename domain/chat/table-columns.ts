// Port of fo-mobile features/chat/utils/table-columns.ts and shared/utils/text.ts textWidth (9d2047a4): a reply's
// table splits its width by what each column holds, never narrower than a column's longest word.

/** fo-mobile CELL: header 13 semibold, body 14 regular, 14 between columns, tracking -0.02 em. */
export const CELL = { padRight: 14, body: 14, head: 13 } as const

const CELL_TRACKING = -0.02

/** The width fo-mobile's MdTable gets in a 390 pt screen: the 88% Bot bubble of a 350 pt thread, less its 15 pt sides. */
export const TABLE_WIDTH = 278

// Advance widths per 1000 em of printable ASCII (32-126), fo-mobile TEXT_WIDTH_REGULAR / _SEMIBOLD.
const REGULAR = [
  224, 323, 474, 555, 555, 921, 680, 278, 338, 338, 467, 555, 278, 347, 278, 392, 555, 555, 555, 555, 555, 555, 555, 555, 555, 555, 278, 278, 555, 555, 555,
  474, 946, 608, 657, 638, 688, 589, 552, 689, 728, 293, 535, 646, 543, 812, 723, 742, 633, 742, 635, 596, 599, 721, 575, 878, 573, 531, 603, 338, 392, 338,
  555, 559, 606, 563, 618, 510, 620, 554, 325, 564, 607, 275, 275, 552, 284, 926, 610, 606, 620, 620, 388, 468, 377, 607, 521, 802, 498, 521, 475, 338, 270,
  338, 555,
]
const SEMIBOLD = [
  226, 357, 546, 580, 580, 951, 723, 311, 367, 367, 495, 580, 311, 364, 311, 389, 580, 580, 580, 580, 580, 580, 580, 580, 580, 580, 311, 311, 580, 580, 580,
  503, 990, 632, 674, 651, 707, 608, 576, 709, 749, 319, 559, 675, 568, 842, 742, 762, 658, 762, 669, 616, 618, 740, 606, 904, 611, 566, 610, 367, 389, 367,
  580, 565, 620, 583, 637, 522, 637, 573, 359, 588, 631, 296, 297, 589, 306, 953, 632, 620, 637, 637, 423, 487, 408, 629, 560, 846, 544, 559, 501, 367, 289,
  367, 580,
]
const OTHER: Record<'regular' | 'semibold', Record<string, number>> = { regular: { '·': 561, '›': 302 }, semibold: { '·': 583, '›': 318 } }
const WIDE = 920
const ASCII_FIRST = 32
const ASCII_LAST = 126
const EM = 1000

export const textWidth = (text: string, size: number, weight: 'regular' | 'semibold', tracking = 0) => {
  const ascii = weight === 'semibold' ? SEMIBOLD : REGULAR
  let units = 0
  let count = 0
  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 0
    units += code >= ASCII_FIRST && code <= ASCII_LAST ? (ascii[code - ASCII_FIRST] ?? WIDE) : (OTHER[weight][ch] ?? WIDE)
    count += 1
  }
  return (units * size) / EM + tracking * count
}

const cellWidth = (text: string, head: boolean) =>
  textWidth(text, head ? CELL.head : CELL.body, head ? 'semibold' : 'regular', CELL_TRACKING * (head ? CELL.head : CELL.body))

const longestWord = (text: string) => text.split(/\s+/).reduce((a, b) => (cellWidth(b, false) > cellWidth(a, false) ? b : a), '')

const padOf = (col: number, columns: number) => (col === columns - 1 ? 0 : CELL.padRight)

/** Each column's width out of `avail`: content widths when they fit (the last column takes the rest), else shares clamped to the longest word. */
export const tableColumns = (head: readonly string[], rows: readonly (readonly string[])[], avail: number) => {
  const cells = (col: number) => [{ text: head[col] ?? '', head: true }, ...rows.map((row) => ({ text: row[col] ?? '', head: false }))]
  const maxs = head.map((_, col) => Math.max(...cells(col).map((c) => cellWidth(c.text, c.head))) + padOf(col, head.length))
  const mins = head.map(
    (_, col) => Math.max(...cells(col).map((c) => (c.head ? cellWidth(c.text, true) : cellWidth(longestWord(c.text), false)))) + padOf(col, head.length),
  )
  const total = maxs.reduce((a, b) => a + b, 0)
  if (total <= avail) return maxs.map((w, i) => (i === maxs.length - 1 ? w + avail - total : w))
  const widths = [...maxs]
  let free = maxs.map((_, i) => i)
  let room = avail
  while (free.length) {
    const sum = free.reduce((a, i) => a + (maxs[i] ?? 0), 0)
    const clamped = free.filter((i) => (room * (maxs[i] ?? 0)) / sum < (mins[i] ?? 0))
    if (!clamped.length) {
      for (const i of free) widths[i] = (room * (maxs[i] ?? 0)) / sum
      break
    }
    for (const i of clamped) {
      widths[i] = mins[i] ?? 0
      room -= mins[i] ?? 0
    }
    free = free.filter((i) => !clamped.includes(i))
  }
  return widths
}

const PERCENT = 100
const PRECISION = 10

/** The columns as CSS percentages of the table, so a wider or narrower screen keeps fo-mobile's split. */
export const columnPercents = (head: readonly string[], rows: readonly (readonly string[])[]) =>
  tableColumns(head, rows, TABLE_WIDTH).map((w) => `${Math.round((w / TABLE_WIDTH) * PERCENT * PRECISION) / PRECISION}%`)
