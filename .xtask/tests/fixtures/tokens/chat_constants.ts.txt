import type { AccessMode, A2uiResultActionId, ChatIntent, LinkKind } from '@push/api-client'
import { spacing } from '@/theme/tokens'
import type { Colors, MascotColor } from '@/theme/types'
import type { BotKind, ComposerLayout, QsRowParts, QsSources, QuickStart, SharedFileKind, AccessModeOption, LogoShape } from './types'

export const BUBBLE = [0.2, 0.9, 0.25, 1.15] as const

export const XL_CHAT_TRACKING = -0.315

export const QUICK_START_ACTION_GAP = 4

export const DEFAULT_ACCESS_MODE: AccessMode = 'AUTO'

export const ACCESS_TITLE = 'Bot이 어떻게 실행할까요?'

export const ACCESS_MODES: readonly AccessModeOption[] = [
  { key: 'ALWAYS_ASK', label: '항상 묻기' },
  { key: 'AUTO', label: '자동' },
  { key: 'BYPASS', label: '바로 실행' },
]

export const MICRO_CREDITS_PER_CREDIT = 6000


export const STOPPING_TEXT = '중지하는 중'

export const AWAITING_TEXT = { approval: '확인을 기다리고 있어요', choice: '답을 기다리고 있어요' } as const

export const QUEUE_BUSY_COPY = {
  plain: '지금 요청이 많아요. 잠시 뒤에 다시 보내 주세요.',
  busyPrefix: '지금 요청이 많아요.',
  billingPrefix: '결제 정보를 정리하고 있어요.',
  retrySuffix: '초 뒤에 다시 보내 주세요.',
} as const
export const TRY_LATER = '잠시 뒤에 다시 해 주세요.'
export const DISCONNECT_REASON = '연결이 끊겼어요'
export const DEFAULT_ERROR_TEXT = '작업을 이어가지 못했어요. 다시 보내 주세요.'

export const UPLOAD_ERROR_CODE = 'UPLOAD_FAILED'
export const UPLOAD_ERROR_TEXT = '파일을 올리지 못했어요. 네트워크를 확인하고 다시 올려 주세요.'
export const CHAT_STOP_FORBIDDEN = '다른 담당자가 시작한 작업이라 멈출 수 없어요'
export const CHAT_STOP_FAILED = '멈추지 못했어요. 한 번 더 눌러 주세요'

export const CONSENT_TITLE = 'Bot을 쓰려면 동의가 필요해요'
export const CONSENT_BODY = '내 서류를 다른 Bot이 참고 자료로 써요.'
export const PLAN_HEADER = '플랜마다\n쓸 수 있는 양이 달라요'
export const ACCOUNT_REFERENCE_TITLE = 'Bot이 참고하는 내 정보'
export const USAGE_TITLE = '사용량'
export const USAGE_BY_BOT_TITLE = 'Bot별'
export const ACCOUNT_REFERENCE_NOTE = '대화를 시작할 때 Bot이 이 정보부터 읽어요.'
export const DOC_AI_MADE = 'Bot으로 만듦'
export const FILE_SHARE_FAILED = '파일을 공유하지 못했어요. 잠시 뒤에 다시 해 주세요.'
export const FILE_SHARE_NOT_FINALIZED = '아직 마무리되지 않은 서류라 공유할 수 없어요.'
export const PROFILE_SAVED = '프로필을 고쳤어요.'
export const CONSENT_AGREE = '동의하고 시작하기'
export const DEFAULT_DOC = '허브 프로필'

export const CHAT_ATTACHMENT_TYPES = [
  'application/pdf',
  'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
  'text/plain',
  'text/markdown',
]
export const CHAT_ATTACHMENT_OPTIONS = { type: CHAT_ATTACHMENT_TYPES, copyToCacheDirectory: true }
export const CHAT_ATTACHMENT_OPTIONS_ANDROID = { type: [...CHAT_ATTACHMENT_TYPES, 'text/*', 'application/octet-stream'], copyToCacheDirectory: true }
export const CHAT_ATTACHMENT_NAME = /\.(pdf|docx|txt|md)$/i

export const COMPOSE = { top: 16, header: 44, side: 20, bottom: 8 }
export const ALL_DESCRIPTION_TOP = 6
export const ALL_FIELD_HEIGHT = 52

