// fo-mobile features/chat utils/mentions.ts (9d2047a4): an @ at the end of the draft opens the list of bookmarked postings.
export type MentionItem = { id: string; title: string; sub: string; mark: string; color: string }

/** The text typed after a trailing @, or null when the draft does not end in one. */
export const mentionQuery = (text: string): string | null => {
  const m = text.match(/(?:^|\s)@([^\s@]*)$/)
  return m ? (m[1] ?? '') : null
}

export const insertMention = (text: string, title: string) => text.replace(/@([^\s@]*)$/, `@${title} `)

export const startMention = (text: string) => (text && !/\s$/.test(text) ? `${text} @` : `${text}@`)

// shortcut: a plain substring match, not fo-mobile's Hangul initial-consonant search; upgrade when users ask for 초성 search.
export const filterMentions = (items: MentionItem[], query: string) => {
  const q = query.toLowerCase()
  return q === '' ? items : items.filter((i) => `${i.title} ${i.sub}`.toLowerCase().includes(q))
}

export const mentionEmpty = (query: string) => `“${query}”에 맞는 항목이 없어요`
