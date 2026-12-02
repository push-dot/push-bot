import { paletteOf } from '../domain/bots/palette'
import { DomainError } from '../domain/errors'
import { type BotChoice, CITED, deleteCopy, detailView, type MaterialDetailView, RESTORE_FAILED } from '../domain/materials'
import type { MaterialKind } from './api/contract/bot-contract'
import type { LinkKind } from './api/contract/types'
import type { MaterialsApi } from './api/materials'
import { postingLinks } from './links'

export type Reply = { ok: boolean; error: string }

const failed = (error: unknown, fallback: string): Reply => ({
  ok: false,
  error: error instanceof DomainError && error.failure.kind === 'conflict' ? CITED : fallback,
})

const kindOf = (kind: string) => kind as MaterialKind

// Sources the Contract calls. Reads answer a view the screen draws as is; writes answer {ok, error} with the copy to show.
export const createMaterialsSources = (now: () => Date) => ({
  async materialDetail(api: MaterialsApi, kind: string, id: string): Promise<MaterialDetailView> {
    try {
      const detail = await api.get(kindOf(kind), id)
      // A posting opens in the Push app first and on the web otherwise; a link is only an address.
      const posting = detail.kind === 'posting' ? postingLinks(detail.id) : null
      return detailView(detail, kindOf(kind), id, now(), detail.kind === 'link' ? detail.url : (posting?.web ?? ''), posting?.app ?? '')
    } catch {
      return detailView(null, kindOf(kind), id, now())
    }
  },

  async removeMaterial(api: MaterialsApi, kind: string, id: string, title: string): Promise<Reply> {
    try {
      await api.remove(kindOf(kind), id)
      return { ok: true, error: '' }
    } catch (error) {
      return failed(error, deleteCopy(kindOf(kind), title).failed)
    }
  },

  async restoreMaterial(api: MaterialsApi, kind: string, id: string): Promise<Reply> {
    try {
      await api.restore(kindOf(kind), id)
      return { ok: true, error: '' }
    } catch {
      return { ok: false, error: RESTORE_FAILED }
    }
  },

  async addLink(api: MaterialsApi, url: string, kind: string): Promise<Reply> {
    try {
      await api.addLink({ url, kind: (kind || undefined) as LinkKind | undefined, aiRead: true })
      return { ok: true, error: '' }
    } catch {
      return { ok: false, error: '링크를 추가하지 못했어요' }
    }
  },

  async botChoices(api: MaterialsApi): Promise<BotChoice[]> {
    const bots = await api.bots()
    return bots.map((b) => ({
      id: b.kind === 'push' ? 'push' : b.id,
      name: b.displayName,
      kind: b.kind,
      color: b.color ?? '',
      ...paletteOf(b.kind === 'push' || b.color === null ? 'push' : b.color),
    }))
  },
})