export const QUICK_STARTS: QuickStart[] = [
  {
    key: 'link', label: '공고 링크로 맞추기', icon: 'qs-job-link', layout: 'link', action: '맞추기 시작', readsHub: true,
    title: '어떤 공고에 맞출까요?', description: '링크를 붙여넣으면 서류를 맞춰 고쳐요.',
  },
  {
    key: 'match', label: '나에게 맞는 공고 찾기', icon: 'qs-match', layout: 'match', action: '공고 찾기',
    title: '이 조건으로 찾아볼까요?', description: '',
  },
  {
    key: 'gap', label: '부족한 점 찾기', icon: 'qs-gap', layout: 'pick', action: '부족한 점 찾기', listLabel: '공고', openList: true, readsHub: true,
    title: '어떤 공고와 비교할까요?', description: '공고 요건과 내 서류를 비교해요.',
  },
  {
    key: 'fit', label: '적합도 보기', icon: 'qs-fit', layout: 'pick', action: '적합도 보기', listLabel: '공고', openList: true, readsHub: true,
    title: '어떤 공고와 비교할까요?', description: '적합도를 보고, 이어서 점수를 올려요.',
  },
  {
    key: 'boost', label: '점수 올리기', icon: 'qs-boost', layout: 'pick', action: '점수 올리기 시작', docLabel: '올릴 서류', listLabel: '공고',
    title: '어떤 서류의 점수를 올릴까요?', description: '공고에 맞춰 최대 5번까지 고쳐요.',
  },
  {
    key: 'deadline', label: '마감 임박 공고 정리', icon: 'qs-deadline', layout: 'pick', instant: true,
    title: '마감 임박 공고 정리', description: '',
  },
  {
    key: 'status', label: '지원 현황 정리', icon: 'qs-status', layout: 'status', multi: true, action: { countSuffix: '개 정리하기' },
    title: '어떤 지원을 정리할까요?', description: '단계별로 지금 상황과 다음에 할 일을 정리해요.',
  },
  {
    key: 'calendar', label: '캘린더 관리', icon: 'qs-calendar', layout: 'calendar', action: { tasks: true },
    title: '캘린더로 무엇을 할까요?', description: '지원·면접·마감·커피챗을 한곳에서 정리해요.',
  },
  {
    key: 'hub', label: '허브 프로필 다듬기', icon: 'qs-hub', layout: 'cards', multi: true, grid: true, action: '다듬기 시작', readsHub: true,
    title: '어떤 부분을 다듬을까요?', description: '바꾸기 전에 먼저 보여 드려요.',
  },
  {
    key: 'exp', label: '경험 만들기', icon: 'qs-experience', layout: 'cards', action: '프로젝트 기획 시작', custom: '직접 입력하기', customHeight: 54,
    title: '어떤 경험을 만들까요?', description: '갭 분석에서 부족했던 경험이에요.',
  },
  {
    key: 'reply', label: '제안 답장 쓰기', icon: 'qs-reply', layout: 'reply',
    title: '어떤 제안에 답장할까요?', description: '제안 내용과 내 프로필을 읽고 답장 초안을 써요.',
  },
  {
    key: 'coffee', label: '커피챗 제안 쓰기', icon: 'qs-coffee', layout: 'pick', action: '제안 글 쓰기',
    title: '누구에게 제안할까요?', description: '상대 프로필과 내 경력을 읽고 제안 글을 써요.',
  },
  {
    key: 'post', label: '커리어 글 쓰기', icon: 'qs-post', layout: 'cards', action: '초안 쓰기', custom: '직접 주제 정하기',
    title: '어떤 이야기를 쓸까요?', description: '내 활동에서 쓸 만한 주제를 골라 봤어요.',
  },
]

export const CALENDAR_TASKS = ['이번 주 정리하기', '마감일 넣기', '면접·커피챗 잡기', '준비 알림 만들기'] as const

export const CALENDAR_ASKS: Readonly<Record<string, readonly [string, string]>> = {
  '마감일 넣기': ['마감일 넣기', '북마크한 공고의 마감일을 캘린더에 넣어 주세요'],
  '면접·커피챗 잡기': ['면접·커피챗 잡기', '면접과 커피챗 일정을 캘린더에 잡아 주세요'],
  '준비 알림 만들기': ['준비 알림 만들기', '다가오는 일정마다 준비할 일을 알림으로 만들어 주세요'],
}

export const WEEK_ASK = { title: '이번 주 일정 정리', plain: '이번 주 일정을 정리해 주세요', countPrefix: '이번 주 일정', countSuffix: '건을 정리해 주세요' } as const

export const READ_OFF_CODE = 'FILES_READ_OFF'
export const READ_OFF_TEXT = '내 자료 읽기가 꺼져 있어서 마이 › 서류와 북마크 공고를 읽을 수 없어요. 서류를 직접 첨부하거나, 설정에서 내 자료 읽기를 켜 주세요.'
export const READ_OFF_ATTACH = '서류 첨부'
export const READ_OFF_SETTINGS = '설정 열기'

export const APPLY_COPY = { to: '에 바로 지원해 줘', plain: '바로 지원해 줘' } as const
export const SAVE_RETRY_TEXT = '내 서류에 저장해 줘'

export const UNDO_LABEL = '되돌리기'

const USAGE_BODY = '이번 달 사용량을 모두 썼어요.'

export const ERROR_TEXT: Record<string, string> = {
  FEATURE_DISABLED: USAGE_BODY,
  INSUFFICIENT_CREDITS: USAGE_BODY,
  PLAN_REQUIRED: '플랜을 올리면 쓸 수 있어요.',
  [READ_OFF_CODE]: READ_OFF_TEXT,
  QUEUE_BUSY: QUEUE_BUSY_COPY.plain,
  APPROVAL_ALREADY_RESOLVED: '이미 답한 요청이에요.',
  APPROVAL_EXPIRED: '시간이 지나서 답할 수 없어요. 다시 보내 주세요.',
  NOT_CONFIGURED: '지금은 Bot을 쓸 수 없어요. 잠시 뒤에 다시 해 주세요.',
}

export const PLAN_REQUIRED_CODE = 'PLAN_REQUIRED'

export const HUB_DOC_ID = 'hub-profile'

export const QS_LIST_LAYOUTS: readonly string[] = ['pick', 'status', 'reply']

export const QS_ROW_HEIGHT = { status: 56, logo: 60, base: 58 } as const

export const QS_MARK_SIZE = { status: 40, base: 44 } as const

export const QS_ADD_CHIP_HIT = 34

