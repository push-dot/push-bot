import type { A2uiAnswerContext } from '../../data/api/contract/a2ui'
import { answeredModel, canSubmit, choiceState, findChoice, respond, selectionPath, submitLabel } from './answer'
import {
  A2UI_CONTAINER_TYPES,
  A2UI_FIT_EXAMPLES,
  A2UI_ICON_SYMBOLS,
  A2UI_LOCAL_PATH,
  A2UI_MAX_DEPTH,
  A2UI_MINUS_SIGN,
  A2UI_MISSING_PREFIX,
  A2UI_RESULT_ACTION_IDS,
  A2UI_UNKNOWN_ICON,
} from './constants'
import { isBinding, pathOf, readPointer, resolve, resolveBoolean, resolveString, resolveTodoItems, writePointer } from './data-model'
import { type A2uiLocalAction, type LocalContext, type LocalEffect, localEffect } from './local-action'
import { parseFrame } from './parse'
import type { A2uiNode, A2uiNodeType, A2uiSurface, ButtonNode, DataModel, DiffLine, Dyn, NodeOf, PushChoiceNode } from './types'

/** One write into the surface's data model, as the view sends it back. `kind` says how to read `value`. */
export type ModelEdit = { path: string; kind: 'string' | 'number' | 'boolean' | 'json'; value: string }

export type EffectView = { type: LocalEffect['type']; documentId: string; postingId: string; text: string; name: string; lines: DiffLine[] }

/**
 * What one press does, decided here so the view only routes it.
 * select: apply `edits` now. answer: POST the body, then apply `edits` on a 2xx. local: hand `effect` to the chat.
 */
export type PressView = { kind: 'answer' | 'select' | 'local' | 'ignore'; optionId: string; optionIds: string[]; edits: ModelEdit[]; effect: EffectView }

export type LayoutView = { direction: 'row' | 'column'; justify: string; align: string; gap: number; scroll: boolean }
/** How a container frames its children: the basic catalog's SwiftUI layout and styles, as tokens. */
export type BoxView = {
  direction: 'row' | 'column'
  justify: string
  align: string
  gap: number
  padX: number
  padY: number
  fill: string
  border: number
  radius: number
  ink: string
  scroll: boolean
  button: boolean
  press: PressView
}
export type TextView = { text: string; style: 'heading' | 'body' | 'caption' }
export type MediaView = { url: string; description: string; fit: string; variant: string; poster: string; symbol: string }
export type ButtonView = { variant: 'default' | 'primary' | 'borderless'; press: PressView }
export type FieldView = { label: string; value: string; placeholder: string; type: string; multiline: boolean; min: string; max: string; path: string }
export type CheckView = { label: string; value: boolean; path: string }
export type PickerOptionView = { label: string; value: string; on: boolean; press: PressView }
export type PickerView = { label: string; multiple: boolean; chips: boolean; options: PickerOptionView[] }
export type SliderView = { label: string; min: number; max: number; value: number; step: number; path: string }
export type OptionView = {
  id: string
  label: string
  desc: string
  recommended: boolean
  change: boolean
  on: boolean
  dim: boolean
  primary: boolean
  press: PressView
  changePress: PressView
}
export type QuestionView = { id: string; title: string; detail: string; options: OptionView[] }
export type FooterButtonView = { label: string; enabled: boolean; press: PressView }
export type ChoiceView = {
  form: 'list' | 'buttons'
  open: boolean
  live: boolean
  questions: QuestionView[]
  buttons: OptionView[]
  secondary: FooterButtonView[]
  submit: FooterButtonView[]
}
export type TodoItemView = { text: string; state: 'done' | 'running' | 'waiting'; n: number }
export type DiffLineView = { sign: string; mark: string; text: string }
export type DiffView = { caption: string; title: string; lines: DiffLineView[]; review: PressView[] }
export type PlanView = { caption: string; title: string; rows: { tag: string; tone: string; label: string; note: string }[]; keywords: string[] }
export type BarView = { label: string; percent: number; number: string }
export type FitView = {
  score: string
  sentence: string
  summary: string
  locked: boolean
  bars: BarView[]
  rounds: string[]
  missing: string
  upgrade: PressView
}
export type DocumentActionView = { label: string; primary: boolean; press: PressView }
export type DocumentView = {
  status: string
  title: string
  lines: string[]
  name: string
  meta: string
  open: PressView[]
  share: PressView[]
  actions: DocumentActionView[]
}
export type JobView = { company: string; title: string; meta: string; imageUrl: string; initial: string; bookmarked: boolean; press: PressView }
export type UnsupportedView = { component: string; reason: string }

