import {
  copyBody,
  copyVersionBody,
  DOC_COPY_COPY,
  DOC_RENAME_COPY,
  DOC_TO_PROFILE_COPY,
  type DocView,
  documentView,
  fileView,
  missingDoc,
  renamedFileName,
} from '../domain/docs'
import type { DocsApi } from './api/docs'

export type DocReply = { ok: boolean; error: string; id: string }

const done = (id = ''): DocReply => ({ ok: true, error: '', id })
const failed = (error: string): DocReply => ({ ok: false, error, id: '' })
const archived = (status: string) => status === 'ARCHIVED'

// Sources the doc viewer, its rename sheet and the 지원용 프로필 sheet call (fo-mobile docs/[id], docs/push/[id]).
export const createDocsSources = () => ({
  async docView(api: DocsApi, kind: string, id: string): Promise<DocView> {
    try {
      if (kind === 'file') {
        const source = await api.source(id)
        // fo-mobile shows 미리보기는 곧 볼 수 있어요 when the draft cannot be read, so a failed draft is not a failed screen.
        const draft = await api.profileDraft(id).catch(() => null)
        return fileView(id, source.fileName, draft)
      }
      const doc = await api.document(id)
      return archived(doc.status) ? missingDoc(kind, id) : documentView(id, doc.title)
    } catch {
      return missingDoc(kind, id)
    }
  },

  async renameDoc(api: DocsApi, kind: string, id: string, next: string): Promise<DocReply> {
    try {
      if (kind === 'file') await api.renameSource(id, renamedFileName(next, (await api.source(id)).fileName))
      else await api.renameDocument(id, next)
      return done()
    } catch {
      return failed(DOC_RENAME_COPY.failed)
    }
  },

  // fo-mobile duplicateDocument: a new document from the old one's head, then the latest version copied in; a copy whose version failed is archived.
  async duplicateDoc(api: DocsApi, id: string): Promise<DocReply> {
    try {
      const source = await api.document(id)
      const version = await api.latestVersion(id)
      const made = await api.createDocument(copyBody(source))
      if (version?.content) {
        try {
          await api.createVersion(made.id, copyVersionBody(made.revision, version))
        } catch (error) {
          await api.archive(made.id, made.revision).catch(() => undefined)
          throw error
        }
      }
      return done(made.id)
    } catch {
      return failed(DOC_COPY_COPY.failed)
    }
  },

  async convertDoc(api: DocsApi, id: string): Promise<DocReply> {
    try {
      const made = await api.convert(id)
      return made.documentId ? done(made.documentId) : failed(DOC_TO_PROFILE_COPY.failed)
    } catch {
      return failed(DOC_TO_PROFILE_COPY.failed)
    }
  },
})