export const QS_COPY = {
  loadFailed: '불러오지 못했어요. 닫았다가 다시 열어 주세요.',
  loading: '불러오는 중이에요',
  chipPlaceholder: '예: 판교, Kafka',
  addChip: '조건 추가',
  fitFilter: '적합도 7점 이상인 공고만 보여 드려요',
  fitFilterLabel: '적합도 7점 이상인 공고만',
  paste: '붙여넣기',
  copiedLink: '복사한 링크',
  urlPlaceholder: 'https://',
  linkLabel: '공고 링크',
  weekPrefix: '이번 주',
  weekUnit: '건',
} as const

export const BACK_LABEL = '뒤로'

export const CLOSE_LABEL = '닫기'

export const ACCOUNT_AVATAR_SIZE = 76

export const ACCOUNT_COPY = {
  title: '계정',
  role: '희망 직무',
  tenure: '연차',
  tenureUnit: '년차',
  talk: '대화',
  tone: '말투',
  access: '실행 방식',
  usagePrefix: '이번 달 사용량',
} as const

export const PLANS = [
  { key: 'ULTRA', price: '$100 / 월', features: ['PRO의 4배 사용량', '역량 보완 프로젝트 무제한'] },
  { key: 'PRO', price: '$30 / 월', features: ['FREE의 15배 사용량'] },
  { key: 'FREE', price: '무료', features: ['기본 사용량'] },
] as const

export const PLAN_COPY = {
  title: '플랜',
  current: '지금 쓰는 중',
  recommended: '추천',
  ultraActive: '지금 ULTRA를 쓰고 있어요',
  upgrade: 'ULTRA로 업그레이드',
  buyCredits: '크레딧 구매',
} as const

export const USAGE_COPY = {
  thisMonth: '이번 달',
  refillSuffix: '에 다시 채워져요.',
} as const

export const USAGE_GROW_MS = 150

export const MEMORY_MAX = 300

export const MEMORIES_COPY = {
  title: '기억',
  intro: 'Bot이 대화하면서 기억해 둔 내용이에요. 모든 Bot이 함께 봐요.',
  emptyTitle: '아직 기억한 내용이 없어요',
  emptyBody: '원하는 조건이나 취향을 말해 주면 Bot이 기억해 둬요.',
  failed: '기억을 불러오지 못했어요.',
  retry: '다시 시도',
  editHint: '눌러서 고치거나 지울 수 있어요.',
  save: '저장',
  cancel: '취소',
  remove: '지우기',
  clear: '모두 지우기',
  clearTitle: '기억을 모두 지울까요?',
  clearBody: '지운 기억은 되돌릴 수 없어요.',
} as const

export const ENTRY_COPY = {
  share: '공유',
  preview: '미리보기',
} as const

export const GLASS_BUTTON_SIZE = 44

export const PAGE_MODAL_MPAGE = { top: 14, below: 4, side: 16, spacer: 52, inset: 20 } as const

export const PAGE_MODAL_SHEET = { top: 17, header: 52, side: 16, bottom: 4 } as const

export const PAGE_MODAL_FOOTER_PAD = { ios: 6, android: 10 } as const

export const PAGE_MODAL_FOOTER_ROOM = 80

export const PAGE_MODAL_FADE_LOCATIONS = [0, 0.72, 1] as const

export const COMPOSER_GEOMETRY = { maxLines: 5, row: 44, pillPad: 4, disc: 36 } as const

export const COMPOSER_COPY = {
  attach: '첨부',
  mention: '언급',
  message: '메시지',
  stop: '중지',
  send: '보내기',
  detachSuffix: '첨부 빼기',
} as const

export const MENTION_MARK = '@'

export const STATUS_TONE_COLOR = { neutral: 't2', help: 'orange', quiet: 't3' } as const

export const STATUS_MASCOT_SIZE = { xl: 28, base: 24 } as const

export const STATUS_TICK_MS = 1000

export const AWAITING_CONFIRM_PREFIX = '확인'

export const AWAITING_CARD_ID = 'awaiting'

export const NUMBER_COL = 24

export const MARK_PAD = { left: 2, right: 1.5 } as const

export const REVIEW_COPY = {
  apply: '적용',
  added: '새 줄',
  removed: '이전 줄',
  plus: '+',
  minus: '−',
} as const

export const MATERIAL_PICKER_COPY = {
  title: '자료 고르기',
  other: '다른 곳에서',
  pickFile: '파일에서 고르기',
  pasteLink: '링크 붙여넣기',
  insert: '넣기',
  addSuffix: '개 추가',
  urlPlaceholder: 'https://',
  linkLabel: '링크',
} as const

export const BUBBLE_PAD_X = 15

export const BUBBLE_RATIO = { bot: 0.88, user: 0.82 } as const

export const BUBBLE_CHROME = { user: 30, queued: 27 } as const

export const BULLET = { dot: 6, indent: 1, gap: 13 } as const

export const SOURCES_LABEL = '출처:'

export const XL_LINE = { fontSize: 21, lineHeight: 31, letterSpacing: XL_CHAT_TRACKING } as const

export const QUICK_START_ROW_LABEL = '빠른 시작'

export const UNDONE_TEXT = '되돌렸어요'

export const MENTION_EMPTY = { open: '“', close: '”에 맞는 항목이 없어요' } as const

export const MENTION_MARK_SIZE = 36

export const FIND_COPY = {
  label: '채팅에서 찾기',
  older: '이전 결과',
  newer: '다음 결과',
  close: '찾기 닫기',
} as const

