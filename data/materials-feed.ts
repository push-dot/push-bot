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
  let latest = '' // the list read last asked for; a reply to an earlier question is not kept over it

  const keyOf = (tab: string, q: string, epoch: number) => `${tab}|${q.trim()}|${epoch}`
  const queryOf = (tab: string, q: string) => ({ tab: tab as MaterialTab, q: q.trim() || undefined })
  // The `all` tab shows a preview of each section and has no next page.
  const cursorOf = (tab: string) => (tab === 'all' ? null : (page?.sections[0]?.nextCursor ?? null))

  const view = (tab: string, q: string, of: MaterialsPage | null = page): MaterialsView => {
    const v = materialsView(of ?? { counts: { doc: 0, bookmark: 0, link: 0 }, sections: [] }, tab as MaterialTab, q, now())
    return v.state === 'empty' && v.action === 'browse' ? { ...v, appUrl: postingsLinks().app, webUrl: postingsLinks().web } : v
  }

  const load = async (tab: string, q: string, epoch: number): Promise<MaterialsView> => {
    const wanted = keyOf(tab, q, epoch)
    latest = wanted
    if (key !== wanted) {
      const started = generation
      const first = await api.list(queryOf(tab, q))
      if (started !== generation) return load(tab, q, epoch)
      // A faster tab switch has asked another question since: this answer is for that one's predecessor and does not replace its page.
      if (latest !== wanted) return view(tab, q, first)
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
      const shown = page
      try {
        const next = await api.list({ ...queryOf(tab, q), cursor })
        // Only the page it was asked for takes the next one: a list read since replaced it.
        if (started === generation && page === shown && page !== null) page = mergePages([page, next])
        return { ok: true }
      } catch {
        return { ok: false }
      }
    },
  }
}