/** A node of the flattened tree. Only the payload list its `type` names holds an entry; children are ids into `SurfaceView.nodes`. */
export type NodeView = {
  id: string
  type: A2uiNodeType
  children: string[]
  grow: boolean
  layout: LayoutView[]
  box: BoxView[]
  text: TextView[]
  media: MediaView[]
  tabs: string[]
  button: ButtonView[]
  field: FieldView[]
  check: CheckView[]
  picker: PickerView[]
  slider: SliderView[]
  choice: ChoiceView[]
  todo: TodoItemView[]
  diff: DiffView[]
  plan: PlanView[]
  fit: FitView[]
  document: DocumentView[]
  job: JobView[]
  unsupported: UnsupportedView[]
}

export type SurfaceView = { ok: boolean; reason: string; surfaceId: string; kind: string; root: string; nodes: NodeView[] }

export type ViewContext = { surface: A2uiSurface; model: DataModel; interactive: boolean; local: LocalContext }

const NO_EFFECT: EffectView = { type: 'none', documentId: '', postingId: '', text: '', name: '', lines: [] }

export const IGNORE_PRESS: PressView = { kind: 'ignore', optionId: '', optionIds: [], edits: [], effect: NO_EFFECT }

const EMPTY: Omit<NodeView, 'id' | 'type' | 'children' | 'grow'> = {
  layout: [],
  box: [],
  text: [],
  media: [],
  tabs: [],
  button: [],
  field: [],
  check: [],
  picker: [],
  slider: [],
  choice: [],
  todo: [],
  diff: [],
  plan: [],
  fit: [],
  document: [],
  job: [],
  unsupported: [],
}

const json = (path: string, value: unknown): ModelEdit => ({ path, kind: 'json', value: JSON.stringify(value) })

const readEdit = (edit: ModelEdit): { ok: true; value: unknown } | { ok: false } => {
  switch (edit.kind) {
    case 'string':
      return { ok: true, value: edit.value }
    case 'boolean':
      return { ok: true, value: edit.value === 'true' }
    case 'number': {
      const n = Number(edit.value)
      return Number.isFinite(n) ? { ok: true, value: n } : { ok: false }
    }
    case 'json':
      try {
        return { ok: true, value: JSON.parse(edit.value) }
      } catch {
        return { ok: false }
      }
  }
}

/** Replays the view's writes over the server's model, in order. A write the view could not have meant (no path, bad value) is skipped. */
export const applyEdits = (model: DataModel, edits: readonly ModelEdit[]): DataModel =>
  edits.reduce((m, edit) => {
    const read = readEdit(edit)
    return edit.path.startsWith('/') && read.ok ? writePointer(m, edit.path, read.value) : m
  }, model)

/** A literal input prop has no path of its own: its edits go under the node's local path and are read back from there. */
const inputPath = (value: Dyn<unknown> | undefined, id: string) => pathOf(value, `${A2UI_LOCAL_PATH}/${id}`)

const inputValue = <T>(value: Dyn<T> | undefined, id: string, model: DataModel): unknown =>
  isBinding(value) ? readPointer(model, value['@path']) : (readPointer(model, inputPath(value, id)) ?? value)