export const CREDIT_ACTION_LABEL = { plan: '플랜 업그레이드', credits: '크레딧 구매' } as const

export const NEW_MESSAGES = { prefix: '새 메시지', unit: '개' } as const

export const MENTION_APPEAR_MS = 250

export const MARK_DEFAULT_SIZE = 44

export const LOGO_SHAPE: Readonly<Record<number, LogoShape>> = {
  34: { radius: 11, font: 14 },
  40: { radius: 13, font: 15 },
  44: { radius: 14, font: 17 },
}

export const MARK_RATIO = { radius: 0.31, font: 0.38, roundFont: 0.32 } as const

export const DOWNLOAD_ERRORS = {
  noDocument: 'no document to export',
  document: 'document',
  noVersion: 'has no version',
  unsupported: 'unsupported download url',
  failed: 'download failed:',
} as const

export const HUB_PROFILE_KIND = 'HUB_PROFILE'

export const MENTION_BOOKMARK_LIMIT = 20

export const QUICK_START_SOURCE_LIMIT = 50







export const HTTP_STATUS = { forbidden: 403, notFound: 404, conflict: 409 } as const

export const QUEUE_BUSY_CODE = 'QUEUE_BUSY'

export const BILLING_LOCKED_REASON = 'BILLING_LOCKED'

export const PUSH_ADDRESS = 'push'

export const RUN_ITEM_PREFIX = { user: 'u-', error: 'err-' } as const

export const TOKEN_FLUSH_MS = 16


export const CHAT_CACHE_OPTIONS = { gcTime: Infinity, staleTime: Infinity, structuralSharing: false } as const

export const CHAT_RUN_FLOW_KEY = 'chat-run-engine'

export const BOT_NAME_SUFFIX = /(?:\uBD07|Bot)$/

export const UNSAFE_FILE_CHARS = /[^\w.가-힣-]/g

export const DOTS_ONLY = /^\.*$/

export const START_CHAT_FAILED = '대화를 시작하지 못했어요'

export const OPEN_FILE_FAILED = '파일을 열지 못했어요'

export const UNDO_FAILED = '되돌리지 못했어요'

export const CONSENT_SAVE_FAILED = '동의를 바꾸지 못했어요'

export const ME_FALLBACK_NAME = '나'

export const GIVEN_NAME_LENGTH = 2

export const BYTES_PER_KB = 1000

export const MENTION_GROUP_TITLES = { jobs: '북마크 공고', docs: '마이 › 서류', links: '내 링크' } as const

export const CHAT_ROUTES = {
  review: '/review',
} as const

export const PDF_MIME = 'application/pdf'

export const HEADER_INSET = { ios: 12, android: 8 } as const

export const APPEAR = {
  up: { ms: 300, dy: 10, scale: 1 },
  bubble: { ms: 400, dy: 18, scale: 0.94 },
  fade: { ms: 250, dy: 10, scale: 1 },
} as const

export const CREDIT_BANNER_COPY = { spent: '사용량을 모두 썼어요', refill: '에 채워져요', month: '월', day: '일' } as const

export const A2UI_MISSING_TOKENS = 'A2UI theme is missing colour tokens:'

export const AGO_COPY = { now: '방금', minutes: '분 전', hours: '시간 전', yesterday: '어제', month: '월', day: '일' } as const

export const MINUTE_MS = 60_000

export const SIZE_UNIT_KB = 'KB'


export const FIND_DEBOUNCE_MS = 300

export const SAY_FOCUS_DELAY_MS = 50

export const MATERIAL_RECENT = 3

export const ATTACH_REJECTED = { title: '올릴 수 없는 파일이에요', body: 'PDF, Word, 텍스트 파일만 올릴 수 있어요.' } as const

export const MATERIAL_CHANGE_COPY = {
  title: '어떤 자료로 바꿀까요?',
  fromDocs: '내 서류에서',
  fromBookmarks: '북마크한 공고에서',
  fromFile: '파일에서 고르기',
  fromLink: '링크 붙여넣기',
  docsTitle: '내 서류',
  docsEmpty: '올린 서류가 아직 없어요',
  bookmarksTitle: '북마크한 공고',
  bookmarksEmpty: '북마크한 공고가 아직 없어요',
  linkTitle: '링크를 붙여넣어 주세요',
  linkPlaceholder: 'https://',
  linkConfirm: '넣기',
  seeAll: '전체 보기',
} as const

export const BOT_COPY = {
  suffix: 'Bot',
  askSuffix: '에게 물어보기',
  hello: '안녕하세요.',
  itIs: '이에요.',
  postingBasis: ' 공고를 기준으로 서류를 챙길게요.',
  companyPrefix: '이 회사',
  whatFirst: '무엇부터 할까요?',
  pushGreeting: '안녕하세요. Push Bot이에요. 공고 찾기부터 서류, 지원까지 함께 챙길게요. 무엇부터 할까요?',
  chipPrefix: '이',
  chipSuffix: '로 무엇을 할까요?',
  working: '작업 중에도 말할 수 있어요',
} as const

export const CHIP_NOUN = { document: '서류', posting: '공고', link: '링크', file: '서류' } as const

const TRASH = { systemImage: 'trash', icon: 'delete', destructive: true } as const

export const HEADER_MENU = {
  profile: { id: 'profile', label: '프로필 보기', systemImage: 'person', icon: 'user' },
  find: { id: 'find', label: '채팅에서 찾기', systemImage: 'magnifyingglass', icon: 'search' },
  clear: { id: 'clear', label: '대화 지우기', ...TRASH },
  delete: { id: 'delete', label: '삭제', ...TRASH },
} as const

