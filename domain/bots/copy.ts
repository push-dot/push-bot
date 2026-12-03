// Copy copied verbatim from fo-mobile src/features/bots/constants.ts (9d2047a4).
export const T = {
  now: '방금',
  minutesAgo: '분 전',
  hoursAgo: '시간 전',
  yesterday: '어제',
  month: '월 ',
  day: '일',
  am: '오전',
  pm: '오후',
  hourUnit: '시',
  weekly: '매주 ',
  weekday: '요일 ',
  daily: '매일',
  weekdays: '평일',
  count: '개',
  botSuffix: ' Bot',
  botPrefix: 'Bot ',
  conversations: '대화 ',
  always: '상시 채용',
  deadline: '마감 ',
  deadlineTail: ' 마감',
  allowedTail: ' 허용',
  newcomer: '신입 가능',
  career: '경력 ',
  years: '년',
  yearsOrMore: '년 이상',
  unlimited: '무제한',
  limitUnlimitedTitle: 'Bot을 무제한으로 만들 수 있어요',
  limitTitleHead: 'Bot을 ',
  limitTitleTail: '개까지 만들 수 있어요',
  limitUnlimitedBody: '지금 플랜은 Bot 수에 제한이 없어요.',
  limitBodyHead: '지금 플랜의 Bot ',
  limitBodyTail: '개를 모두 쓰고 있어요.',
  busySkipped: 'Bot이 다른 일을 하고 있어서 이번에는 건너뛰었어요',
  runFailed: '지난번에 실행하지 못했어요',
  scheduleLimitHead: '예약은 ',
  scheduleLimitTail: '개까지 만들 수 있어요',
  consentRequired: 'Bot을 쓰려면 동의가 필요해요',
  scheduleFailed: '예약하지 못했어요. 잠시 뒤에 다시 해 주세요.',
  color: '색 ',
} as const

export const FAILED_LINE = '작업을 끝내지 못했어요. 다시 시도해 주세요.'
export const EN_DASH = '–'
export const ALWAYS_LABEL = '상시 채용'
export const COMPANIES_ROW = '회사'
export const ALLOWED_ROW = '허용한 사이트'
export const SCHEDULES_ROW = '예약한 일'
export const POSTING_LABEL = '공고'
export const FIT_LABEL = '적합도'
export const MATERIALS_LABEL = '자료'
export const NOTIFY_LABEL = '알림'
export const COLOR_ROW = '색'
export const DELETE_ROW = 'Bot 삭제'
export const SITE_KIND = { posting: '채용 공고', company: '회사 소개' } as const
export const WEEKDAY_NAMES = ['일', '월', '화', '수', '목', '금', '토'] as const
export const SCHEDULE_PROMPT_MAX = 500
export const SCHEDULE_LIMIT_DEFAULT = 5
export const PLAN_ORDER = ['FREE', 'PRO', 'ULTRA'] as const

export const MASCOT_LABEL = { help: '확인 필요', done: '완료 안 읽음', work: '작업 중', think: '생각 중', idle: '대기' } as const
export const MASCOT_SPOKEN = { help: '확인 필요', done: '완료, 안 읽음', work: '작업 중', think: '생각 중', idle: '대기' } as const

export const BOT_ERROR_COPY = {
  limitTitle: 'Bot을 더 만들 수 없어요',
  limitBodyMid: '에서는 회사 Bot을 ',
  limitBodyTail: '개까지 만들 수 있어요.',
  limitBody: '플랜에서 만들 수 있는 회사 Bot 수에 도달했어요.',
  protected: { title: '지울 수 없어요', body: 'Push Bot은 지울 수 없어요.' },
  conflict: { title: '다시 열어 주세요', body: '다른 곳에서 먼저 바뀌었어요.' },
  consent: { title: '동의가 필요해요', body: '나 > 설정에서 참고 데이터 제공을 켜 주세요.' },
  network: { title: '연결을 확인해 주세요', body: '네트워크가 끊겼어요. 연결되면 다시 해 주세요.' },
  fallback: { title: '처리하지 못했어요', body: '잠시 뒤에 다시 해 주세요.' },
} as const

export const ROW_TIME_MINUTE_MS = 60_000
export const ROW_TIME_HOUR_MS = 60 * ROW_TIME_MINUTE_MS
export const ROW_TIME_DAY_MS = 24 * ROW_TIME_HOUR_MS
export const LIVE_POLL_MS = 3000
export const POSTING_SEARCH_LIMIT = 20