const effectView = (effect: LocalEffect): EffectView => ({
  ...NO_EFFECT,
  type: effect.type,
  ...('documentId' in effect ? { documentId: effect.documentId } : {}),
  ...('postingId' in effect ? { postingId: effect.postingId } : {}),
  ...('text' in effect ? { text: effect.text } : {}),
  ...('label' in effect ? { text: effect.label } : {}),
  ...('name' in effect && effect.name ? { name: effect.name } : {}),
  ...('lines' in effect ? { lines: effect.lines } : {}),
})

const localPress = (ctx: ViewContext, action: A2uiLocalAction): PressView => {
  const effect = localEffect(ctx.surface, action, ctx.local)
  return effect.type === 'none' ? IGNORE_PRESS : { ...IGNORE_PRESS, kind: 'local', effect: effectView(effect) }
}

/** The edits that close the surface's PushChoice once the server took `body`, as answeredModel writes them. */
const settleEdits = (choice: PushChoiceNode | undefined, model: DataModel, body: A2uiAnswerContext): ModelEdit[] => {
  if (!choice) return []
  const settled = answeredModel(choice, model, body)
  return [json(pathOf(choice.open, '/open'), false), json(pathOf(choice.picked, '/picked'), readPointer(settled, pathOf(choice.picked, '/picked')))]
}

const answerPress = (choice: PushChoiceNode | undefined, model: DataModel, body: A2uiAnswerContext): PressView => ({
  ...IGNORE_PRESS,
  kind: 'answer',
  optionId: body.optionId,
  optionIds: body.optionIds ?? [],
  edits: settleEdits(choice, model, body),
})

const choicePress = (ctx: ViewContext, choice: PushChoiceNode, input: Parameters<typeof respond>[3]): PressView => {
  const outcome = respond(choice, ctx.model, ctx.interactive, input)
  switch (outcome.type) {
    case 'answer':
      return answerPress(choice, ctx.model, outcome.body)
    case 'select': {
      const path = selectionPath(choice)
      return { ...IGNORE_PRESS, kind: 'select', edits: [json(path, readPointer(outcome.model, path))] }
    }
    case 'ignore':
      return IGNORE_PRESS
  }
}

const LOCAL_NAMES = ['open_review', 'share', 'result_action', 'open_plan', 'change', 'open_posting'] as const

const stringIn = (context: Record<string, unknown>, key: string) => (typeof context[key] === 'string' ? (context[key] as string) : undefined)

/** A basic Button's event, its context resolved against the model, as the action a Push component would send. */
const toLocalAction = (name: string, context: Record<string, unknown>): A2uiLocalAction | undefined => {
  const documentId = stringIn(context, 'documentId')
  const id = A2UI_RESULT_ACTION_IDS.find((known) => known === context.id)
  const optionId = stringIn(context, 'optionId')
  const postingId = stringIn(context, 'postingId')
  switch (name) {
    case 'open_review':
    case 'share':
      return documentId ? { name, documentId } : undefined
    case 'result_action':
      return id ? { name, id } : undefined
    case 'open_plan':
      return { name }
    case 'change':
      return optionId ? { name, optionId } : undefined
    case 'open_posting':
      return postingId ? { name, postingId } : undefined
    default:
      return undefined
  }
}

const buttonPress = (ctx: ViewContext, node: ButtonNode): PressView => {
  const context = Object.fromEntries(Object.entries(node.action.context).map(([key, value]) => [key, resolve(value, ctx.model)]))
  const { name } = node.action
  if (name === 'answer') {
    const optionId = stringIn(context, 'optionId')
    const optionIds = Array.isArray(context.optionIds) ? context.optionIds.filter((id): id is string => typeof id === 'string') : undefined
    if (!ctx.interactive || !optionId) return IGNORE_PRESS
    return answerPress(findChoice(ctx.surface), ctx.model, optionIds?.length ? { optionId, optionIds } : { optionId })
  }
  const local = (LOCAL_NAMES as readonly string[]).includes(name) ? toLocalAction(name, context) : undefined
  return local ? localPress(ctx, local) : IGNORE_PRESS
}

