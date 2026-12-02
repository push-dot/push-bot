import { describe, expect, test } from 'bun:test'
import { copyBody, copyTitle, copyVersionBody, deleteDocBody, displayName, previewOf, renamedFileName, titleInfo } from './docs'

describe('names', () => {
  test('a file name loses only a known extension, and the new name keeps it', () => {
    expect(displayName('서준_이력서.pdf')).toBe('서준_이력서')
    expect(displayName('.pdf')).toBe('.pdf')
    expect(displayName('notes.v2')).toBe('notes.v2')
    expect(renamedFileName('새 이름', '서준_이력서.PDF')).toBe('새 이름.PDF')
    expect(renamedFileName('새 이름', 'plain')).toBe('새 이름')
  })

  test('the delete body picks the object particle from the name', () => {
    expect(deleteDocBody('이력서.pdf')).toBe('이력서를 서류에서 지워요. 이 서류로 지원한 기록은 남아요.')
    expect(deleteDocBody('경력기술서.pdf')).toBe('경력기술서를 서류에서 지워요. 이 서류로 지원한 기록은 남아요.')
    expect(deleteDocBody('포트폴리오 곰.pdf')).toBe('포트폴리오 곰을 서류에서 지워요. 이 서류로 지원한 기록은 남아요.')
  })
})

describe('copy', () => {
  test('the copy title is clipped so the suffix fits in 300', () => {
    expect(copyTitle('기본 이력서')).toBe('기본 이력서 사본')
    expect(Array.from(copyTitle('가'.repeat(400))).length).toBe(300)
  })

  test('the copy body defaults the template and language and keeps the blocks that carry evidence', () => {
    expect(copyBody({ applicationId: null, title: 'a', kind: 'RESUME' })).toEqual({
      applicationId: null,
      title: 'a 사본',
      kind: 'RESUME',
      template: 'SIMPLE',
      language: 'ko',
    })
    expect(
      copyVersionBody(3, {
        content: { x: 1 },
        blocks: [
          { id: 'b', text: 't', evidenceRefs: ['e'] },
          { id: 'c', text: 'u' },
        ],
      }),
    ).toEqual({
      expectedRevision: 3,
      content: { x: 1 },
      blocks: [
        { id: 'b', text: 't', evidenceRefs: ['e'] },
        { id: 'c', text: 'u' },
      ],
    })
  })
})

describe('preview', () => {
  test('a draft becomes the paper: periods with dots, an open end is 현재, skills joined', () => {
    const p = previewOf({
      displayName: '김서준',
      headline: '',
      tenureYears: 3,
      intro: '소개',
      careers: [
        { company: '모아페이', title: '백엔드', start: '2021-03', end: '' },
        { company: '도토리', title: '서버', start: '2019-01', end: '2021-02' },
      ],
      skills: ['Go', 'SQL'],
    })
    expect(p.label).toBe('김서준 서류 미리보기')
    expect(p.careers.map((c) => c.period)).toEqual(['2021.03 – 현재', '2019.01 – 2021.02'])
    expect(p.skills).toBe('Go · SQL')
    expect(p.has).toBe(true)
  })
})

describe('titleInfo', () => {
  test('counts code points, so an emoji is one, and flags a name over 40', () => {
    expect(titleInfo('😀'.repeat(40))).toEqual({ count: 40, over: false })
    expect(titleInfo(`${'가'.repeat(40)} `)).toEqual({ count: 40, over: false })
    expect(titleInfo('가'.repeat(41)).over).toBe(true)
  })
})
