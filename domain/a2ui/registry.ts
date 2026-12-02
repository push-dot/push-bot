import { A2UI_HEADING_TEXT_ID, A2UI_HEADING_VARIANT, A2UI_RESULT_ACTION_IDS } from './constants'
import { boolean, list, number, oneOf, optional, type Raw, type Read, raw, record, string, unknownValue, withDefault } from './read'
import type { A2uiNode, Align, CatalogType, DocumentAction, Dyn, Justify, NodeOf } from './types'

export type BuildContext = {
  dyn: <T>(literal: Read<T>) => Read<Dyn<T>>
  child: Read<A2uiNode>
  children: Read<A2uiNode[]>
}

type Props<T extends CatalogType> = Omit<NodeOf<T>, 'id' | 'type' | 'weight'>

export type ComponentParser<T extends CatalogType> = (props: Raw, ctx: BuildContext, id: string) => Props<T>

const JUSTIFY = ['start', 'center', 'end', 'spaceBetween', 'spaceAround', 'spaceEvenly', 'stretch'] as const satisfies readonly Justify[]
const ALIGN = ['start', 'center', 'end', 'stretch'] as const satisfies readonly Align[]

const optString = optional(string)
const strings = list(string)
const flag = withDefault(boolean, false)

const textStyle = (variant: string | undefined, id: string) => {
  if (variant === 'caption') return 'caption'
  if ((variant !== undefined && A2UI_HEADING_VARIANT.test(variant)) || id === A2UI_HEADING_TEXT_ID) return 'heading'
  return 'body'
}

const choiceOption = (value: unknown, at: string) => {
  const o = raw(value, at)
  return {
    id: string(o.id, `${at}.id`),
    label: string(o.label, `${at}.label`),
    desc: optString(o.desc, `${at}.desc`),
    recommended: flag(o.recommended, `${at}.recommended`),
    change: flag(o.change, `${at}.change`),
  }
}

const choiceQuestion = (value: unknown, at: string) => {
  const q = raw(value, at)
  return {
    id: string(q.id, `${at}.id`),
    title: optString(q.title, `${at}.title`),
    detail: optString(q.detail, `${at}.detail`),
    multiple: flag(q.multiple, `${at}.multiple`),
    answerable: withDefault(boolean, true)(q.answerable, `${at}.answerable`),
    choices: list(choiceOption)(q.choices, `${at}.choices`),
  }
}

const diffLine = (value: unknown, at: string) => {
  const l = raw(value, at)
  return { sign: withDefault(oneOf(['+', '-', ''] as const), '')(l.sign, `${at}.sign`), text: withDefault(string, '')(l.text, `${at}.text`) }
}

const planRow = (value: unknown, at: string) => {
  const r = raw(value, at)
  return {
    tag: string(r.tag, `${at}.tag`),
    tone: oneOf(['accent', 'green', 'orange'] as const)(r.tone, `${at}.tone`),
    label: string(r.label, `${at}.label`),
    note: withDefault(string, '')(r.note, `${at}.note`),
  }
}

const fitItem = (value: unknown, at: string) => {
  const i = raw(value, at)
  return { label: string(i.label, `${at}.label`), score: number(i.score, `${at}.score`) }
}

const todoItem = (value: unknown, at: string) => {
  const i = raw(value, at)
  return { text: string(i.text, `${at}.text`), state: oneOf(['done', 'running', 'waiting'] as const)(i.state, `${at}.state`) }
}

const documentActions = (value: unknown, at: string): DocumentAction[] =>
  list(raw)(value, at).flatMap((a, i) => {
    const id = A2UI_RESULT_ACTION_IDS.find((known) => known === a.id)
    return id ? [{ id, label: string(a.label, `${at}[${i}].label`) }] : []
  })

const buttonAction = (value: unknown, at: string, ctx: BuildContext) => {
  const event = raw(raw(value, at).event, `${at}.event`)
  return {
    name: string(event.name, `${at}.event.name`),
    context: record(ctx.dyn(unknownValue))(withDefault(raw, {})(event.context, `${at}.event.context`), `${at}.event.context`),
  }
}

