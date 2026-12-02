import { describe, expect, test } from 'bun:test'
import { type ReviewLine, type ReviewRow, reviewRows, reviewView, strongParts } from './review'

// fo-mobile features/chat/__tests__/review-doc.test.ts (9d2047a4), with its REVIEW_DOC_TEXT inlined.
const text = (row: ReviewRow) => row.parts.map((p) => p.text).join('')
const strong = (parts: { text: string; strong: boolean }[]) => parts.filter((p) => p.strong).map((p) => p.text)

describe('strongParts', () => {
  test('bolds a number that is new or moved against the removed line, not digits inside a word', () => {
    expect(strong(strongParts('결제 승인 API 재설계, p95 320ms → 140ms', '결제 승인 API와 정산 배치를 맡고 있어요.'))).toEqual(['320ms → 140ms'])
    expect(strongParts('승인 성공률 99.98%를 지켰어요', '장애 없는 결제를 만드는 데 집중해 왔어요.')).toEqual([
      { text: '승인 성공률 ', strong: false },
      { text: '99.98%', strong: true },
      { text: '를 지켰어요', strong: false },
    ])
    expect(strong(strongParts('p95 응답, 3가지 방식', '응답 방식'))).toEqual([])
  })

  test('leaves a number the removed line had, and bolds nothing without one', () => {
    expect(strong(strongParts('3년간 운영, 실패율 2.1% → 0.3%', '3년간 운영'))).toEqual(['2.1% → 0.3%'])
    expect(strong(strongParts('결제 승인 p95 320ms → 140ms'))).toEqual([])
  })

  test('bolds the word a reorder moved, not words two unrelated sentences share', () => {
    expect(strong(strongParts('Kafka · Kotlin · Spring Boot · MySQL', 'Java · Spring Boot · MySQL · Kafka'))).toEqual(['Kafka'])
    expect(strong(strongParts('피크 트래픽에서도 결제 승인 성공률을 지켰어요.', '트래픽이 몰리는 기간에도 결제 장애를 줄였어요.'))).toEqual([])
  })
})

describe('reviewRows', () => {
  const lines: ReviewLine[] = [
    { sign: '', text: '# 김서준\n결제 시스템을 만드는 백엔드 개발자 · 4년차' },
    { sign: '', text: '## 경력' },
    { sign: '', text: '모아페이 · 백엔드 엔지니어 · 2022.03 – 현재' },
    { sign: '-', text: '결제 승인 API와 정산 배치를 맡고 있어요.' },
    { sign: '+', text: '- 결제 승인 API 재설계, p95 320ms → 140ms\n- 정산 배치 장애 대응, 실패율 2.1% → 0.3%' },
    { sign: '~', text: 'Kafka 기반 결제 이벤트 파이프라인 구축' },
    { sign: '+', text: '- 모아페이 · 백엔드 엔지니어 · 2022.03 – 현재' },
  ]
  const rows = reviewRows(lines)

  test('reads the markdown lines of the whole document, a role with its dates', () => {
    expect(rows.map((r) => r.kind)).toEqual(['title', 'headline', 'section', 'role', 'text', 'text', 'text', 'text', 'role'])
    expect(text(rows[0] as ReviewRow)).toBe('김서준')
    expect(rows[3]).toMatchObject({ date: '2022.03 – 현재' })
    expect(text(rows[3] as ReviewRow)).toBe('모아페이 · 백엔드 엔지니어')
  })

  test('keeps each changed line with its sign, a moved line as an added one', () => {
    expect(rows.slice(4, 8).map((r) => r.sign)).toEqual(['-', '+', '+', '+'])
    expect(strong((rows[5] as ReviewRow).parts)).toEqual(['320ms → 140ms'])
    expect(rows[8]).toMatchObject({ kind: 'role', sign: '+', date: '2022.03 – 현재' })
  })

  test('the view tucks an added line under the removed one and labels changed lines', () => {
    const view = reviewView([
      { sign: '-', text: '결제 API 개발' },
      { sign: '+', text: '결제 승인 API 재설계\nKafka 파이프라인' },
    ])
    expect(view.map((r) => [r.sign, text(r), r.pull])).toEqual([
      ['-', '결제 API 개발', false],
      ['+', '결제 승인 API 재설계', true],
      ['+', 'Kafka 파이프라인', false],
    ])
    expect(view[0]?.label).toBe('이전 줄, 결제 API 개발')
  })
})
