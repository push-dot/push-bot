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

/** Contract draws a fixed number of levels (it has no recursive components): a container below this depth is drawn as Unsupported. */
export const A2UI_MAX_DEPTH = 4

export const A2UI_CONTAINER_TYPES = ['Row', 'Column', 'List', 'Card', 'Button', 'Tabs', 'Modal'] as const

/** Where a literal input prop keeps what the person typed: it has no model path of its own. */
export const A2UI_LOCAL_PATH = '/_local'

export const A2UI_MINUS_SIGN = '−'

export const A2UI_MISSING_PREFIX = '부족한 키워드'

/** Shown when PushFit is locked: example rows, never the person's real ones. */
export const A2UI_FIT_EXAMPLES: readonly (readonly [string, number])[] = [
  ['기술 스택', 8],
  ['경력', 6.5],
  ['도메인', 5],
]

export const A2UI_UNKNOWN_ICON = 'questionmark.circle'

/** A2UI icon names as the basic catalog's SwiftUI renderer maps them to SF Symbols. */
export const A2UI_ICON_SYMBOLS: Readonly<Record<string, string>> = {
  accountCircle: 'person.crop.circle',
  add: 'plus',
  arrowBack: 'arrow.backward',
  arrowForward: 'arrow.forward',
  arrowUpward: 'arrow.up',
  arrowDownward: 'arrow.down',
  attachFile: 'paperclip',
  calendarToday: 'calendar',
  call: 'phone',
  camera: 'camera',
  check: 'checkmark',
  close: 'xmark',
  delete: 'trash',
  download: 'arrow.down.to.line',
  edit: 'pencil',
  event: 'calendar.badge.clock',
  error: 'exclamationmark.circle',
  favorite: 'heart.fill',
  favoriteOff: 'heart',
  folder: 'folder',
  help: 'questionmark.circle',
  home: 'house',
  info: 'info.circle',
  locationOn: 'mappin.and.ellipse',
  lock: 'lock',
  lockOpen: 'lock.open',
  mail: 'envelope',
  menu: 'line.3.horizontal',
  moreVert: 'ellipsis',
  moreHoriz: 'ellipsis',
  notifications: 'bell',
  notificationsOff: 'bell.slash',
  pause: 'pause.fill',
  payment: 'creditcard',
  person: 'person',
  phone: 'phone',
  photo: 'photo',
  play: 'play.fill',
  print: 'printer',
  priorityHigh: 'exclamationmark.triangle',
  refresh: 'arrow.clockwise',
  search: 'magnifyingglass',
  send: 'paperplane',
  settings: 'gearshape',
  share: 'square.and.arrow.up',
  shoppingCart: 'cart',
  star: 'star.fill',
  starOff: 'star',
  stop: 'stop.fill',
  upload: 'arrow.up.to.line',
  visibility: 'eye',
  visibilityOff: 'eye.slash',
  warning: 'exclamationmark.triangle',
}

// Where a card's Image, Video and AudioPlayer may load from: push-be's own hosts (data/runtime API_ORIGIN, README).
// push-be draws none of them today; a URL elsewhere (a tracking pixel, an address logger) or not https draws nothing.
export const A2UI_MEDIA_ORIGINS: readonly string[] = ['https://push-be.youngjoon568.workers.dev', 'https://push-be-staging.youngjoon568.workers.dev']
