import { describe, expect, test } from 'bun:test'
import { fixture } from '../../tests/a2ui-fixtures'
import { A2UI_VERSIONS } from './constants'
import { applyCompany, localEffect } from './local-action'

const idle = (surfaceId: string | null = null) => ({ busy: false, newestResultSurfaceId: surfaceId })

describe.each(A2UI_VERSIONS)('%s fixtures', (version) => {
  test('open_review opens the diff lines the surface carries, else the document', () => {
    const edit = fixture('approval-edit', version)
    expect(localEffect(edit, { name: 'open_review', documentId: '00000000-0000-4000-8000-00000000d0c1' }, idle())).toMatchObject({
      type: 'openReview',
      lines: [{ sign: '' }, { sign: '-' }, { sign: '+' }, { sign: '' }],
    })
    expect(localEffect(fixture('result-profile', version), { name: 'open_review', documentId: 'd9' }, idle())).toEqual({
      type: 'openDocument',
      documentId: 'd9',
    })
  })

  test('result actions follow the document and the chat state', () => {
    const failed = fixture('result-save-failed', version)
    const retry = { name: 'result_action', id: 'retry_save' } as const
    expect(localEffect(failed, retry, idle(failed.surfaceId))).toEqual({ type: 'send', text: '내 서류에 저장해 줘' })
    expect(localEffect(failed, retry, idle('newer'))).toEqual({ type: 'none' })
    expect(localEffect(failed, retry, { busy: true, newestResultSurfaceId: failed.surfaceId })).toEqual({ type: 'none' })
    expect(localEffect(fixture('result-profile', version), { name: 'result_action', id: 'view' }, idle())).toEqual({
      type: 'openDocument',
      documentId: '00000000-0000-4000-8000-00000000d0c2',
    })
    expect(localEffect(fixture('paper', version), { name: 'result_action', id: 'convert' }, idle())).toEqual({ type: 'none' })
  })

  test('apply names the company from its button label', () => {
    expect(applyCompany('모아페이에 바로 지원하기')).toBe('모아페이')
    expect(applyCompany('지원하기')).toBeUndefined()
    expect(localEffect(fixture('result', version), { name: 'result_action', id: 'apply' }, idle())).toEqual({ type: 'send', text: '모아페이에 바로 지원해 줘' })
  })

  test('share, plan, posting and change pass on what the view needs', () => {
    const paper = fixture('paper', version)
    expect(localEffect(paper, { name: 'share', documentId: 'd1' }, idle())).toEqual({ type: 'share', documentId: 'd1', name: '김푸시' })
    expect(localEffect(paper, { name: 'open_plan' }, idle())).toEqual({ type: 'openPlan' })
    expect(localEffect(paper, { name: 'open_posting', postingId: 'p1' }, idle())).toEqual({ type: 'openPosting', postingId: 'p1' })
    expect(localEffect(fixture('choice-sections', version), { name: 'change', optionId: 'm_file' }, idle())).toEqual({ type: 'change', label: '이력서.pdf' })
    expect(localEffect(fixture('choice-sections', version), { name: 'change', optionId: 'nope' }, idle())).toEqual({ type: 'none' })
  })
})
