import { avatarSrc, type CopySource, type CopyVersion, type ProfileDraftWire } from '../../domain/docs'
import { DomainError } from '../../domain/errors'
import type { ApiClient } from './client'
import { jobSourceUrl } from './jobs'

/** push-be `GET sources/:id`. */
export type SourceWire = { id: string; fileName: string; mimeType: string; size: number; status: string }
/** push-be `GET documents/:id`. */
export type DocumentWire = CopySource & { id: string; revision: number; status: string }
export type ProfileConversion = { documentId?: string; jobId?: string }

const encode = encodeURIComponent

// fo-mobile atDocumentRevision: a write names the revision it read; a stale one is tried once more at the revision the server names.
const atRevision = async <T>(api: ApiClient, id: string, write: (revision: number) => Promise<T>): Promise<T> => {
  const revision = (await api.get<DocumentWire>(`documents/${encode(id)}`)).revision
  try {
    return await write(revision)
  } catch (error) {
    const current = error instanceof DomainError && error.failure.code === 'REVISION_CONFLICT' ? Number(error.failure.details?.currentRevision) : Number.NaN
    if (!Number.isInteger(current) || current === revision) throw error
    return write(current)
  }
}

export const createDocsApi = (api: ApiClient) => {
  const archive = (id: string, revision: number) => api.post<DocumentWire>(`documents/${encode(id)}/archive`, { body: { expectedRevision: revision } })

  return {
    source: (id: string) => api.get<SourceWire>(`sources/${encode(id)}`),
    profileDraft: (id: string) => api.get<ProfileDraftWire>(`sources/${encode(id)}/profile-draft`),
    renameSource: (id: string, fileName: string) => api.patch<SourceWire>(`sources/${encode(id)}`, { body: { fileName } }),
    /** The profile made from a document or an uploaded file (fo-mobile convertDocumentProfile). */
    convert: (id: string) => api.post<ProfileConversion>(`documents/${encode(id)}/profile`, { body: {} }),
    /** push-be `GET ai/jobs/:id`: only its status matters here. */
    job: (id: string) => api.get<{ status: string }>(`ai/jobs/${encode(id)}`),
    me: () =>
      api.get<{
        displayName: string
        headline: string
        contact?: string | null
        avatarUrl?: string | null
        jobCategory?: string | null
        tenureYears?: number | null
      }>('me/profile'),
    links: () => api.get<{ kind: string; url: string }[]>('me/links'),
    /** push-be `GET materials/file/:id`: a file's page count, which `GET sources/:id` leaves out. */
    fileFacts: (id: string) => api.get<{ pageCount: number | null }>(`materials/file/${encode(id)}`),
    /** An avatar address on the API origin, or ''. */
    avatarOf: (url: string | null | undefined) => avatarSrc(url, api.urlOf('')),
    jobSourceUrl: (jobId: string) => jobSourceUrl(api, jobId),
    /** push-be `GET applications/:id`: the posting (`jobId`) a Push document was made for. */
    application: (id: string) => api.get<{ jobId: string; postingId?: string | null }>(`applications/${encode(id)}`),
    setBase: (id: string) => api.post<{ documentId: string }>(`documents/${encode(id)}/base-profile`, { body: {} }),
    document: (id: string) => api.get<DocumentWire>(`documents/${encode(id)}`),
    renameDocument: (id: string, title: string) =>
      atRevision(api, id, (revision) => api.patch<DocumentWire>(`documents/${encode(id)}`, { body: { expectedRevision: revision, title } })),
    latestVersion: async (id: string) =>
      (
        await api.envelope<{ data: (CopyVersion & { blocks?: { id: string; text: string; evidenceRefs?: unknown }[] })[] }>(
          'GET',
          `documents/${encode(id)}/versions`,
          { query: { limit: 1 } },
        )
      ).data[0],
    createDocument: (body: object) => api.post<DocumentWire>('documents', { body }),
    createVersion: (id: string, body: object) => api.post(`documents/${encode(id)}/versions`, { body }),
    archive,
  }
}

export type DocsApi = ReturnType<typeof createDocsApi>
