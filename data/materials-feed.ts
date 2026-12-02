import { type MaterialsView, type MaterialTab, materialsView, mergePages } from '../domain/materials'
import type { MaterialsPage } from './api/contract/bot-contract'
import type { MaterialsApi } from './api/materials'
import { postingsLinks } from './links'

// One list's pages, kept between view reads: a new query or epoch starts over from the first page,
// and "더 보기" fetches only the next page. A failed read throws, so the screen keeps the list it has.
export const createMaterialsFeed = (api: MaterialsApi, now: () => Date) => {
  let key: string | null = null
  let page: MaterialsPage | null = null
  let generation = 0 // bumped by clear(); a reply that started before it belongs to the previous person

  const keyOf = (tab: string, q: string, epoch: number) => `${tab}|${q.trim()}|${epoch}`
  const queryOf = (tab: string, q: string) => ({ tab: tab as MaterialTab, q: q.trim() || undefined })
  // The `all` tab shows a preview of each section and has no next page.
  const cursorOf = (tab: string) => (tab === 'all' ? null : (page?.sections[0]?.nextCursor ?? null))

  const view = (tab: string, q: string): MaterialsView => {
    const v = materialsView(page ?? { counts: { doc: 0, bookmark: 0, link: 0 }, sections: [] }, tab as MaterialTab, q, now())
    return v.state === 'empty' && v.action === 'browse' ? { ...v, appUrl: postingsLinks().app, webUrl: postingsLinks().web } : v
  }

  const load = async (tab: string, q: string, epoch: number): Promise<MaterialsView> => {
    const wanted = keyOf(tab, q, epoch)
    if (key !== wanted) {
      const started = generation
      const first = await api.list(queryOf(tab, q))
      if (started !== generation) return load(tab, q, epoch)
      page = first
      key = wanted
    }
    return view(tab, q)
  }

  return {
    clear: () => {
      generation += 1
      key = null
      page = null
    },
    load,
    more: async (tab: string, q: string, epoch: number) => {
      const cursor = cursorOf(tab)
      if (key !== keyOf(tab, q, epoch) || page === null || cursor === null) return { ok: true }
      const started = generation
      try {
        const next = await api.list({ ...queryOf(tab, q), cursor })
        if (started === generation && page !== null) page = mergePages([page, next])
        return { ok: true }
      } catch {
        return { ok: false }
      }
    },
  }
}
