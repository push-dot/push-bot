// fo-mobile features/chat utils/mentions.ts, mention-groups.ts (9d2047a4): an @ at the end of the draft opens the
// bookmarked postings, the uploaded files and the saved links, searched as fo-mobile searches them (초성 included).
import type { LinkKind } from '../../data/api/contract/types'
import { brandColor } from '../applications'
import { searchHangul } from '../hangul-search'
import { agoText } from '../me'
import { displayName } from './items'

/** `kind` is the attachment a pick stages: a posting, an uploaded file (`sources`) or a saved link. */
export type MentionKind = 'posting' | 'file' | 'link'
export type MentionItem = { id: string; kind: MentionKind; title: string; sub: string; mark: string; color: string }
export type MentionGroup = { title: string; items: MentionItem[] }

export type MentionPosting = { id: string; company: string; title: string; location: string }
export type MentionDoc = { id: string; fileName: string; size: number; createdAt: string; origin?: string }
export type MentionLink = { id: string; title: string; url: string; kind: LinkKind }
export type MentionSources = { postings: MentionPosting[]; docs: MentionDoc[]; links: MentionLink[] }

export const MENTION_GROUP_TITLES = { postings: '북마크 공고', docs: '마이 › 서류', links: '내 링크' } as const

const LINK_KIND_LABEL: Record<LinkKind, string> = { job: '공고', github: 'GitHub', portfolio: '포트폴리오', blog: '블로그', other: '기타' }
const DOC_AI_MADE = 'Bot으로 만듦'
const BYTES_PER_KB = 1000

const bareUrl = (url: string) => url.replace(/^https?:\/\//, '').replace(/\/$/, '')

// fo-mobile docSub keeps the aiMade branch; push-be's Source has no origin yet, so it waits for one.
const docSub = (d: MentionDoc, now: number) =>
  d.origin === 'AI' ? `${DOC_AI_MADE} · ${agoText(d.createdAt, now)}` : `${agoText(d.createdAt, now)} · ${Math.round(d.size / BYTES_PER_KB)}KB`

export const mentionGroups = (src: MentionSources, now: number): MentionGroup[] => [
  {
    title: MENTION_GROUP_TITLES.postings,
    items: src.postings.map((p) => ({
      id: p.id,
      kind: 'posting',
      title: p.title,
      sub: `${p.company} · ${p.location}`,
      mark: [...p.company][0] ?? '',
      color: brandColor(p.company),
    })),
  },
  {
    title: MENTION_GROUP_TITLES.docs,
    items: src.docs.map((d) => ({ id: d.id, kind: 'file', title: displayName(d.fileName), sub: docSub(d, now), mark: '', color: '' })),
  },
  {
    title: MENTION_GROUP_TITLES.links,
    items: src.links.map((l) => ({ id: l.id, kind: 'link', title: l.title, sub: `${LINK_KIND_LABEL[l.kind]} · ${bareUrl(l.url)}`, mark: '', color: '' })),
  },
]

/** The text typed after a trailing @, or null when the draft does not end in one. */
export const mentionQuery = (text: string): string | null => {
  const m = text.match(/(?:^|\s)@([^\s@]*)$/)
  return m ? (m[1] ?? '') : null
}

export const insertMention = (text: string, title: string) => text.replace(/@([^\s@]*)$/, `@${title} `)

/** The groups with the items that match, best first; a group left empty is dropped. */
export const filterMentions = (groups: MentionGroup[], query: string): MentionGroup[] =>
  groups.map((g) => ({ title: g.title, items: searchHangul(g.items, query, (i) => [i.title, i.sub]) })).filter((g) => g.items.length > 0)

/** fo-mobile MentionPopover: once something is typed, the first row is lit. */
export const firstMention = (groups: MentionGroup[], query: string): MentionItem | null => (query ? (groups[0]?.items[0] ?? null) : null)

export const mentionEmpty = (query: string) => `“${query}”에 맞는 항목이 없어요`