const CSS_JUSTIFY: Record<string, string> = {
  start: 'flex-start',
  center: 'center',
  end: 'flex-end',
  spaceBetween: 'space-between',
  spaceAround: 'space-around',
  spaceEvenly: 'space-evenly',
  stretch: 'flex-start',
}

const CSS_ALIGN: Record<string, string> = { start: 'flex-start', center: 'center', end: 'flex-end', stretch: 'stretch' }

const DISTRIBUTED = ['spaceBetween', 'spaceAround', 'spaceEvenly']

const layout = (direction: LayoutView['direction'], justify = 'start', align = 'stretch'): LayoutView => ({
  direction,
  justify: CSS_JUSTIFY[justify] ?? 'flex-start',
  align: CSS_ALIGN[align] ?? 'stretch',
  gap: DISTRIBUTED.includes(justify) ? 0 : 8,
  scroll: false,
})

const str = (value: Dyn<string> | undefined, model: DataModel) => resolveString(value, model) ?? ''

const media = (fields: Partial<MediaView>): MediaView => ({ url: '', description: '', fit: '', variant: '', poster: '', symbol: '', ...fields })

const FIELD_TYPE: Record<string, string> = { longText: 'text', shortText: 'text', number: 'number', obscured: 'password' }

const dateType = (date: boolean, time: boolean) => (date && time ? 'datetime-local' : time ? 'time' : 'date')

const optionView = (ctx: ViewContext, choice: PushChoiceNode, questionId: string, c: PushChoiceNode['questions'][number]['choices'][number]) => {
  const state = choiceState(choice, ctx.model)
  const on = state.open ? (state.selected[questionId] ?? []).includes(c.id) : state.picked.includes(c.id)
  return {
    id: c.id,
    label: c.label,
    desc: c.desc ?? '',
    recommended: c.recommended,
    change: c.change,
    on,
    dim: !state.open && !on,
    primary: false,
    press: choicePress(ctx, choice, { type: 'tap', questionId, optionId: c.id }),
    changePress: c.change && state.open && ctx.interactive ? localPress(ctx, { name: 'change', optionId: c.id }) : IGNORE_PRESS,
  }
}

const choiceView = (ctx: ViewContext, choice: PushChoiceNode): ChoiceView => {
  const state = choiceState(choice, ctx.model)
  const live = state.open && ctx.interactive
  const last = choice.questions.at(-1)
  const [first] = choice.questions
  const buttons =
    choice.form === 'buttons' && first
      ? first.choices.slice(0, 2).map((c, i) => {
          const option = optionView(ctx, choice, first.id, c)
          return { ...option, primary: i === 1, dim: !state.open && !state.picked.includes(c.id) }
        })
      : []
  const showSubmit = choice.submit !== undefined || last?.multiple === true
  return {
    form: choice.form,
    open: state.open,
    live,
    questions: choice.questions.map((q) => ({
      id: q.id,
      title: q.title ?? '',
      detail: q.detail ?? '',
      options: q.choices.map((c) => optionView(ctx, choice, q.id, c)),
    })),
    buttons,
    secondary: choice.secondary ? [{ label: choice.secondary.label, enabled: live, press: choicePress(ctx, choice, { type: 'secondary' }) }] : [],
    submit: showSubmit
      ? [
          {
            label: submitLabel(choice, state.selected),
            enabled: live && canSubmit(choice, state.selected),
            press: choicePress(ctx, choice, { type: 'submit' }),
          },
        ]
      : [],
  }
}

const bar = (label: string, score: number, numbers: boolean): BarView => ({
  label,
  percent: Math.min(Math.max(score / 10, 0), 1) * 100,
  number: numbers ? score.toFixed(1) : '',
})

type Payload = Omit<NodeView, 'id' | 'type' | 'children' | 'grow'>
type PayloadOf<T extends A2uiNodeType> = (node: NodeOf<T>, ctx: ViewContext) => Partial<Payload>