export const HEADER_MENU_COPY = {
  clear: {
    title: 'Push Bot과 나눈 대화를 지울까요?',
    body: '대화 내용이 모두 지워지고 되돌릴 수 없어요. 내 서류에 저장한 파일과 자료는 그대로 남아요.',
    cancel: '취소',
    confirm: '지우기',
  },
  delete: {
    body: '이 Bot과 나눈 대화와 작업 기록이 모두 지워지고 되돌릴 수 없어요. 내 서류에 저장한 파일은 그대로 남아요.',
    cancel: '취소',
    confirm: '삭제',
  },
  deleteTitleSuffix: '을 삭제할까요?',
} as const

export const PLAN_REQUIRED_COPY = { open: '플랜을 올리면 쓸 수 있어요.', bare: '지금 플랜에서는 쓸 수 없어요.' } as const

export const USAGE_EXHAUSTED_CODES: ReadonlySet<string> = new Set(['FEATURE_DISABLED', 'INSUFFICIENT_CREDITS'])

export const RUNNING_ROW = { type: 'running', id: 'running' } as const

export const GREETING_ROW_ID = 'greeting'

export const CONSENT_ASK_KIND = 'push'

export const HEADER_PILL = { max: 210, maxXl: 220, mascot: 32, padLeft: 6, padRight: 14 } as const

export const HEADER_PILL_COPY = { more: '더 보기', botHome: 'Bot 홈', profileSuffix: '프로필 보기' } as const

export const HEADER_PILL_ICONS = { botHome: 'line.3.horizontal', back: 'chevron.left' } as const

export const BOT_CHAT_COPY = { loadFailed: '대화를 불러오지 못했어요', retry: '다시 시도' } as const

export const BOT_CHAT_LAYOUT = { composerBottom: 6, atBottom: 40, itemSize: 72, scrollThrottle: 100, startThreshold: 1, matchPosition: 0.5 } as const

export const OPEN_REST_MS = 800

export const STATUS_STEPS = [
  '서류를 읽는 중',
  '공고 요건을 읽는 중',
  '필수·우대 스택을 뽑는 중',
  '기술 스택을 비교하는 중',
  '경력 수준을 비교하는 중',
  '적합도를 계산하는 중',
  '고칠 곳을 고르는 중',
  '경력 섹션을 쓰는 중',
  '자기소개서를 쓰는 중',
  '서류 양식을 고르는 중',
  'PDF로 만드는 중',
  '결과를 검토하는 중',
  '내 서류에 저장하는 중',
] as const

export const STATUS_COPY = {
  queue: '순서를 기다리는 중',
  think: '생각 중',
  stopResumable: '작업을 중지했어요. 어떻게 할지 알려 주세요.',
  stopDropped: '중지했어요. 고치던 내용은 반영하지 않았어요.',
  errorSentence: '작업 중 문제가 생겼어요.',
  errorRetry: '다시 해 볼까요?',
  min: '분',
  sec: '초',
  storedThinking: ['생각 중', '생각하는 중…'],
} as const

export const LINK_KIND_LABEL: Readonly<Record<LinkKind, string>> = {
  job: '공고',
  github: 'GitHub',
  portfolio: '포트폴리오',
  blog: '블로그',
  other: '기타',
}


export const APPLY_SUFFIX = '에 바로 지원하기'

export const REVIEW_TITLE = 'Push 프로필'

export const COUNT_UNIT = { items: '개', cases: '건' } as const

export const TONE_AS_IS = 'as_is'

export const TONE_COPY = { suffix: '말투', asIs: '그대로' } as const

export const QS_DATA_COPY = {
  recent: '최근 본 공고',
  recentEmpty: '최근 본 공고가 없어요.',
  bookmarks: '북마크',
  active: '진행 중',
  all: '전체',
  newOffer: '새 제안',
  hub: '허브 추천',
  hubEmpty: '추천할 사람이 없어요.',
  following: '팔로잉',
  career: '경력',
} as const

export const QS_HUB_PARTS = {
  headline: { id: 'headline', title: '헤드라인', sub: '한 줄 소개' },
  intro: { id: 'intro', title: '소개', sub: '3~4문장' },
  careers: { id: 'careers', title: '경력' },
  skills: { id: 'skills', title: '기술 스택' },
} as const

export const THINKING_TEXT = '생각하는 중…'

export const COMPANY_QUICK_STARTS = ['fit', 'gap', 'boost', 'exp'] as const

export const LOCAL_DRAFT = 'local'

