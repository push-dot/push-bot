import type { Intent } from '../../data/api/contract/bot-contract'
import type { QsItem } from './items'

// fo-mobile features/chat utils/quick-start-start.ts and constants.ts QS_PROMPT (9d2047a4): what a quick start sends as the first message.
export type QsInput = { picked: QsItem[]; url: string; chips: string[]; option: boolean; doc: string; documentId: string; task: string; custom: string }

export type Sent = { title: string; message: string; intent: Intent; documentId: string }

export const CALENDAR_TASKS = ['이번 주 정리하기', '마감일 넣기', '면접·커피챗 잡기', '준비 알림 만들기']

const CALENDAR_ASKS: Record<string, [string, string]> = {
  '마감일 넣기': ['마감일 넣기', '북마크한 공고의 마감일을 캘린더에 넣어 주세요'],
  '면접·커피챗 잡기': ['면접·커피챗 잡기', '면접과 커피챗 일정을 캘린더에 잡아 주세요'],
  '준비 알림 만들기': ['준비 알림 만들기', '다가오는 일정마다 준비할 일을 알림으로 만들어 주세요'],
}

const HANGUL_FIRST = 0xac00
const HANGUL_LAST = 0xd7a3
const JONG_COUNT = 28

/** 을/를 by the last syllable's final consonant. */
export const eulReul = (word: string) => {
  const code = word.charCodeAt(word.length - 1)
  const closed = code >= HANGUL_FIRST && code <= HANGUL_LAST && (code - HANGUL_FIRST) % JONG_COUNT !== 0
  return `${word}${closed ? '을' : '를'}`
}

const URL_LIKE = /^https?:\/\/\S+\.\S+/

const host = (url: string) => url.replace(/^https?:\/\//, '').split(/[/?#]/)[0] ?? url

const sent = (title: string, message: string, intent: Intent, documentId = ''): Sent => ({ title, message, intent, documentId })

const topicOf = (i: QsInput) => i.custom.trim() || i.picked[0]?.title || ''

const STARTS: Record<string, (i: QsInput) => Sent | null> = {
  link: (i) =>
    URL_LIKE.test(i.url.trim())
      ? sent(`${host(i.url)} 공고 맞춤`, `${i.url.trim()} 공고에 맞춰 ${eulReul(i.doc)} 고쳐 주세요`, 'match_posting', i.documentId)
      : null,
  match: (i) =>
    i.chips.length
      ? sent(
          '나에게 맞는 공고',
          `${i.chips.join(' · ')} 조건으로 공고를 찾아 주세요${i.option ? '. 적합도 7점 이상인 공고만 보여 주세요' : ''}`,
          'find_postings',
          i.documentId,
        )
      : null,
  gap: (i) => {
    const job = i.picked[0]
    return job ? sent(`${job.over} 부족한 점`, `${job.over} ${job.title} 공고 요건에 비해 내 프로필에서 부족한 점을 알려 주세요`, 'gaps', i.documentId) : null
  },
  fit: (i) => {
    const job = i.picked[0]
    return job ? sent(`${job.over} 적합도`, `${job.over} ${job.title} 공고와 내 프로필을 비교해서 적합도와 부족한 점을 알려 주세요`, 'fit', i.documentId) : null
  },
  boost: (i) => {
    const job = i.picked[0]
    return job && i.doc ? sent(`${job.over} 점수 올리기`, `${job.over} ${job.title} 공고에 맞춰 ${i.doc} 점수를 올려 주세요`, 'boost', i.documentId) : null
  },
  deadline: () => sent('마감 임박 공고 정리', '북마크한 공고 중 일주일 안에 마감되는 공고와 준비할 일을 알려 주세요', 'deadline_postings'),
  status: (i) =>
    i.picked.length
      ? sent('지원 현황 정리', `${i.picked.map((p) => p.over).join(', ')} 지원 현황을 정리하고 다음에 할 일을 알려 주세요`, 'applications')
      : null,
  calendar: (i) => {
    const [title, ask] = CALENDAR_ASKS[i.task] ?? ['이번 주 일정 정리', '이번 주 일정을 정리해 주세요']
    return sent(title, `${i.task}: ${ask}`, 'calendar')
  },
  hub: (i) =>
    i.picked.length
      ? sent('허브 프로필 다듬기', `허브 프로필의 ${eulReul(i.picked.map((p) => p.title).join(', '))} 다듬어 주세요`, 'hub_profile', i.documentId)
      : null,
  exp: (i) => {
    const topic = topicOf(i)
    return topic ? sent(`${topic} 프로젝트`, `${topic}을 보여 줄 작은 프로젝트를 기획해 주세요`, 'experience', i.documentId) : null
  },
  reply: (i) => {
    const offer = i.picked[0]
    return offer ? sent(`${offer.title} 님 제안 답장`, `${offer.title} 님의 제안 “${offer.body}”에 보낼 답장 초안을 써 주세요`, 'offer_reply') : null
  },
  coffee: (i) => {
    const who = i.picked[0]
    return who ? sent(`${who.title} 님께 커피챗`, `${who.title} 님에게 보낼 커피챗 제안 글을 써 주세요`, 'coffee_chat') : null
  },
  post: (i) => {
    const topic = topicOf(i)
    return topic ? sent(topic, `“${topic}” 커리어 글 초안을 써 주세요`, 'career_post') : null
  },
}

export const startOf = (key: string, input: QsInput): Sent | null => STARTS[key]?.(input) ?? null

export const NO_INPUT: QsInput = { picked: [], url: '', chips: [], option: false, doc: '', documentId: '', task: '', custom: '' }

const LINK = /^https?:\/\/\S+$/

/** fo-mobile copiedLink: what the clipboard holds when it is one web address, else "". */
export const copiedLink = (text: string) => {
  const trimmed = text.trim()
  return LINK.test(trimmed) ? trimmed : ''
}

export const withoutScheme = (url: string) => url.replace(/^https?:\/\//, '')
