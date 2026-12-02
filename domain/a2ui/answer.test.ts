import { expect, test } from 'bun:test'
import { fixture } from '../../tests/a2ui-fixtures'
import { answeredByTextModel, answeredModel, answerRequest, type ChoiceInput, canSubmit, choiceState, findChoice, respond, submitLabel } from './answer'
import { A2UI_VERSIONS } from './constants'
import type { A2uiSurface, DataModel, PushChoiceNode } from './types'

const choiceOf = (surface: A2uiSurface) => {
  const choice = findChoice(surface)
  if (!choice) throw new Error(`${surface.surfaceId} has no PushChoice`)
  return choice
}

const play = (surface: A2uiSurface, inputs: ChoiceInput[], interactive = true) => {
  const choice = choiceOf(surface)
  let model: DataModel = surface.model
  for (const input of inputs) {
    const outcome = respond(choice, model, interactive, input)
    if (outcome.type === 'select') model = outcome.model
    else return { outcome, model }
  }
  return { outcome: { type: 'ignore' as const }, model }
}

const tap = (optionId: string, questionId = 'q'): ChoiceInput => ({ type: 'tap', questionId, optionId })

const cases: [string, ChoiceInput[]][] = [
  ['approval-tool', [tap('approve')]],
  ['approval-edit', [tap('skip')]],
  ['choice-single', [tap('ready')]],
  ['choice-multiple', [tap('cover_letter'), tap('resume'), { type: 'submit' }]],
  ['choice-sections', [tap('m_github', 'materials'), { type: 'submit' }]],
]

test('the input that answers each open fixture produces the body its answered fixture records, in both versions', () => {
  for (const version of A2UI_VERSIONS) {
    for (const [name, inputs] of cases) {
      const open = fixture(name, version)
      const answered = fixture(`${name}-answered`, version)
      const { outcome, model } = play(open, inputs)
      if (outcome.type !== 'answer') throw new Error(`${name} did not answer`)
      const recorded = choiceState(choiceOf(answered), answered.model)
      expect([name, outcome.body.optionIds ?? [outcome.body.optionId]]).toEqual([name, recorded.picked])
      expect(choiceState(choiceOf(open), answeredModel(choiceOf(open), model, outcome.body))).toMatchObject({ open: false, picked: recorded.picked })
    }
  }
})

test('the answer bodies match the approvals contract', () => {
  expect(play(fixture('approval-tool'), [tap('approve')]).outcome).toEqual({ type: 'answer', body: { optionId: 'approve' } })
  expect(play(fixture('choice-multiple'), [tap('cover_letter'), tap('resume'), { type: 'submit' }]).outcome).toEqual({
    type: 'answer',
    body: { optionId: 'resume', optionIds: ['resume', 'cover_letter'] },
  })
  expect(play(fixture('choice-sections'), [{ type: 'submit' }]).outcome).toEqual({
    type: 'answer',
    body: { optionId: 'submit', optionIds: ['submit', 'resume', 'm_file', 'm_github', 'preserve'] },
  })
  expect(play(fixture('choice-templates'), [{ type: 'secondary' }]).outcome).toEqual({ type: 'answer', body: { optionId: 'cancel' } })
})

test('picks write the bound selection, unpicking a multiple pick and replacing a single pick', () => {
  const sections = fixture('choice-sections')
  const { model } = play(sections, [tap('m_github', 'materials'), tap('portfolio', 'targets'), tap('concise', 'tone')])
  expect(choiceState(choiceOf(sections), model).selected).toEqual({ targets: ['resume', 'portfolio'], materials: ['m_file'], tone: ['concise'] })
  expect(model.selected).toEqual(choiceState(choiceOf(sections), model).selected)
})

test('the submit label follows the picked template, and a pick-form submit needs a pick', () => {
  const templates = fixture('choice-templates')
  const choice = choiceOf(templates)
  expect(submitLabel(choice, choiceState(choice, templates.model).selected)).toBe('클래식으로 만들기')
  expect(submitLabel(choice, choiceState(choice, play(templates, [tap('MODERN', 'template')]).model).selected)).toBe('모던으로 만들기')
  expect(submitLabel(choice, choiceState(choice, play(templates, [tap('ATS', 'template')]).model).selected)).toBe('만들기')
  const multiple = choiceOf(fixture('choice-multiple'))
  expect(canSubmit(multiple, {})).toBe(false)
  expect(play(fixture('choice-multiple'), [{ type: 'submit' }]).outcome).toEqual({ type: 'ignore' })
})

test('nothing answers on an answered surface, a non-interactive one, a display row or a material row', () => {
  expect(play(fixture('approval-tool-answered'), [tap('approve')]).outcome).toEqual({ type: 'ignore' })
  expect(play(fixture('approval-tool'), [tap('approve')], false).outcome).toEqual({ type: 'ignore' })
  expect(play(fixture('approval-tool'), [tap('nope')]).outcome).toEqual({ type: 'ignore' })
  const surface = fixture('choice-sections')
  const choice: PushChoiceNode = {
    ...choiceOf(surface),
    questions: choiceOf(surface).questions.map((q, i) => ({
      ...q,
      answerable: i !== 0,
      choices: q.choices.map((c) => ({ ...c, change: q.id === 'materials' })),
    })),
  }
  expect(respond(choice, surface.model, true, tap('portfolio', 'targets'))).toEqual({ type: 'ignore' })
  expect(respond(choice, surface.model, true, tap('m_file', 'materials'))).toEqual({ type: 'ignore' })
  expect(respond(choice, surface.model, true, { type: 'submit' })).toEqual({
    type: 'answer',
    body: { optionId: 'submit', optionIds: ['submit', 'm_file', 'm_github', 'preserve'] },
  })
})

test('a typed reply closes the surface with no picks', () => {
  const surface = fixture('choice-single')
  const choice = choiceOf(surface)
  expect(choiceState(choice, answeredByTextModel(choice, surface.model))).toMatchObject({ open: false, picked: [] })
})

test('only approval and choice surfaces build an approvals request', () => {
  expect(answerRequest('bot 1', fixture('approval-tool'), { optionId: 'approve' })).toEqual({
    method: 'POST',
    path: 'bots/bot%201/approvals/00000000-0000-4000-8000-00000000c0de',
    body: { optionId: 'approve' },
  })
  expect(answerRequest('b1', fixture('result'), { optionId: 'x' })).toBeUndefined()
})
