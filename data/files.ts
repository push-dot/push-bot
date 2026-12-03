import { fileNameOf, pdfName } from '../domain/files'
import type { ApiClient } from './api/client'

// A file a chat or a material hands to the share sheet (fo-mobile features/chat `SharedFile` and `ArtifactFile`).
export type ShareTarget =
  | { kind: 'artifact'; url: string; name: string }
  | { kind: 'source'; id: string; name: string }
  | { kind: 'profile'; name: string; photo: boolean }
  | { kind: 'document'; id: string; name: string }

export type SavedFile = { path: string; name: string }

export type FilesFs = { mkdir(path: string): Promise<void>; rm(path: string): Promise<void>; readdir(path: string): Promise<string[]> }

export type FilesDeps = { api: ApiClient; apiBase: string; nextId: () => string }

export const SHARE_DIR = 'app:/cache/share'

/** push-be `GET documents/:id`: the version to export is the finalized one, else the latest. */
type DocumentHead = { title: string; finalizedVersionId: string | null; latestVersionId: string | null }

export class UnsupportedDownload extends Error {}

// fo-mobile `artifactResponse`: a downloadUrl is relative to /api/v1 or an absolute URL under it.
// shortcut: another origin is refused, as the app's net.fetch grant names only the API; grant it if push-be ever links one.
export const apiPathOf = (downloadUrl: string, apiBase: string) => {
  if (downloadUrl.trim() === '') throw new UnsupportedDownload('no download url')
  const base = new URL(apiBase)
  const basePath = base.pathname.replace(/\/+$/, '')
  const absolute = /^[a-z][a-z\d+.-]*:/i.test(downloadUrl)
  const url = new URL(absolute ? downloadUrl : downloadUrl.replace(/^\/+/, ''), `${base.origin}${basePath}/`)
  if (url.origin !== base.origin || !url.pathname.startsWith(`${basePath}/`)) throw new UnsupportedDownload(downloadUrl)
  return { path: url.pathname.slice(basePath.length + 1), query: Object.fromEntries(url.searchParams) }
}

const ignore = () => undefined

/** Sign-out and account deletion: what this account handed the share sheet, from this launch or an earlier one. */
export const clearShared = async (fs: FilesFs) => {
  for (const folder of await fs.readdir(SHARE_DIR).catch((): string[] => [])) {
    const dir = `${SHARE_DIR}/${folder}`
    for (const name of await fs.readdir(dir).catch((): string[] => [])) await fs.rm(`${dir}/${name}`).catch(ignore)
    await fs.rm(dir).catch(ignore)
  }
}

// Each save gets its own folder, so the share sheet shows the file under the person's own name.
export const createFiles = ({ api, apiBase, nextId }: FilesDeps) => {
  let last: string | null = null

  const download = async (fs: FilesFs, path: string, query: Record<string, string>, name: string): Promise<SavedFile> => {
    // shortcut: the previous share's copy is removed on the next save, as the sheet does not say when it is done.
    if (last) {
      const folder = last.slice(0, last.lastIndexOf('/'))
      await fs.rm(last).catch(ignore)
      await fs.rm(folder).catch(ignore)
    }
    const folder = `${SHARE_DIR}/${nextId()}`
    await fs.mkdir(SHARE_DIR).catch(ignore)
    await fs.mkdir(folder)
    const target = `${folder}/${fileNameOf(name)}`
    await api.raw('GET', path, { query, exactBodyTo: target })
    last = target
    return { path: target, name: fileNameOf(name) }
  }

  const save = async (fs: FilesFs, t: ShareTarget): Promise<SavedFile> => {
    switch (t.kind) {
      case 'artifact': {
        const { path, query } = apiPathOf(t.url, apiBase)
        return download(fs, path, query, t.name)
      }
      case 'source':
        return download(fs, `sources/${encodeURIComponent(t.id)}/content`, {}, t.name)
      case 'profile':
        return download(fs, 'me/profile/pdf', t.photo ? { photo: '1' } : {}, pdfName(t.name))
      case 'document': {
        const doc = await api.get<DocumentHead>(`documents/${encodeURIComponent(t.id)}`)
        const version = doc.finalizedVersionId ?? doc.latestVersionId
        if (!version) throw new UnsupportedDownload(`document ${t.id} has no version`)
        const path = `documents/${encodeURIComponent(t.id)}/versions/${encodeURIComponent(version)}/export`
        return download(fs, path, { format: 'PDF' }, pdfName(t.name || doc.title))
      }
    }
  }

  return { save }
}

export type Files = ReturnType<typeof createFiles>