export const QS_PROMPT = {
  linkTitle: ' 공고 맞춤',
  linkMid: ' 공고에 맞춰 ',
  linkTail: ' 고쳐 주세요',
  matchTitle: '나에게 맞는 공고',
  matchTail: ' 조건으로 공고를 찾아 주세요',
  matchOption: '. 적합도 7점 이상인 공고만 보여 주세요',
  gapTitle: ' 부족한 점',
  gapTail: ' 공고 요건에 비해 내 프로필에서 부족한 점을 알려 주세요',
  fitTitle: ' 적합도',
  fitTail: ' 공고와 내 프로필을 비교해서 적합도와 부족한 점을 알려 주세요',
  boostTitle: ' 점수 올리기',
  boostMid: ' 공고에 맞춰 ',
  boostTail: ' 점수를 올려 주세요',
  deadlineTitle: '마감 임박 공고 정리',
  deadlineAsk: '북마크한 공고 중 일주일 안에 마감되는 공고와 준비할 일을 알려 주세요',
  statusTitle: '지원 현황 정리',
  statusTail: ' 지원 현황을 정리하고 다음에 할 일을 알려 주세요',
  hubTitle: '허브 프로필 다듬기',
  hubHead: '허브 프로필의 ',
  hubTail: ' 다듬어 주세요',
  expTitle: ' 프로젝트',
  expTail: '을 보여 줄 작은 프로젝트를 기획해 주세요',
  replyTitle: ' 님 제안 답장',
  replyMid: ' 님의 제안 “',
  replyTail: '”에 보낼 답장 초안을 써 주세요',
  coffeeTitle: ' 님께 커피챗',
  coffeeTail: ' 님에게 보낼 커피챗 제안 글을 써 주세요',
  postOpen: '“',
  postTail: '” 커리어 글 초안을 써 주세요',
} as const

export const QUEUED_STATUS_TEXT = '대기 중'

export const QUEUE_AHEAD_PATTERN = /앞에 작업 (\d+)개/

export const QUEUE_AHEAD_COPY = { head: ' · 앞에 작업 ', tail: '개' } as const

export const OBJECT_PARTICLE = { eul: '을', reul: '를' } as const

export const BOT_GREETS: Readonly<Record<BotKind, boolean>> = { push: false, company: true }

const COMPOSER_AREA_GAP = spacing[2]

const CHIP_GAP_ABOVE_BOX = 8

export const quickStartShadowRoom = 16

export const quickStartMarginBottom = CHIP_GAP_ABOVE_BOX - COMPOSER_AREA_GAP - quickStartShadowRoom

export const creditBannerMarginBottom = 7

export const mentionListMarginBottom = CHIP_GAP_ABOVE_BOX - COMPOSER_AREA_GAP

export const MARK_METRICS = { ascentEm: 1.16, descentEm: 0.288, lineSlop: 0.5 } as const

export const MARK_RADIUS = 4

export const MENTION_LIST = { reserve: 56 + 8 + 97, minHeight: 160 } as const

export const HANGUL = { last: /[가-힣]$/, base: 0xac00, jongCount: 28 } as const

export const MINUTES_PER = { hour: 60, day: 60 * 24 } as const

export const PUSH_MASCOT_COLOR: MascotColor = 'push'

export const A2UI_RESULT_ACTIONS: readonly A2uiResultActionId[] = ['apply', 'convert', 'view', 'retry_save']

export const QS_ACTIVE_STAGES: ReadonlySet<string> = new Set(['APPLIED', 'SCREENING', 'INTERVIEW', 'OFFER'])

export const QS_PRESELECT_STAGES: ReadonlySet<string> = new Set(['APPLIED', 'SCREENING', 'INTERVIEW'])

export const BYTES_PER_MB = 1_000_000

export const SIZE_UNIT_MB = 'MB'

export const QS_NEEDS: Readonly<Record<string, (keyof QsSources)[]>> = {
  link: ['doc'],
  gap: ['bookmarks', 'recent', 'doc'],
  fit: ['bookmarks', 'recent', 'doc'],
  boost: ['bookmarks', 'doc'],
  status: ['applications'],
  calendar: [],
  hub: ['doc', 'profile'],
  reply: ['offers'],
  coffee: ['follows', 'recommended'],
}

export const QS_OPTIONAL: ReadonlySet<string> = new Set(['hub'])

export const QS_DOC_SOURCE: keyof QsSources = 'doc'

export const BUBBLE_GAP = 18

export const THREAD_GAPS = { keyboard: spacing[2], idle: spacing[4] } as const

export const CELL = { padRight: 14, padY: 6, line: 20, body: 14, head: 13 }

export const CELL_TRACKING = -0.02

export const COMPOSER_ROW: ComposerLayout = { box: false, wrapLength: 0 }

export const STORED_THINKING: ReadonlySet<string> = new Set(STATUS_COPY.storedThinking)

export const ARTIFACT_FALLBACK_NAME = 'artifact'

export const DOCUMENT_NOT_FINALIZED_CODE = 'DOCUMENT_NOT_FINALIZED'

export const A2UI_DEFAULT_VERSION = 'v0.9.1'

export const A2UI_COMPONENT = { choice: 'PushChoice', document: 'PushDocument', diff: 'PushDiff' } as const

export const PROFILE_UPDATE_TOOL = 'update_my_profile'

export const QUICK_START_SOURCE_QUERY = { limit: QUICK_START_SOURCE_LIMIT } as const

export const URL_SCHEME_PATTERN = /^[a-z][a-z\d+.-]*:/i

export const LEADING_SLASHES = /^\/+/

export const TRAILING_SLASHES = /\/+$/

export const HTTPS_PROTOCOL = 'https:'

export const NON_BOT_INTENTS: ReadonlySet<ChatIntent> = new Set(['posting', 'review', 'interview', 'general'])

export const TRANSITION_END_EVENT = 'transitionEnd'

export const HIDDEN_HEADER = { headerShown: false } as const

export const COMPOSER_PILL_HEIGHT = COMPOSER_GEOMETRY.row + COMPOSER_GEOMETRY.pillPad * 2

export const BULLET_LEAD = BULLET.indent + BULLET.dot + BULLET.gap

export const CONSENT_COPY = { title: CONSENT_TITLE, body: CONSENT_BODY, agree: CONSENT_AGREE } as const

