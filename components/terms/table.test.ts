import { expect, test } from 'bun:test'
import documents from './documents.json'
import { tableOf } from './table'

test('a Markdown table becomes a header and body rows; other blocks are not tables', () => {
  expect(tableOf('| 항목 | 내용 |\n| --- | --- |\n| 상호 | 데브 |\n| a\\|b | c |')).toEqual({
    header: ['항목', '내용'],
    rows: [
      { id: 0, cells: ['상호', '데브'] },
      { id: 1, cells: ['a|b', 'c'] },
    ],
  })
  expect(tableOf('본문')).toBeNull()
})

test('every shipped table has the same cell count on each row', () => {
  const blocks = Object.values(documents.documents).flatMap((doc) => doc.blocks)
  const tables = blocks.flatMap((block) => tableOf(block) ?? [])
  expect(tables.length).toBe(14)
  for (const { header, rows } of tables) for (const row of rows) expect(row.cells.length).toBe(header.length)
})
