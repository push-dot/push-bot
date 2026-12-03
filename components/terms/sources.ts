import type { Result, Sources } from '../../app.contract.d.ts'
import { legalSubtitle } from '../../domain/settings-copy'
import { keepHangulWords } from '../../domain/text'
import { structure, type TermsBlock } from './blocks'
import documents from './documents.json'

type Key = keyof typeof documents.documents

// The body text breaks lines only between Korean words, as fo-mobile's; titles, headings and table names are short.
const wholeWords = (b: TermsBlock): TermsBlock => ({
  ...b,
  text: keepHangulWords(b.text),
  items: b.items.map((i) => ({ ...i, text: keepHangulWords(i.text) })),
  rows: b.rows.map((r) => ({ ...r, details: r.details.map(keepHangulWords) })),
})

const withWholeWords = ({ intro, articles }: ReturnType<typeof structure>) => ({
  intro: intro.map(wholeWords),
  articles: articles.map((a) => ({ ...a, blocks: a.blocks.map(wholeWords) })),
})

// Shipped text, no network: the login terms screen and the me tab both read it through the same TermsDocument.
export const termsSources = {
  termsDocument: ([kind]): Result<'termsDocument'> => {
    const doc = documents.documents[kind as Key] ?? documents.documents.termsOfService
    return {
      title: doc.title,
      effective: legalSubtitle(kind, doc.effective),
      ...withWholeWords(structure(doc.blocks)),
    }
  },
} satisfies Partial<Sources>