/** One entry per node type: the payload the view draws it from. */
const PAYLOADS: { [T in A2uiNodeType]: PayloadOf<T> } = {
  Text: (n, ctx) => ({ text: [{ text: str(n.text, ctx.model), style: n.style }] }),
  Image: (n, ctx) => ({
    media: [media({ url: str(n.url, ctx.model), description: str(n.description, ctx.model), fit: n.fit ?? 'cover', variant: n.variant ?? '' })],
  }),
  Icon: (n, ctx) => {
    const name = str(n.name, ctx.model)
    return { media: [media({ description: name, symbol: `symbol:sf/${A2UI_ICON_SYMBOLS[name] ?? (name || A2UI_UNKNOWN_ICON)}` })] }
  },
  Video: (n, ctx) => ({ media: [media({ url: str(n.url, ctx.model), poster: str(n.posterUrl, ctx.model) })] }),
  AudioPlayer: (n, ctx) => ({ media: [media({ url: str(n.url, ctx.model), description: str(n.description, ctx.model) })] }),
  Row: (n) => ({ layout: [layout('row', n.justify, n.align)] }),
  Column: (n) => ({ layout: [layout('column', n.justify, n.align)] }),
  List: (n) => ({
    layout: [{ ...layout(n.direction === 'horizontal' ? 'row' : 'column', 'start', n.align), gap: n.direction === 'horizontal' ? 12 : 8, scroll: true }],
  }),
  Card: () => ({}),
  Tabs: (n, ctx) => ({ tabs: n.tabs.map((t) => str(t.title, ctx.model)) }),
  Modal: () => ({}),
  Divider: (n) => ({ layout: [layout(n.axis === 'vertical' ? 'column' : 'row')] }),
  Button: (n, ctx) => ({ button: [{ variant: n.variant, press: buttonPress(ctx, n) }] }),
  TextField: (n, ctx) => {
    const value = inputValue(n.value, n.id, ctx.model)
    return {
      field: [
        {
          label: str(n.label, ctx.model),
          value: typeof value === 'string' ? value : '',
          placeholder: str(n.placeholder, ctx.model),
          type: FIELD_TYPE[n.variant] ?? 'text',
          multiline: n.variant === 'longText',
          min: '',
          max: '',
          path: inputPath(n.value, n.id),
        },
      ],
    }
  },
  CheckBox: (n, ctx) => ({ check: [{ label: str(n.label, ctx.model), value: inputValue(n.value, n.id, ctx.model) === true, path: inputPath(n.value, n.id) }] }),
  ChoicePicker: (n, ctx) => {
    const path = inputPath(n.value, n.id)
    const current = inputValue(n.value, n.id, ctx.model)
    const picked = Array.isArray(current) ? current.filter((v): v is string => typeof v === 'string') : []
    const multiple = n.variant === 'multipleSelection'
    return {
      picker: [
        {
          label: str(n.label, ctx.model),
          multiple,
          chips: n.displayStyle === 'chips',
          options: n.options.map((o) => {
            const on = picked.includes(o.value)
            const next = multiple ? (on ? picked.filter((v) => v !== o.value) : [...picked, o.value]) : [o.value]
            return { label: str(o.label, ctx.model), value: o.value, on, press: { ...IGNORE_PRESS, kind: 'select', edits: [json(path, next)] } }
          }),
        },
      ],
    }
  },
  Slider: (n, ctx) => {
    const value = inputValue(n.value, n.id, ctx.model)
    return {
      slider: [
        {
          label: str(n.label, ctx.model),
          min: n.min,
          max: n.max,
          value: typeof value === 'number' ? value : n.min,
          step: n.steps && n.steps > 0 ? (n.max - n.min) / n.steps : 1,
          path: inputPath(n.value, n.id),
        },
      ],
    }
  },
  DateTimeInput: (n, ctx) => {
    const value = inputValue(n.value, n.id, ctx.model)
    return {
      field: [
        {
          label: str(n.label, ctx.model),
          value: typeof value === 'string' ? value : '',
          placeholder: '',
          type: dateType(n.enableDate, n.enableTime),
          multiline: false,
          min: str(n.min, ctx.model),
          max: str(n.max, ctx.model),
          path: inputPath(n.value, n.id),
        },
      ],
    }
  },
  PushChoice: (n, ctx) => ({ choice: [choiceView(ctx, n)] }),
  PushTodo: (n, ctx) => ({ todo: resolveTodoItems(n.items, ctx.model).map((item, i) => ({ ...item, n: i + 1 })) }),
  PushDiff: (n, ctx) => ({
    diff: [
      {
        caption: n.caption ?? '',
        title: n.title,
        lines: n.lines.map((l) => ({ sign: l.sign, mark: l.sign === '-' ? A2UI_MINUS_SIGN : l.sign, text: l.text })),
        review: n.documentId ? [localPress(ctx, { name: 'open_review', documentId: n.documentId })] : [],
      },
    ],
  }),
  PushPlan: (n) => ({ plan: [{ caption: n.caption ?? '', title: n.title, rows: n.rows, keywords: n.keywords }] }),
  PushFit: (n, ctx) => ({
    fit: [
      {
        score: n.score,
        sentence: n.sentence,
        summary: n.summary ?? '',
        locked: n.locked,
        bars: n.locked ? A2UI_FIT_EXAMPLES.map(([label, score]) => bar(label, score, false)) : n.items.map((i) => bar(i.label, i.score, true)),
        rounds: n.rounds,
        missing: n.missing.length ? [A2UI_MISSING_PREFIX, ...n.missing].join(' · ') : '',
        upgrade: n.locked ? localPress(ctx, { name: 'open_plan' }) : IGNORE_PRESS,
      },
    ],
  }),
  PushDocument: (n, ctx) => ({
    document: [
      {
        status: n.status,
        title: n.title,
        lines: n.lines,
        name: n.name,
        meta: n.meta ?? '',
        open: n.documentId ? [localPress(ctx, { name: 'open_review', documentId: n.documentId })] : [],
        share: n.share && n.documentId ? [localPress(ctx, { name: 'share', documentId: n.documentId })] : [],
        actions:
          n.status === 'writing'
            ? []
            : n.actions.map((a, i) => ({ label: a.label, primary: i === 0, press: localPress(ctx, { name: 'result_action', id: a.id }) })),
      },
    ],
  }),
  PushJobCard: (n, ctx) => ({
    job: [
      {
        company: n.company,
        title: n.title,
        meta: n.meta ?? '',
        imageUrl: n.imageUrl ?? '',
        initial: n.company.slice(0, 1),
        bookmarked: resolveBoolean(n.bookmarked, ctx.model) === true,
        press: localPress(ctx, { name: 'open_posting', postingId: n.postingId }),
      },
    ],
  }),
  Unsupported: (n) => ({ unsupported: [{ component: n.component, reason: n.reason }] }),
}

