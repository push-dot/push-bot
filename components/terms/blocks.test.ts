import { expect, test } from 'bun:test'
import { structure } from './blocks'
import documents from './documents.json'

test('headings open articles; lists, tables and paragraphs keep their kind', () => {
  const { intro, articles } = structure([
    '머리말',
    '## 제1조',
    '본문',
    '1. 가\n2. 나',
    '- 다\n- 라',
    '| 구분 | 플랜 | 요금 |\n| --- | --- | --- |\n| 개인 | FREE | 무료 |',
  ])
  expect(intro.map((b) => b.kind)).toEqual(['paragraph'])
  expect(articles).toHaveLength(1)
  const [para, ordered, bullet, table] = articles[0]?.blocks ?? []
  expect(para?.text).toBe('본문')
  expect(ordered?.items.map((i) => `${i.marker} ${i.text}`)).toEqual(['1. 가', '2. 나'])
  expect(bullet?.items.map((i) => i.marker)).toEqual(['•', '•'])
  expect(table?.rows).toEqual([{ id: 0, name: '개인', details: ['플랜: FREE', '요금: 무료'] }])
})

test('a two-column table keeps its value unlabelled', () => {
  const { intro } = structure(['| 항목 | 내용 |\n| --- | --- |\n| 상호 | 데브 |'])
  expect(intro[0]?.rows[0]?.details).toEqual(['데브'])
})

test('every shipped document keeps all of its text', () => {
  for (const doc of Object.values(documents.documents)) {
    const { intro, articles } = structure(doc.blocks)
    const count = intro.length + articles.reduce((n, a) => n + 1 + a.blocks.length, 0)
    expect(count).toBe(doc.blocks.length)
  }
})
