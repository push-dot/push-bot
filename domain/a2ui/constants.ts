export const A2UI_VERSIONS = ['1.0', 'v0.9.1'] as const

export const A2UI_CARD_KINDS = ['approval', 'choice', 'plan', 'paper', 'todo', 'diff', 'fit', 'result'] as const

export const A2UI_ANSWERABLE_KINDS = ['approval', 'choice'] as const

export const A2UI_BINDING_KEY = { '1.0': '@path', 'v0.9.1': 'path' } as const

export const A2UI_ROOT_ID = 'root'

export const A2UI_MODEL_PATH = { open: '/open', picked: '/picked', selected: '/selected' } as const

export const A2UI_SUBMIT_OPTION_ID = 'submit'

export const A2UI_RESULT_ACTION_IDS = ['apply', 'convert', 'view', 'retry_save'] as const

export const A2UI_APPROVALS_ROUTE = 'approvals'

export const A2UI_HEADING_TEXT_ID = 'title'