export const childrenOf = (node: A2uiNode): A2uiNode[] => {
  switch (node.type) {
    case 'Row':
    case 'Column':
    case 'List':
      return node.children
    case 'Card':
    case 'Button':
      return [node.child]
    case 'Tabs':
      return node.tabs.map((t) => t.child)
    case 'Modal':
      return [node.trigger, node.content]
    default:
      return []
  }
}

const isContainer = (node: A2uiNode) => (A2UI_CONTAINER_TYPES as readonly string[]).includes(node.type)

const tooDeep = (node: A2uiNode): A2uiNode => ({ id: node.id, type: 'Unsupported', component: node.type, reason: `nested deeper than ${A2UI_MAX_DEPTH}` })

const PLAIN_BOX: BoxView = {
  direction: 'column',
  justify: 'flex-start',
  align: 'stretch',
  gap: 8,
  padX: 0,
  padY: 0,
  fill: 'transparent',
  border: 0,
  radius: 0,
  ink: 'push.t1',
  scroll: false,
  button: false,
  press: IGNORE_PRESS,
}

const BUTTON_LOOK: Record<ButtonNode['variant'], Partial<BoxView>> = {
  default: { padX: 16, padY: 10, fill: 'push.fill', border: 1, ink: 'push.t1' },
  primary: { padX: 16, padY: 10, fill: 'push.ac', ink: 'push.onFill' },
  borderless: { ink: 'push.acText' },
}

