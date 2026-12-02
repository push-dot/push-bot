import type { A2uiKind, A2uiResultActionId, A2uiVersion } from '../../data/api/contract/a2ui'

export const A2UI_VERSIONS = ['1.0', 'v0.9.1'] as const satisfies readonly A2uiVersion[]

export const A2UI_CARD_KINDS = ['approval', 'choice', 'plan', 'paper', 'todo', 'diff', 'fit', 'result'] as const satisfies readonly A2uiKind[]

export const A2UI_ANSWERABLE_KINDS = ['approval', 'choice'] as const satisfies readonly A2uiKind[]

export const A2UI_BINDING_KEY = { '1.0': '@path', 'v0.9.1': 'path' } as const

export const A2UI_ROOT_ID = 'root'

export const A2UI_MODEL_PATH = { open: '/open', picked: '/picked', selected: '/selected' } as const

export const A2UI_RESULT_ACTION_IDS = ['apply', 'convert', 'view', 'retry_save'] as const satisfies readonly A2uiResultActionId[]

export const A2UI_SUBMIT_OPTION_ID = 'submit'

export const A2UI_HEADING_VARIANT = /^h[1-5]$/

export const A2UI_APPLY_SUFFIX = '에 바로 지원하기'

export const A2UI_APPLY_TEXT = { to: '에 바로 지원해 줘', plain: '바로 지원해 줘' } as const

export const A2UI_SAVE_RETRY_TEXT = '내 서류에 저장해 줘'

export const A2UI_HEADING_TEXT_ID = 'title'
