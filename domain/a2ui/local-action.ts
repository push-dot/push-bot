import type { A2uiResultActionId } from '../../data/api/contract/a2ui'
import { A2UI_APPLY_SUFFIX, A2UI_APPLY_TEXT, A2UI_SAVE_RETRY_TEXT } from './constants'
import { walk } from './parse'
import type { A2uiSurface, DiffLine, PushChoiceNode, PushDiffNode, PushDocumentNode } from './types'

export type A2uiLocalAction =
  | { name: 'open_review' | 'share'; documentId: string }
  | { name: 'result_action'; id: A2uiResultActionId }
  | { name: 'open_plan' }
  | { name: 'change'; optionId: string }
  | { name: 'open_posting'; postingId: string }

export type LocalEffect =
  | { type: 'openReview'; lines: DiffLine[] }
  | { type: 'openDocument'; documentId: string }
  | { type: 'share'; documentId: string; name?: string }
  | { type: 'openPlan' }
  | { type: 'openPosting'; postingId: string }
  | { type: 'change'; label: string }
  | { type: 'convert'; documentId: string }
  | { type: 'send'; text: string }
  | { type: 'none' }

export type LocalContext = { busy: boolean; newestResultSurfaceId: string | null }

const NONE: LocalEffect = { type: 'none' }

const nodesOf = (surface: A2uiSurface) => [...walk(surface.root)]

const documentOf = (surface: A2uiSurface) => nodesOf(surface).find((n): n is PushDocumentNode => n.type === 'PushDocument')

const diffOf = (surface: A2uiSurface, documentId: string) =>
  nodesOf(surface).find((n): n is PushDiffNode => n.type === 'PushDiff' && n.documentId === documentId)

const optionLabel = (surface: A2uiSurface, optionId: string) =>
  nodesOf(surface)
    .filter((n): n is PushChoiceNode => n.type === 'PushChoice')
    .flatMap((n) => n.questions.flatMap((q) => q.choices))
    .find((c) => c.id === optionId)?.label

export const applyCompany = (label?: string) => (label?.endsWith(A2UI_APPLY_SUFFIX) ? label.slice(0, -A2UI_APPLY_SUFFIX.length) || undefined : undefined)

export const applyText = (company?: string) => (company ? `${company}${A2UI_APPLY_TEXT.to}` : A2UI_APPLY_TEXT.plain)

const resultEffect = (surface: A2uiSurface, id: A2uiResultActionId, ctx: LocalContext): LocalEffect => {
  const doc = documentOf(surface)
  switch (id) {
    case 'apply':
      return ctx.busy ? NONE : { type: 'send', text: applyText(applyCompany(doc?.actions.find((a) => a.id === 'apply')?.label)) }
    case 'convert':
      return doc?.documentId ? { type: 'convert', documentId: doc.documentId } : NONE
    case 'view':
      return doc?.documentId ? { type: 'openDocument', documentId: doc.documentId } : NONE
    case 'retry_save':
      return !ctx.busy && ctx.newestResultSurfaceId === surface.surfaceId ? { type: 'send', text: A2UI_SAVE_RETRY_TEXT } : NONE
  }
}

export const localEffect = (surface: A2uiSurface, action: A2uiLocalAction, ctx: LocalContext): LocalEffect => {
  switch (action.name) {
    case 'open_review': {
      const diff = diffOf(surface, action.documentId)
      return diff ? { type: 'openReview', lines: diff.lines } : { type: 'openDocument', documentId: action.documentId }
    }
    case 'share':
      return { type: 'share', documentId: action.documentId, name: documentOf(surface)?.name }
    case 'open_plan':
      return { type: 'openPlan' }
    case 'open_posting':
      return { type: 'openPosting', postingId: action.postingId }
    case 'change': {
      const label = optionLabel(surface, action.optionId)
      return label ? { type: 'change', label } : NONE
    }
    case 'result_action':
      return resultEffect(surface, action.id, ctx)
  }
}
