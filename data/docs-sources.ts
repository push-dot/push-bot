import { postingIdOf, sourceUrlOf } from '../domain/applications'
import {
  bodyOf,
  copyBody,
  copyVersionBody,
  DOC_COPY_FAILED,
  DOC_RENAME_FAILED,
  DOC_TO_PROFILE_FAILED,
  type DocPreview,
  type DocView,
  documentView,
  emptyBody,
  fileView,
  jobSettled,
  jobStopped,
  jobTenureLine,
  missingDoc,
  paperContact,
  previewReply,
  renamedFileName,
  SET_BASE_FAILED,
} from '../domain/docs'
import { DomainError } from '../domain/errors'
import type { DocsApi } from './api/docs'
import { postingLinks } from './links'

export type DocName = { found: boolean; title: string }
export type DocReply = { ok: boolean; error: string; id: string; jobId: string }

const done = (id = '', jobId = ''): DocReply => ({ ok: true, error: '', id, jobId })
const failed = (error: string): DocReply => ({ ok: false, error, id: '', jobId: '' })
const archived = (status: string) => status === 'ARCHIVED'
// A document the server says is gone, hidden from this person or unreadable is missing; a failure of the connection or the server is not an answer about the document.
const isMissing = (error: unknown) =>
  error instanceof DomainError && (error.failure.kind === 'notFound' || error.failure.kind === 'forbidden' || error.failure.kind === 'invalid')
// A part read beside the head: one the server cannot give leaves its part out; one that failed to arrive fails the read, so a poll keeps what it has and a first read can be tried again.
const orNull = <T>(read: Promise<T>) =>
  read.catch((error) => {
    if (isMissing(error)) return null
    throw error
  })

// Sources the doc viewer, its rename sheet and the 지원용 프로필 sheet call (fo-mobile docs/[id], docs/push/[id]).
export const createDocsSources = () => ({
  async docView(api: DocsApi, kind: string, id: string, jobId: string): Promise<DocView> {
    try {
      if (kind === 'file') {
        const source = await api.source(id)
        return fileView(id, source.fileName)
      }
      const doc = await api.document(id)
      if (archived(doc.status)) return missingDoc(kind, id)
      // The body, the name and the job are read beside the head; one that fails leaves its part empty rather than the whole screen.
      const [version, me, job, application] = await Promise.all([
        orNull(api.latestVersion(id)),
        api.me().catch(() => null),
        jobId === '' ? null : orNull(api.job(jobId)),
        doc.applicationId ? api.application(doc.applicationId).catch(() => null) : null,
      ])
      // A posting that cannot be read leaves the doc with its posting's actions but without 공고 보기.
      const postingId = application ? postingIdOf(application) : ''
      // An application with no posting (pasted or imported job) opens the original link in the browser, or has no 공고 보기.
      const sourceUrl = application && postingId === '' ? sourceUrlOf(application) : ''
      const posting = postingId ? postingLinks(postingId) : sourceUrl ? { app: '', web: sourceUrl } : null
      // fo-mobile ingestState: a job that is not read yet or not settled is still being made; one that cannot be read is not waited for.
      const making = jobId !== '' && job !== null && !jobSettled(job.status)
      const makeFailed = jobId !== '' && job !== null && jobStopped(job.status)
      const body = version ? bodyOf(version.content, version.blocks) : emptyBody
      const who = { name: me?.displayName ?? '', avatar: api.avatarOf(me?.avatarUrl), jobLine: jobTenureLine(me?.jobCategory, me?.tenureYears) }
      return documentView(id, doc.title, !!doc.applicationId, posting, making, makeFailed, who, {
        ...body,
        headline: body.headline || me?.headline || '',
      })
    } catch (error) {
      if (isMissing(error)) return missingDoc(kind, id)
      throw error
    }
  },

  // The name the rename sheet starts from: only the head is read, so a body or a job that fails to arrive cannot fail it.
  async docName(api: DocsApi, kind: string, id: string): Promise<DocName> {
    try {
      if (kind === 'file') return { found: true, title: fileView(id, (await api.source(id)).fileName).title }
      const doc = await api.document(id)
      return archived(doc.status) ? { found: false, title: '' } : { found: true, title: doc.title }
    } catch (error) {
      if (isMissing(error)) return { found: false, title: '' }
      throw error
    }
  },

  // The paper of a file. A draft the server refuses (400, 422) is a file it cannot read; anything else can be tried again.
  async docPreview(api: DocsApi, kind: string, id: string): Promise<DocPreview> {
    if (kind !== 'file') return previewReply('none')
    try {
      // The page count and the contact line are extras: one that fails leaves its part out, not the paper.
      const [draft, facts, me, links] = await Promise.all([
        api.profileDraft(id),
        api.fileFacts(id).catch(() => null),
        api.me().catch(() => null),
        api.links().catch(() => []),
      ])
      return previewReply('ready', draft, facts?.pageCount ?? 0, paperContact(me?.contact, links))
    } catch (error) {
      return previewReply(error instanceof DomainError && (error.failure.kind === 'invalid' || error.failure.kind === 'notFound') ? 'none' : 'failed')
    }
  },

  async setBaseDoc(api: DocsApi, id: string, onBased: () => void): Promise<DocReply> {
    try {
      await api.setBase(id)
      // fo-mobile drops its profile and document queries here; the materials list is read again.
      onBased()
      return done()
    } catch {
      return failed(SET_BASE_FAILED)
    }
  },

  async renameDoc(api: DocsApi, kind: string, id: string, next: string): Promise<DocReply> {
    try {
      if (kind === 'file') await api.renameSource(id, renamedFileName(next, (await api.source(id)).fileName))
      else await api.renameDocument(id, next)
      return done()
    } catch {
      return failed(DOC_RENAME_FAILED)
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
      return failed(DOC_COPY_FAILED)
    }
  },

  async convertDoc(api: DocsApi, id: string): Promise<DocReply> {
    try {
      const made = await api.convert(id)
      return made.documentId ? done(made.documentId, made.jobId) : failed(DOC_TO_PROFILE_FAILED)
    } catch {
      return failed(DOC_TO_PROFILE_FAILED)
    }
  },
})