const layout = (p: Raw, ctx: BuildContext) => ({
  children: ctx.children(p.children, 'children'),
  justify: optional(oneOf(JUSTIFY))(p.justify, 'justify'),
  align: optional(oneOf(ALIGN))(p.align, 'align'),
})

export const COMPONENT_REGISTRY: { [T in CatalogType]: ComponentParser<T> } = {
  Text: (p, ctx, id) => ({ text: ctx.dyn(string)(p.text, 'text'), style: textStyle(optString(p.variant, 'variant'), id) }),
  Image: (p, ctx) => ({
    url: ctx.dyn(string)(p.url, 'url'),
    description: optional(ctx.dyn(string))(p.description, 'description'),
    fit: optional(oneOf(['contain', 'cover', 'fill', 'none', 'scaleDown'] as const))(p.fit, 'fit'),
    variant: optional(oneOf(['icon', 'avatar', 'smallFeature', 'mediumFeature', 'largeFeature', 'header'] as const))(p.variant, 'variant'),
  }),
  Icon: (p, ctx) => ({ name: ctx.dyn(string)(p.name, 'name') }),
  Video: (p, ctx) => ({ url: ctx.dyn(string)(p.url, 'url'), posterUrl: optional(ctx.dyn(string))(p.posterUrl, 'posterUrl') }),
  AudioPlayer: (p, ctx) => ({ url: ctx.dyn(string)(p.url, 'url'), description: optional(ctx.dyn(string))(p.description, 'description') }),
  Row: layout,
  Column: layout,
  List: (p, ctx) => ({
    children: ctx.children(p.children, 'children'),
    direction: withDefault(oneOf(['vertical', 'horizontal'] as const), 'vertical')(p.direction, 'direction'),
    align: optional(oneOf(ALIGN))(p.align, 'align'),
  }),
  Card: (p, ctx) => ({ child: ctx.child(p.child, 'child') }),
  Tabs: (p, ctx) => ({
    tabs: list((v, at) => {
      const tab = raw(v, at)
      return { title: ctx.dyn(string)(tab.title, `${at}.title`), child: ctx.child(tab.child, `${at}.child`) }
    })(p.tabs, 'tabs'),
  }),
  Modal: (p, ctx) => ({ trigger: ctx.child(p.trigger, 'trigger'), content: ctx.child(p.content, 'content') }),
  Divider: (p) => ({ axis: withDefault(oneOf(['horizontal', 'vertical'] as const), 'horizontal')(p.axis, 'axis') }),
  Button: (p, ctx) => ({
    child: ctx.child(p.child, 'child'),
    variant: withDefault(oneOf(['default', 'primary', 'borderless'] as const), 'default')(p.variant, 'variant'),
    action: buttonAction(p.action, 'action', ctx),
  }),
  TextField: (p, ctx) => ({
    label: ctx.dyn(string)(p.label, 'label'),
    value: optional(ctx.dyn(string))(p.value, 'value'),
    placeholder: optional(ctx.dyn(string))(p.placeholder, 'placeholder'),
    variant: withDefault(oneOf(['longText', 'number', 'shortText', 'obscured'] as const), 'shortText')(p.variant, 'variant'),
  }),
  CheckBox: (p, ctx) => ({ label: ctx.dyn(string)(p.label, 'label'), value: ctx.dyn(boolean)(p.value, 'value') }),
  ChoicePicker: (p, ctx) => ({
    label: optional(ctx.dyn(string))(p.label, 'label'),
    variant: withDefault(oneOf(['multipleSelection', 'mutuallyExclusive'] as const), 'mutuallyExclusive')(p.variant, 'variant'),
    options: list((v, at) => {
      const o = raw(v, at)
      return { label: ctx.dyn(string)(o.label, `${at}.label`), value: string(o.value, `${at}.value`) }
    })(p.options, 'options'),
    value: ctx.dyn(strings)(p.value, 'value'),
    displayStyle: withDefault(oneOf(['checkbox', 'chips'] as const), 'checkbox')(p.displayStyle, 'displayStyle'),
    filterable: flag(p.filterable, 'filterable'),
  }),
  Slider: (p, ctx) => ({
    label: optional(ctx.dyn(string))(p.label, 'label'),
    min: withDefault(number, 0)(p.min, 'min'),
    max: number(p.max, 'max'),
    value: ctx.dyn(number)(p.value, 'value'),
    steps: optional(number)(p.steps, 'steps'),
  }),
  DateTimeInput: (p, ctx) => ({
    value: ctx.dyn(string)(p.value, 'value'),
    enableDate: flag(p.enableDate, 'enableDate'),
    enableTime: flag(p.enableTime, 'enableTime'),
    min: optional(ctx.dyn(string))(p.min, 'min'),
    max: optional(ctx.dyn(string))(p.max, 'max'),
    label: optional(ctx.dyn(string))(p.label, 'label'),
  }),
  PushChoice: (p, ctx) => ({
    form: withDefault(oneOf(['list', 'buttons'] as const), 'list')(p.form, 'form'),
    questions: list(choiceQuestion)(p.questions, 'questions'),
    answer: oneOf(['pick', 'submit'] as const)(p.answer, 'answer'),
    submit: optional((v, at) => {
      const s = raw(v, at)
      return { label: withDefault(string, '')(s.label, `${at}.label`), labels: withDefault(record(string), {})(s.labels, `${at}.labels`) }
    })(p.submit, 'submit'),
    secondary: optional((v, at) => {
      const s = raw(v, at)
      return { id: string(s.id, `${at}.id`), label: withDefault(string, '')(s.label, `${at}.label`) }
    })(p.secondary, 'secondary'),
    open: ctx.dyn(boolean)(p.open, 'open'),
    picked: ctx.dyn(strings)(p.picked, 'picked'),
    selected: optional(ctx.dyn(record(strings)))(p.selected, 'selected'),
  }),
  PushTodo: (p, ctx) => ({ items: ctx.dyn(list(todoItem))(p.items, 'items') }),
  PushDiff: (p) => ({
    caption: optString(p.caption, 'caption'),
    title: string(p.title, 'title'),
    lines: list(diffLine)(p.lines, 'lines'),
    documentId: optString(p.documentId, 'documentId'),
  }),
  PushPlan: (p) => ({
    caption: optString(p.caption, 'caption'),
    title: string(p.title, 'title'),
    rows: list(planRow)(p.rows, 'rows'),
    keywords: withDefault(strings, [])(p.keywords, 'keywords'),
  }),
  PushFit: (p) => ({
    score: string(p.score, 'score'),
    sentence: string(p.sentence, 'sentence'),
    summary: optString(p.summary, 'summary'),
    items: withDefault(list(fitItem), [])(p.items, 'items'),
    missing: withDefault(strings, [])(p.missing, 'missing'),
    rounds: withDefault(strings, [])(p.rounds, 'rounds'),
    locked: flag(p.locked, 'locked'),
  }),
  PushDocument: (p) => ({
    status: oneOf(['done', 'writing', 'failed'] as const)(p.status, 'status'),
    title: string(p.title, 'title'),
    name: string(p.name, 'name'),
    meta: optString(p.meta, 'meta'),
    lines: withDefault(strings, [])(p.lines, 'lines'),
    documentId: optString(p.documentId, 'documentId'),
    share: flag(p.share, 'share'),
    actions: withDefault(documentActions, [])(p.actions, 'actions'),
  }),
  PushJobCard: (p, ctx) => ({
    postingId: string(p.postingId, 'postingId'),
    company: string(p.company, 'company'),
    title: string(p.title, 'title'),
    meta: optString(p.meta, 'meta'),
    imageUrl: optString(p.imageUrl, 'imageUrl'),
    bookmarked: withDefault(ctx.dyn(boolean), false)(p.bookmarked, 'bookmarked'),
  }),
}

export const CATALOG_TYPES = Object.keys(COMPONENT_REGISTRY) as CatalogType[]

export const isCatalogType = (value: unknown): value is CatalogType => typeof value === 'string' && Object.hasOwn(COMPONENT_REGISTRY, value)
