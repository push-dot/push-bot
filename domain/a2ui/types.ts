import type { A2UI_CARD_KINDS, A2UI_RESULT_ACTION_IDS, A2UI_VERSIONS } from './constants'

export type A2uiVersion = (typeof A2UI_VERSIONS)[number]

export type A2uiCardKind = (typeof A2UI_CARD_KINDS)[number]

export type A2uiResultActionId = (typeof A2UI_RESULT_ACTION_IDS)[number]

export type DataModel = Readonly<Record<string, unknown>>

export type Binding = { readonly '@path': string }

export type Dyn<T> = T | Binding

type Base<T extends string> = { id: string; type: T; weight?: number }

export type Justify = 'start' | 'center' | 'end' | 'spaceBetween' | 'spaceAround' | 'spaceEvenly' | 'stretch'

export type Align = 'start' | 'center' | 'end' | 'stretch'

export type TextNode = Base<'Text'> & { text: Dyn<string>; style: 'heading' | 'body' | 'caption' }
export type ImageNode = Base<'Image'> & {
  url: Dyn<string>
  description?: Dyn<string>
  fit?: 'contain' | 'cover' | 'fill' | 'none' | 'scaleDown'
  variant?: 'icon' | 'avatar' | 'smallFeature' | 'mediumFeature' | 'largeFeature' | 'header'
}
export type IconNode = Base<'Icon'> & { name: Dyn<string> }
export type VideoNode = Base<'Video'> & { url: Dyn<string>; posterUrl?: Dyn<string> }
export type AudioPlayerNode = Base<'AudioPlayer'> & { url: Dyn<string>; description?: Dyn<string> }
export type RowNode = Base<'Row'> & { children: A2uiNode[]; justify?: Justify; align?: Align }
export type ColumnNode = Base<'Column'> & { children: A2uiNode[]; justify?: Justify; align?: Align }
export type ListNode = Base<'List'> & { children: A2uiNode[]; direction: 'vertical' | 'horizontal'; align?: Align }
export type CardNode = Base<'Card'> & { child: A2uiNode }
export type TabsNode = Base<'Tabs'> & { tabs: { title: Dyn<string>; child: A2uiNode }[] }
export type ModalNode = Base<'Modal'> & { trigger: A2uiNode; content: A2uiNode }
export type DividerNode = Base<'Divider'> & { axis: 'horizontal' | 'vertical' }
export type ButtonAction = { name: string; context: Record<string, Dyn<unknown>> }
export type ButtonNode = Base<'Button'> & { child: A2uiNode; variant: 'default' | 'primary' | 'borderless'; action: ButtonAction }
export type TextFieldNode = Base<'TextField'> & {
  label: Dyn<string>
  value?: Dyn<string>
  placeholder?: Dyn<string>
  variant: 'longText' | 'number' | 'shortText' | 'obscured'
}
export type CheckBoxNode = Base<'CheckBox'> & { label: Dyn<string>; value: Dyn<boolean> }
export type ChoicePickerNode = Base<'ChoicePicker'> & {
  label?: Dyn<string>
  variant: 'multipleSelection' | 'mutuallyExclusive'
  options: { label: Dyn<string>; value: string }[]
  value: Dyn<string[]>
  displayStyle: 'checkbox' | 'chips'
  filterable: boolean
}
export type SliderNode = Base<'Slider'> & { label?: Dyn<string>; min: number; max: number; value: Dyn<number>; steps?: number }
export type DateTimeInputNode = Base<'DateTimeInput'> & {
  value: Dyn<string>
  enableDate: boolean
  enableTime: boolean
  min?: Dyn<string>
  max?: Dyn<string>
  label?: Dyn<string>
}

export type ChoiceOption = { id: string; label: string; desc?: string; recommended: boolean; change: boolean }
export type ChoiceQuestion = { id: string; title?: string; detail?: string; multiple: boolean; answerable: boolean; choices: ChoiceOption[] }
export type Selection = Readonly<Record<string, readonly string[]>>
export type PushChoiceNode = Base<'PushChoice'> & {
  form: 'list' | 'buttons'
  questions: ChoiceQuestion[]
  answer: 'pick' | 'submit'
  submit?: { label: string; labels: Readonly<Record<string, string>> }
  secondary?: { id: string; label: string }
  open: Dyn<boolean>
  picked: Dyn<string[]>
  selected?: Dyn<Selection>
}
export type TodoItem = { text: string; state: 'done' | 'running' | 'waiting' }
export type PushTodoNode = Base<'PushTodo'> & { items: Dyn<TodoItem[]> }
export type DiffLine = { sign: '+' | '-' | ''; text: string }
export type PushDiffNode = Base<'PushDiff'> & { caption?: string; title: string; lines: DiffLine[]; documentId?: string }
export type PlanRow = { tag: string; tone: 'accent' | 'green' | 'orange'; label: string; note: string }
export type PushPlanNode = Base<'PushPlan'> & { caption?: string; title: string; rows: PlanRow[]; keywords: string[] }
export type PushFitNode = Base<'PushFit'> & {
  score: string
  sentence: string
  summary?: string
  items: { label: string; score: number }[]
  missing: string[]
  rounds: string[]
  locked: boolean
}
export type DocumentAction = { id: A2uiResultActionId; label: string }
export type PushDocumentNode = Base<'PushDocument'> & {
  status: 'done' | 'writing' | 'failed'
  title: string
  name: string
  meta?: string
  lines: string[]
  documentId?: string
  share: boolean
  actions: DocumentAction[]
}
export type PushJobCardNode = Base<'PushJobCard'> & {
  postingId: string
  company: string
  title: string
  meta?: string
  imageUrl?: string
  bookmarked: Dyn<boolean>
}
export type UnsupportedNode = Base<'Unsupported'> & { component: string; reason: string }

export type A2uiNode =
  | TextNode
  | ImageNode
  | IconNode
  | VideoNode
  | AudioPlayerNode
  | RowNode
  | ColumnNode
  | ListNode
  | CardNode
  | TabsNode
  | ModalNode
  | DividerNode
  | ButtonNode
  | TextFieldNode
  | CheckBoxNode
  | ChoicePickerNode
  | SliderNode
  | DateTimeInputNode
  | PushChoiceNode
  | PushTodoNode
  | PushDiffNode
  | PushPlanNode
  | PushFitNode
  | PushDocumentNode
  | PushJobCardNode
  | UnsupportedNode

export type A2uiNodeType = A2uiNode['type']

export type CatalogType = Exclude<A2uiNodeType, 'Unsupported'>

export type NodeOf<T extends A2uiNodeType> = Extract<A2uiNode, { type: T }>

export type A2uiSurface = { surfaceId: string; kind: A2uiCardKind; version: A2uiVersion; root: A2uiNode; model: DataModel }

export type ParseResult = { ok: true; surface: A2uiSurface } | { ok: false; reason: string }

export type AnswerBody = { optionId: string; optionIds?: string[] }
