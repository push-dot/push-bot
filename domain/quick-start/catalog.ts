// fo-mobile features/chat constants.ts QUICK_STARTS (9d2047a4). 추천 프로필(coffee 의 두 번째 칸)은 owner 결정으로 뺐어요.
export type QsLayout = 'link' | 'match' | 'pick' | 'status' | 'reply' | 'calendar' | 'cards'

export type QuickStart = {
  key: string
  label: string
  icon: string
  title: string
  description: string
  layout: QsLayout
  /** The sheet's button: a label, `count` (N개 정리하기) or `tasks` (the calendar's chosen task). */
  action: string
  multi: boolean
  /** Sends at once from the chip, with no sheet. */
  instant: boolean
  listLabel: string
  docLabel: string
  /** Reads the hub profile when no other document is picked (fo-mobile `readsHub`). */
  readsHub: boolean
  custom: string
}

const base = { action: '', multi: false, instant: false, listLabel: '', docLabel: '', readsHub: false, custom: '' }

export const QUICK_STARTS: QuickStart[] = [
  {
    ...base,
    readsHub: true,
    key: 'link',
    label: '공고 링크로 맞추기',
    icon: 'qs-job-link',
    layout: 'link',
    action: '맞추기 시작',
    title: '어떤 공고에 맞출까요?',
    description: '링크를 붙여넣으면 서류를 맞춰 고쳐요.',
  },
  {
    ...base,
    key: 'match',
    label: '나에게 맞는 공고 찾기',
    icon: 'qs-match',
    layout: 'match',
    action: '공고 찾기',
    title: '이 조건으로 찾아볼까요?',
    description: '',
  },
  {
    ...base,
    readsHub: true,
    key: 'gap',
    label: '부족한 점 찾기',
    icon: 'qs-gap',
    layout: 'pick',
    action: '부족한 점 찾기',
    listLabel: '공고',
    title: '어떤 공고와 비교할까요?',
    description: '공고 요건과 내 서류를 비교해요.',
  },
  {
    ...base,
    readsHub: true,
    key: 'fit',
    label: '적합도 보기',
    icon: 'qs-fit',
    layout: 'pick',
    action: '적합도 보기',
    listLabel: '공고',
    title: '어떤 공고와 비교할까요?',
    description: '적합도를 보고, 이어서 점수를 올려요.',
  },
  {
    ...base,
    key: 'boost',
    label: '점수 올리기',
    icon: 'qs-boost',
    layout: 'pick',
    action: '점수 올리기 시작',
    docLabel: '올릴 서류',
    listLabel: '공고',
    title: '어떤 서류의 점수를 올릴까요?',
    description: '공고에 맞춰 최대 5번까지 고쳐요.',
  },
  { ...base, key: 'deadline', label: '마감 임박 공고 정리', icon: 'qs-deadline', layout: 'pick', instant: true, title: '마감 임박 공고 정리', description: '' },
  {
    ...base,
    key: 'status',
    label: '지원 현황 정리',
    icon: 'qs-status',
    layout: 'status',
    multi: true,
    action: 'count',
    title: '어떤 지원을 정리할까요?',
    description: '단계별로 지금 상황과 다음에 할 일을 정리해요.',
  },
  {
    ...base,
    key: 'calendar',
    label: '캘린더 관리',
    icon: 'qs-calendar',
    layout: 'calendar',
    action: 'tasks',
    title: '캘린더로 무엇을 할까요?',
    description: '지원·면접·마감·커피챗을 한곳에서 정리해요.',
  },
  {
    ...base,
    readsHub: true,
    key: 'hub',
    label: '허브 프로필 다듬기',
    icon: 'qs-hub',
    layout: 'cards',
    multi: true,
    action: '다듬기 시작',
    title: '어떤 부분을 다듬을까요?',
    description: '바꾸기 전에 먼저 보여 드려요.',
  },
  {
    ...base,
    key: 'exp',
    label: '경험 만들기',
    icon: 'qs-experience',
    layout: 'cards',
    action: '프로젝트 기획 시작',
    custom: '직접 입력하기',
    title: '어떤 경험을 만들까요?',
    description: '갭 분석에서 부족했던 경험이에요.',
  },
  {
    ...base,
    key: 'reply',
    label: '제안 답장 쓰기',
    icon: 'qs-reply',
    layout: 'reply',
    title: '어떤 제안에 답장할까요?',
    description: '제안 내용과 내 프로필을 읽고 답장 초안을 써요.',
  },
  {
    ...base,
    key: 'coffee',
    label: '커피챗 제안 쓰기',
    icon: 'qs-coffee',
    layout: 'pick',
    action: '제안 글 쓰기',
    title: '누구에게 제안할까요?',
    description: '상대 프로필과 내 경력을 읽고 제안 글을 써요.',
  },
  {
    ...base,
    key: 'post',
    label: '커리어 글 쓰기',
    icon: 'qs-post',
    layout: 'cards',
    action: '초안 쓰기',
    custom: '직접 주제 정하기',
    title: '어떤 이야기를 쓸까요?',
    description: '내 활동에서 쓸 만한 주제를 골라 봤어요.',
  },
]

// fo-mobile COMPANY_QUICK_STARTS: a company Bot offers these four, in this order.
const COMPANY_KEYS = ['fit', 'gap', 'boost', 'exp']

export const quickStartsFor = (botKind: string): QuickStart[] =>
  botKind === 'company' ? COMPANY_KEYS.flatMap((key) => QUICK_STARTS.filter((q) => q.key === key)) : QUICK_STARTS

export const quickStartOf = (key: string): QuickStart | null => QUICK_STARTS.find((q) => q.key === key) ?? null