export const MARK_PAD_EM = 0.224

export const A2UI_THEME_COLORS = [
  'bg', 'bg2', 'card', 'fill', 'fill2', 'line', 't1', 't2', 't3', 'ac', 'acSoft', 'acText',
  'green', 'greenSoft', 'red', 'redSoft', 'orange', 'orangeSoft', 'onFill',
] as const satisfies readonly (keyof Colors)[]

export const A2UI_STRICT_THEME = process.env.NODE_ENV !== 'production'

export const SHARED_FILE_KINDS: readonly SharedFileKind[] = ['sourceId', 'profile', 'documentId']

export const QS_ROW_PARTS: Readonly<Record<string, QsRowParts>> = {
  status: { leadPick: true, trailBadge: true },
  reply: { inlineBadge: true, meta: true, sendsOnPress: true },
  pick: { trailPick: true, logoSub: true },
}

export const QS_ROW_NO_PARTS: QsRowParts = {}

export const REVIEW_UNIT = '(?:ms|%|배|건|명|원|초|분|시간|개월|일|년|회|만|억)'
export const REVIEW_DATE_RANGE = /^(.*?)[\s·|]*(\d{4}\.\d{2}\s*[–-]\s*(?:현재|\d{4}\.\d{2}))$/

export const ACCOUNT_PAGE_LAYOUT = { nameMarginTop: 6, firstGroupMarginTop: 14 } as const

export const ACCOUNT_ROW_LAYOUT = { chevIconSize: 16, rowMinHeight: 56 } as const

export const BOT_CHAT_THREAD_LAYOUT = { headerZIndex: 3 } as const

export const BUBBLES_LAYOUT = { pdfIconSize: 16, bubblePaddingVertical: 11, bubblePaddingHorizontal: 15, chipTextLineHeight: 23, chipGap: 6, chipPaddingHorizontal: 10 } as const

export const COMPOSER_ATTACHMENT_LAYOUT = { xIconSize: 14, attachmentHeight: 40, attachmentPaddingLeft: 14, attachmentPaddingRight: 10, attachmentClearWidth: 28, attachmentClearHeight: 28, attachmentClearBorderRadius: 14 } as const

export const COMPOSER_SEND_LAYOUT = { upIconSize: 18 } as const

export const COMPOSER_STOP_LAYOUT = { pressedScale: 0.92, stopWidth: 11, stopHeight: 11, stopBorderRadius: 3 } as const

export const COMPOSER_TOOL_LAYOUT = { iconSize: 20 } as const

export const BOT_LINK_LAYOUT = { smallFontSize: 14, smallLineHeight: 20 } as const

export const BOT_SOURCES_LAYOUT = { smallFontSize: 14, smallLineHeight: 20, sourcesColumnGap: 10, sourcesRowGap: 6 } as const

export const BOT_SUB_LAYOUT = { smallFontSize: 14, smallLineHeight: 20 } as const

export const BUBBLE_LAYOUT = { defaultGap: 6, bubblePaddingVertical: 11 } as const

export const BULLET_LIST_LAYOUT = { bulletsGap: 2, bulletDotMarginTop: 10 } as const

export const DETAIL_LAYOUT = { textFontSize: 14, textLineHeight: 20 } as const

export const FILE_CARD_LAYOUT = { surfacePadding: 14, trackHeight: 6, trackBorderRadius: 3 } as const

export const MD_TABLE_LAYOUT = { tableMarginVertical: 2 } as const

export const NUMBERED_LIST_LAYOUT = { numberedGap: 2, numberedMarginTop: 2 } as const

export const PROFILE_UNDO_LAYOUT = { pressableHitSlop: 10 } as const

export const QUEUED_LAYOUT = { clockIconSize: 16, smallFontSize: 14, smallLineHeight: 20, queuedGap: 6, queuedBorderRadius: 14 } as const

export const SHARE_BUTTON_LAYOUT = { shareIconSize: 20, shareWidth: 44, shareHeight: 44 } as const

export const USER_LAYOUT = { textLineHeight: 23, textXlFontSize: 21, textXlLineHeight: 30 } as const

export const CHAT_GROUP_TITLE_LAYOUT = { titlePaddingTop: 22 } as const

export const CREDIT_BANNER_LAYOUT = { alertIconSize: 20, bannerGap: 10, bannerPaddingVertical: 10, bannerPaddingLeft: 14, bannerPaddingRight: 10, bannerBorderRadius: 18, messageFontSize: 14, messageLineHeight: 20, actionHeight: 36, actionPaddingHorizontal: 14, actionBorderRadius: 18, actionLabelFontSize: 14 } as const

export const FIND_BAR_LAYOUT = { searchIconSize: 18, stepIconSize: 20, fieldHeight: 44, fieldPaddingHorizontal: 14, inputHeight: 44, glassHeight: 44 } as const

export const HEADER_LAMP_LAYOUT = { ringTop: -5, ringRight: -5, ringWidth: 15, ringHeight: 15, lampWidth: 11, lampHeight: 11, lampShadowRadius: 4 } as const

export const NEW_MESSAGES_PILL_LAYOUT = { downIconSize: 18, wrapZIndex: 4, pillHeight: 40, contentGap: 6, labelFontSize: 14 } as const

export const MEMORY_ROW_LAYOUT = { rowMinHeight: 56 } as const

