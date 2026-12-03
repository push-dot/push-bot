import type { A2uiKind, A2uiResultActionId, A2uiVersion } from '../../data/api/contract/a2ui'
import { PUSH_BE_ORIGINS } from '../constants'

export const A2UI_VERSIONS = ['1.0', 'v0.9.1'] as const satisfies readonly A2uiVersion[]

export const A2UI_CARD_KINDS = ['approval', 'choice', 'plan', 'paper', 'todo', 'diff', 'fit', 'result'] as const satisfies readonly A2uiKind[]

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

/** What VoiceOver says for each icon: an icon-only Button is named by it, never by its English key. */
export const A2UI_ICON_NAMES: Readonly<Record<string, string>> = {
  accountCircle: '계정',
  add: '추가',
  arrowBack: '뒤로',
  arrowForward: '앞으로',
  arrowUpward: '위로',
  arrowDownward: '아래로',
  attachFile: '파일 첨부',
  calendarToday: '달력',
  call: '전화',
  camera: '카메라',
  check: '확인',
  close: '닫기',
  delete: '삭제',
  download: '내려받기',
  edit: '편집',
  event: '일정',
  error: '오류',
  favorite: '좋아요',
  favoriteOff: '좋아요 취소',
  folder: '폴더',
  help: '도움말',
  home: '홈',
  info: '정보',
  locationOn: '위치',
  lock: '잠금',
  lockOpen: '잠금 해제',
  mail: '메일',
  menu: '메뉴',
  moreVert: '더 보기',
  moreHoriz: '더 보기',
  notifications: '알림',
  notificationsOff: '알림 끄기',
  pause: '일시 정지',
  payment: '결제',
  person: '사람',
  phone: '전화',
  photo: '사진',
  play: '재생',
  print: '인쇄',
  priorityHigh: '중요',
  refresh: '새로 고침',
  search: '검색',
  send: '보내기',
  settings: '설정',
  share: '공유',
  shoppingCart: '장바구니',
  star: '별표',
  starOff: '별표 해제',
  stop: '정지',
  upload: '올리기',
  visibility: '보기',
  visibilityOff: '숨기기',
  warning: '경고',
}

// Where a card's Image, Video and AudioPlayer may load from: push-be's hosts. A local push-be is left out on purpose: a
// card must not reach the phone's own network. push-be draws none today; any other URL (a tracking pixel) draws nothing.
export const A2UI_MEDIA_ORIGINS: readonly string[] = Object.values(PUSH_BE_ORIGINS)
