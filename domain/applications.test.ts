import { describe, expect, test } from 'bun:test'
import { type Application, appliedOnly, brandColor, monthDay, rowOf, stageBadge, stageSolid } from './applications'

const app = (over: Partial<Application> = {}): Application => ({
  id: 'a1',
  jobId: 'j1',
  company: '푸시',
  title: '백엔드',
  stage: 'APPLIED',
  appliedAt: '2026-10-14T00:00:00Z',
  createdAt: '2026-10-01T00:00:00Z',
  ...over,
})

describe('applications', () => {
  test('stage badges use the push-fe labels', () => {
    expect(['APPLIED', 'SCREENING', 'INTERVIEW', 'OFFER', 'ACCEPTED', 'REJECTED', 'WITHDRAWN', 'READY'].map((s) => stageBadge(s as never))).toEqual([
      '지원함',
      '서류',
      '면접',
      '합격',
      '합격',
      '불합격',
      '불합격',
      '준비 중',
    ])
  })

  test('only an offer or an acceptance is a solid badge', () => {
    expect((['OFFER', 'ACCEPTED', 'INTERVIEW'] as const).map(stageSolid)).toEqual([true, true, false])
  })

  test('keeps a sent application and drops a draft that was never applied', () => {
    const list = [app({ id: 'sent' }), app({ id: 'draft', stage: 'READY', appliedAt: null }), app({ id: 'moved', stage: 'INTERVIEW', appliedAt: null })]
    expect(appliedOnly(list).map((a) => a.id)).toEqual(['sent', 'moved'])
  })

  test('month and day read like fo-mobile, empty when the date is missing', () => {
    expect([monthDay('2026-10-04T00:00:00Z'), monthDay(null), monthDay('x')]).toEqual(['10월 4일', '', ''])
  })

  test('a company always gets the same brand color from the board palette', () => {
    expect(brandColor('푸시')).toBe(brandColor('푸시'))
    expect(brandColor('푸시')).toMatch(/^#[0-9A-F]{6}$/)
    // What push-fe packages/shared brand-of.ts brandColor returns for these (push-fe 25be7cf4, run with bun);
    // scripts/parity leans on the copy matching it. The emoji is outside the BMP, where charCodeAt and codePointAt part.
    expect(['모아페이', '도토리증권', '푸시', '😀랩스'].map(brandColor)).toEqual(['#1864AB', '#343A40', '#D9480F', '#3B5BDB'])
  })

  test('the row falls back to the creation date and reads as one label', () => {
    expect(rowOf(app({ appliedAt: null, stage: 'OFFER' }))).toMatchObject({
      meta: '푸시 · 10월 1일',
      label: '푸시 백엔드 합격',
      initial: '푸',
      solid: true,
    })
  })
})
