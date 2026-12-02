// Settings copy and rules, as fo-mobile's features/my/constants.ts, features/consent and features/auth/utils/legal.ts spell them.

export const LANGS = [
  { key: 'ko', label: '한국어' },
  { key: 'en', label: 'English' },
] as const

export const THEMES = [
  { key: 'light', label: '라이트' },
  { key: 'dark', label: '다크' },
  { key: 'system', label: '시스템' },
] as const

export const PICK_TITLES = {
  locale: '언어',
  theme: '테마',
  tone: 'Bot이 어떤 말투로 쓸까요?',
  access: 'Bot이 어떻게 실행할까요?',
} as const

export const themeRowLabel = (label: string) => `${label} 테마`
export const toneRowLabel = (label: string) => `말투 ${label}`

export const MARKETING_COPY = { label: '혜택·이벤트 알림', sub: '할인, 이벤트, 새 기능 소식을 보내 드려요' } as const
export const REFERENCE_COPY = { label: '참고 데이터 제공', sub: 'Bot을 쓰려면 켜 두어야 해요' } as const
export const READ_FILES_COPY = { key: 'allowAiReadMyFiles', label: '내 자료 읽기 허용' } as const
export const AGENT_COPY = {
  title: 'Bot',
  note: '마이 › 서류와 북마크 공고를 Bot이 읽어서 이력서를 고쳐요. 끄면 매번 직접 첨부해야 해요.',
} as const
export const GENERAL_COPY = { title: '일반', note: '앱 화면과 Bot 답변 언어가 함께 바뀌어요.' } as const

export const FAILED = {
  marketing: '알림 수신 설정을 바꾸지 못했어요',
  reference: '동의를 바꾸지 못했어요',
  memoryUpdate: '기억을 고치지 못했어요',
  memoryRemove: '기억을 지우지 못했어요',
} as const
export const RETRY_BODY = '잠시 뒤에 다시 해 주세요.'
export const failedText = (title: string) => `${title}. ${RETRY_BODY}`

/** `2026년 11월 9일, Push 혜택·이벤트 알림을 받기로 했어요`; the server's time when it sends one, else now. */
export const marketingResult = (on: boolean, iso: string | null, now: Date) => {
  const at = iso ? new Date(iso) : now
  const d = Number.isNaN(at.getTime()) ? now : at
  return `${d.getFullYear()}년 ${d.getMonth() + 1}월 ${d.getDate()}일, Push 혜택·이벤트 알림을 ${on ? '받기로' : '받지 않기로'} 했어요`
}

export type LegalOperator =
  | { kind: 'individual'; displayName: string; contactEmail: string }
  | {
      kind: 'business'
      tradeName: string
      representative: string
      businessNumber: string
      mailOrderNumber: string
      address: string
      phone: string
      contactEmail: string
    }

// push-fe packages/shared/src/legal/operator.ts LEGAL_OPERATOR.
export const LEGAL_OPERATOR: LegalOperator = {
  kind: 'business',
  tradeName: '데브씨와이준',
  representative: '채영준',
  businessNumber: '488-29-02010',
  mailOrderNumber: '제2026-서울강서-3512호',
  address: '서울특별시 강서구 초록마을로 9-8 401호',
  phone: '010-5913-6475',
  contactEmail: 'support@push.devcyjoon.tech',
}

export const SUPPORT_MAIL = `mailto:${LEGAL_OPERATOR.contactEmail}`
export const SUPPORT_LABEL = '고객센터'
export const LEGAL_LABEL = '약관 및 정책'
export const BUSINESS_TITLE = '사업자 정보'

export const businessLines = (op: LegalOperator): string[] =>
  op.kind === 'business'
    ? [
        `상호 ${op.tradeName}`,
        `대표자 ${op.representative}`,
        `사업자등록번호 ${op.businessNumber}`,
        `통신판매업 신고번호 ${op.mailOrderNumber}`,
        `주소 ${op.address}`,
        `대표전화 ${op.phone}`,
        `이메일 ${op.contactEmail}`,
      ]
    : []

export const OPERATOR_PREFIX = ' · 운영자 '
export const OPERATOR_DOCUMENTS: readonly string[] = ['termsOfService', 'privacyPolicy']

/** The line under a document's title: its effective date, and an individual operator's name on the two operator documents. */
export const legalSubtitle = (kind: string, effective: string, op: LegalOperator = LEGAL_OPERATOR) =>
  OPERATOR_DOCUMENTS.includes(kind) && op.kind === 'individual' ? `${effective}${OPERATOR_PREFIX}${op.displayName}` : effective
