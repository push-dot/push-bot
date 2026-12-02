import { describe, expect, test } from 'bun:test'
import { splitBotText } from './bot-text'
import { CELL, columnPercents, tableColumns, textWidth } from './table-columns'

const sum = (ws: number[]) => ws.reduce((a, b) => a + b, 0)

describe('table columns (fo-mobile tableColumns)', () => {
  test('text width reads ASCII from the font table and wide letters as 0.92 em', () => {
    expect(textWidth('A', 1000, 'regular')).toBe(608)
    expect(textWidth('가', 10, 'regular')).toBe(9.2)
    expect(textWidth('A', 1000, 'semibold')).toBe(632)
  })

  test('columns that fit keep their content width and the last one takes the rest', () => {
    const ws = tableColumns(['항목', '값'], [['경력', '5년']], 278)
    expect(sum(ws)).toBeCloseTo(278)
    expect(ws[0]).toBeCloseTo(textWidth('경력', CELL.body, 'regular', -0.02 * CELL.body) + CELL.padRight)
  })

  test('columns that do not fit share the width but never go under their longest word', () => {
    const long = '아주 긴 설명이 들어가서 한 줄에 다 들어가지 않는 칸이에요 정말 길어요'
    const ws = tableColumns(['이름', '설명'], [['토스뱅크', long]], 278)
    expect(sum(ws)).toBeCloseTo(278)
    expect(ws[0]).toBeGreaterThanOrEqual(textWidth('토스뱅크', CELL.body, 'regular', -0.02 * CELL.body) + CELL.padRight - 0.001)
    expect(ws[1]).toBeGreaterThan(ws[0] ?? 0)
  })

  test('a reply table carries the split as percentages', () => {
    const [table] = splitBotText('| 항목 | 내 이력 |\n| --- | --- |\n| 경력 | **5년** |')
    expect(table?.widths).toEqual(columnPercents(['항목', '내 이력'], [['경력', '5년']]))
    expect(table?.widths.at(-1)?.endsWith('%')).toBe(true)
  })
})