export const MENTION_POPOVER_LAYOUT = { cardRadiusIos: 26, emptyPadding: 10, groupPaddingTop: 9, groupPaddingHorizontal: 10, groupPaddingBottom: 5 } as const

export const MENTION_ROW_LAYOUT = { itemPadding: 10, lineLineHeight: 21 } as const

export const NOTE_LAYOUT = { noteLineHeight: 17 } as const

export const PAGE_MODAL_FOOTER_LAYOUT = { footerPaddingTop: 14 } as const

export const PAGE_MODAL_HEADER_LAYOUT = { rightMinWidth: 44, rightSpacerMinWidth: 52, rightSpacerHeight: 52 } as const

export const PICK_LAYOUT = { checkIconSize: 13, squareWidth: 22, squareHeight: 22, squareBorderRadius: 7, squareBorderWidth: 2, roundWidth: 22, roundHeight: 22, roundBorderRadius: 11, roundBorderWidth: 2, roundOnBorderWidth: 7 } as const

export const PLAN_PAGE_LAYOUT = { headerPaddingTop: 10 } as const

export const LINK_ROW_LAYOUT = { chevIconSize: 18, linkMinHeight: 56 } as const

export const PLAN_CARD_LAYOUT = { checkIconSize: 14 } as const

export const QUICK_START_ROW_LAYOUT = { icon3DSize: 30, chipHeight: 52 } as const

export const ADD_CHIP_LAYOUT = { plusIconSize: 14, addChipMinHeight: 34, addChipPaddingHorizontal: 14, addLabelFontSize: 14 } as const

export const CALENDAR_EVENT_LAYOUT = { eventMinHeight: 52, dayWidth: 40, stripeWidth: 3, stripeBorderRadius: 2 } as const

export const CALENDAR_TASK_LAYOUT = { taskHeight: 48 } as const

export const QS_DOC_ROW_LAYOUT = { docRowMinHeight: 48 } as const

export const LINK_FIELD_LAYOUT = { linkIconSize: 18, linkFieldMinHeight: 54 } as const

export const LINK_INPUT_LAYOUT = { copyIconSize: 18 } as const

export const PICKER_ROW_LAYOUT = { chevIconSize: 18 } as const

export const REVIEW_CHANGED_LAYOUT = { changedPaddingVertical: 3, pullMarginTop: -2, barWidth: 3, signFontSize: 14, signLineHeight: 21, signLeft: 9, signTop: 3 } as const

export const REVIEW_FOOTER_LAYOUT = { buttonMinHeight: 52, buttonBorderRadius: 26 } as const

export const REVIEW_PARTS_LAYOUT = { bodyFontSize: 14, bodyLineHeight: 21 } as const

export const REVIEW_PLAIN_LAYOUT = { bodyFontSize: 14, bodyLineHeight: 21, titleFontSize: 22, headlineMarginTop: -2, plainPaddingVertical: 2 } as const

export const REVIEW_SHEET_LAYOUT = { sheetFadeAbove: 56, cardPaddingBottom: 60, cardPaddingHorizontal: 18, cardBorderRadius: 14 } as const

export const STATUS_LINE_ROW_LAYOUT = { rowGap: 10, rowMinHeight: 40 } as const

export const USAGE_PAGE_LAYOUT = { cardPaddingVertical: 18, cardGap: 10, percentFontSize: 34, percentLineHeight: 40, trackHeight: 6, trackBorderRadius: 3, fillHeight: 6, fillBorderRadius: 3, rowMinHeight: 56 } as const

export const PAGE_MODAL_LAYOUT = { pageTopGap: 6 } as const

export const HEX_ALPHA_CLEAR = '00'

export const PERCENT_MAX = 100

export const TIME_UNIT = { msPerSecond: 1000, secondsPerMinute: 60 } as const

export const COMPOSER_ATTACHMENT_SHADOW = (line: string) => `0 0 0 1px ${line}, 0 4px 14px rgba(0,0,0,.06)`

export const HEADER_LAMP_GLOW = (color: string) => `0 0 8px ${color}`

export const REVIEW_MARK = { section: '## ', title: '# ' } as const

export const RICH_BOLD_MARK = '**'

export const RICH_PART = /(\*\*.+?\*\*|\[[^\]]+\]\(\/[^)\s]*\))/g

export const RICH_LINK = /^\[([^\]]+)\]\((\/[^)\s]*)\)$/

export const BOT_TEXT_LINE = {
  LIST_LINE: /^\s*[-*]\s+(.*\S)\s*$/,
  BULLET_LINE: /^\s*•\s+(.*\S)\s*$/,
  LINK_LINE: /^\[([^\]]+)\]\((\/[^)\s]*)\)(.*)$/,
  ORDERED_LINE: /^\s*\d+[.)]\s+(.*\S)\s*$/,
  HEADING_LINE: /^(#{1,6})\s+(.*\S)\s*$/,
  SUB_LINE: /^>\s+(.*\S)\s*$/,
  TABLE_LINE: /^\s*\|.*\|\s*$/,
  TABLE_RULE: /^\s*\|(\s*:?-{3,}:?\s*\|)+\s*$/,
} as const

export const BOT_TEXT_TABLE_BODY_OFFSET = 2

export const BOT_TEXT_HEADING = { minorFrom: 3, major: 1, minor: 2 } as const

export const CHAT_ACTION_ICONS = { more: 'more', menu: 'menu', older: 'chev-up', newer: 'down', close: 'x', back: 'back' } as const

export const SURFACE_MODEL_PATH = { open: '/open', picked: '/picked' } as const
