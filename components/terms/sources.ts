import type { Result, Sources } from '../../app.contract.d.ts'
import { legalSubtitle } from '../../domain/settings-copy'
import { structure } from './blocks'
import documents from './documents.json'

type Key = keyof typeof documents.documents

// Shipped text, no network: the login terms screen and the me tab both read it through the same TermsDocument.
export const termsSources = {
  termsDocument: ([kind]): Result<'termsDocument'> => {
    const doc = documents.documents[kind as Key] ?? documents.documents.termsOfService
    return {
      title: doc.title,
      effective: legalSubtitle(kind, doc.effective),
      ...structure(doc.blocks),
    }
  },
} satisfies Partial<Sources>
