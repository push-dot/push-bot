import type { A2uiAnswerContext } from '../../data/api/contract/a2ui'
import { A2UI_ANSWERABLE_KINDS, A2UI_MODEL_PATH, A2UI_SUBMIT_OPTION_ID } from './constants'
import { isBinding, isSelection, pathOf, readPointer, resolveBoolean, resolveStrings, writePointer } from './data-model'
import { walk } from './parse'
import type { A2uiSurface, ChoiceQuestion, DataModel, PushChoiceNode, Selection } from './types'

export type ChoiceState = { open: boolean; picked: string[]; selected: Selection }

export type ChoiceInput = { type: 'tap'; questionId: string; optionId: string } | { type: 'submit' } | { type: 'secondary' }

export type ChoiceOutcome = { type: 'answer'; body: A2uiAnswerContext } | { type: 'select'; model: DataModel } | { type: 'ignore' }

export type AnswerRequest = { method: 'POST'; path: string; body: A2uiAnswerContext }

const IGNORE: ChoiceOutcome = { type: 'ignore' }

export const findChoice = (surface: A2uiSurface): PushChoiceNode | undefined => {
  for (const node of walk(surface.root)) if (node.type === 'PushChoice') return node
  return undefined
}

/** Whether a card still takes an answer: its choice is open (fo-mobile surface `isOpen`). */
export const isOpenCard = (surface: A2uiSurface) => {
  const choice = findChoice(surface)
  return choice !== undefined && choiceState(choice, surface.model).open
}

export const selectionPath = (choice: PushChoiceNode) => pathOf(choice.selected, A2UI_MODEL_PATH.selected)

export const choiceState = (choice: PushChoiceNode, model: DataModel): ChoiceState => {
  const stored = readPointer(model, selectionPath(choice))
  const literal = isBinding(choice.selected) ? undefined : choice.selected
  return {
    open: resolveBoolean(choice.open, model) === true,
    picked: resolveStrings(choice.picked, model) ?? [],
    selected: isSelection(stored) ? stored : (literal ?? {}),
  }
}

const pickBody = (ids: string[]): A2uiAnswerContext | undefined => {
  const [first] = ids
  if (first === undefined) return undefined
  return ids.length > 1 ? { optionId: first, optionIds: ids } : { optionId: first }
}

const submitBody = (ids: string[]): A2uiAnswerContext => ({ optionId: A2UI_SUBMIT_OPTION_ID, optionIds: [A2UI_SUBMIT_OPTION_ID, ...ids] })

const inChoiceOrder = (question: ChoiceQuestion, ids: readonly string[]) => question.choices.map((c) => c.id).filter((id) => ids.includes(id))

export const answerIds = (choice: PushChoiceNode, selected: Selection) =>
  choice.questions.filter((q) => q.answerable).flatMap((q) => inChoiceOrder(q, selected[q.id] ?? []))

export const submitLabel = (choice: PushChoiceNode, selected: Selection) => {
  const labels = choice.submit?.labels ?? {}
  for (const q of choice.questions) {
    const id = q.multiple ? undefined : selected[q.id]?.[0]
    const label = id === undefined ? undefined : labels[id]
    if (label !== undefined) return label
  }
  return choice.submit?.label ?? ''
}

export const canSubmit = (choice: PushChoiceNode, selected: Selection) => choice.answer === 'submit' || answerIds(choice, selected).length > 0

const answer = (body: A2uiAnswerContext | undefined): ChoiceOutcome => (body ? { type: 'answer', body } : IGNORE)

const tap = (choice: PushChoiceNode, state: ChoiceState, model: DataModel, questionId: string, optionId: string): ChoiceOutcome => {
  const question = choice.questions.find((q) => q.id === questionId)
  const option = question?.choices.find((c) => c.id === optionId)
  if (!question || !option) return IGNORE
  if (choice.form === 'buttons') return answer(pickBody([option.id]))
  if (!question.answerable || option.change) return IGNORE
  if (!question.multiple && !choice.submit && choice.questions.length === 1) return answer(pickBody([option.id]))
  const current = state.selected[question.id] ?? []
  const next = question.multiple
    ? inChoiceOrder(question, current.includes(option.id) ? current.filter((id) => id !== option.id) : [...current, option.id])
    : [option.id]
  return { type: 'select', model: writePointer(model, selectionPath(choice), { ...state.selected, [question.id]: next }) }
}

export const respond = (choice: PushChoiceNode, model: DataModel, interactive: boolean, input: ChoiceInput): ChoiceOutcome => {
  const state = choiceState(choice, model)
  if (!interactive || !state.open) return IGNORE
  switch (input.type) {
    case 'tap':
      return tap(choice, state, model, input.questionId, input.optionId)
    case 'submit': {
      const ids = answerIds(choice, state.selected)
      return answer(choice.answer === 'submit' ? submitBody(ids) : pickBody(ids))
    }
    case 'secondary':
      return answer(choice.secondary && pickBody([choice.secondary.id]))
  }
}

const settle = (choice: PushChoiceNode, model: DataModel, picked: readonly string[]) =>
  writePointer(writePointer(model, pathOf(choice.open, A2UI_MODEL_PATH.open), false), pathOf(choice.picked, A2UI_MODEL_PATH.picked), [...picked])

export const answeredModel = (choice: PushChoiceNode, model: DataModel, body: A2uiAnswerContext) => settle(choice, model, body.optionIds ?? [body.optionId])

export const answeredByTextModel = (choice: PushChoiceNode, model: DataModel) => settle(choice, model, [])

export const takesAnswer = (surface: A2uiSurface) => (A2UI_ANSWERABLE_KINDS as readonly string[]).includes(surface.kind)

export const approvalPath = (botId: string, cardId: string) => `bots/${encodeURIComponent(botId)}/approvals/${encodeURIComponent(cardId)}`

/** The approvals body as fo-mobile's answer builds it: the first id, and every id when there are more. */
export const answerBody = (optionId: string, optionIds: readonly string[]): A2uiAnswerContext =>
  optionIds.length > 0 ? { optionId, optionIds: [...optionIds] } : { optionId }

export const answerRequest = (botId: string, surface: A2uiSurface, body: A2uiAnswerContext): AnswerRequest | undefined =>
  takesAnswer(surface) ? { method: 'POST', path: approvalPath(botId, surface.surfaceId), body } : undefined

/** fo-mobile answeredPatch / reopenPatch: data model updates appended to a surface's messages. */
export const withModel = (messages: readonly unknown[], surfaceId: string, values: Readonly<Record<string, unknown>>): unknown[] => {
  const [first] = messages
  const version = typeof first === 'object' && first !== null && 'version' in first ? first.version : undefined
  return [...messages, ...Object.entries(values).map(([key, value]) => ({ version, updateDataModel: { surfaceId, path: `/${key}`, value } }))]
}