const boxOf = (node: A2uiNode, payload: Partial<Payload>): BoxView | undefined => {
  const [lay] = payload.layout ?? []
  switch (node.type) {
    case 'Row':
    case 'Column':
      return lay && { ...PLAIN_BOX, direction: lay.direction, justify: lay.justify, align: lay.align, gap: lay.gap }
    case 'List':
      return (
        lay && {
          ...PLAIN_BOX,
          direction: lay.direction,
          align: lay.align,
          gap: lay.gap,
          scroll: true,
          ...(lay.direction === 'row' ? { padX: 4 } : { padY: 4 }),
        }
      )
    case 'Card':
      return { ...PLAIN_BOX, padX: 16, padY: 16, fill: 'push.fill', border: 1, radius: 12 }
    case 'Button': {
      const [b] = payload.button ?? []
      return b && { ...PLAIN_BOX, direction: 'row', justify: 'center', align: 'center', radius: 8, button: true, press: b.press, ...BUTTON_LOOK[b.variant] }
    }
    case 'Tabs':
      return { ...PLAIN_BOX, gap: 12 }
    case 'Modal':
      return PLAIN_BOX
    default:
      return undefined
  }
}

const nodeView = (node: A2uiNode, ctx: ViewContext): NodeView => {
  const payload = (PAYLOADS[node.type] as PayloadOf<A2uiNodeType>)(node, ctx)
  const box = boxOf(node, payload)
  return {
    id: node.id,
    type: node.type,
    children: childrenOf(node).map((c) => c.id),
    grow: node.weight !== undefined,
    ...EMPTY,
    ...payload,
    box: box ? [box] : [],
  }
}

/**
 * The tree as a list, root first: Contract has no recursive shapes or components, so the view draws a fixed number of
 * levels and finds children by id. A container at the last level is drawn as Unsupported. A node reached twice is kept once.
 */
export const flatten = (ctx: ViewContext): NodeView[] => {
  const seen = new Set<string>()
  const out: NodeView[] = []
  const visit = (node: A2uiNode, depth: number) => {
    if (seen.has(node.id)) return
    seen.add(node.id)
    const drawn = depth >= A2UI_MAX_DEPTH && isContainer(node) ? tooDeep(node) : node
    out.push(nodeView(drawn, ctx))
    for (const child of childrenOf(drawn)) visit(child, depth + 1)
  }
  visit(ctx.surface.root, 1)
  return out
}

/** A chat surface item as the chat keeps it: its id, its card kind and its messages as JSON. */
export type CardInput = { surfaceId: string; kind: string; messages: string }

export type ViewInput = CardInput & { edits: readonly ModelEdit[]; interactive: boolean; busy: boolean; newestResult: string }

const failed = (reason: string): SurfaceView => ({ ok: false, reason, surfaceId: '', kind: '', root: '', nodes: [] })

export const surfaceOf = ({ surfaceId, kind, messages }: CardInput) => {
  let parsed: unknown
  try {
    parsed = JSON.parse(messages)
  } catch {
    return { ok: false as const, reason: 'messages are not JSON' }
  }
  return parseFrame({ type: 'a2ui', kind, surfaceId, messages: parsed } as Parameters<typeof parseFrame>[0])
}

/** The surface the chat holds, with the view's own writes on top, as the Contract renderer draws it. */
export const surfaceView = (input: ViewInput): SurfaceView => {
  const parsed = surfaceOf(input)
  if (!parsed.ok) return failed(parsed.reason)
  const { surface } = parsed
  const ctx: ViewContext = {
    surface,
    model: applyEdits(surface.model, input.edits),
    interactive: input.interactive,
    local: { busy: input.busy, newestResultSurfaceId: input.newestResult || null },
  }
  return { ok: true, reason: '', surfaceId: surface.surfaceId, kind: surface.kind, root: surface.root.id, nodes: flatten(ctx) }
}
