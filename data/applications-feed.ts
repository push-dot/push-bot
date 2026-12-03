import { type Application, type ApplicationRow, postingIdOf, rowOf } from '../domain/applications'
import { type ApplicationsPage, fetchApplicationsPage } from './api/applications'
import type { ApiClient } from './api/client'
import { jobsLinks, postingLinks } from './links'

export type ApplicationItem = ApplicationRow & { appUrl: string; webUrl: string }

export type ApplicationsView = { epoch: number; rows: ApplicationItem[]; total: number; hasMore: boolean; jobsAppUrl: string; jobsWebUrl: string }

const itemOf = (a: Application): ApplicationItem => {
  const postingId = postingIdOf(a)
  const links = postingId === '' ? { app: '', web: '' } : postingLinks(postingId)
  return { ...rowOf(a), appUrl: links.app, webUrl: links.web }
}

// Pages of one list, kept between view reads. A new epoch (pull to refresh, coming back to the tab) reads the list again
// from the first page, as far as the person had scrolled, so a refresh does not cut a long list down to its first page.
export const createApplicationsFeed = (api: ApiClient) => {
  let epoch: number | null = null
  let items: Application[] = []
  let cursor: string | null = null
  let total: number | null = null
  let generation = 0 // bumped by clear(); a reply that started before it belongs to the previous person
  let list = 0 // bumped each time the list is replaced; a next page that started before it belongs to the list it replaced

  const append = (page: ApplicationsPage) => {
    const seen = new Set(items.map((a) => a.id))
    items = items.concat(page.items.filter((a) => !seen.has(a.id)))
    cursor = page.nextCursor
    total = page.total
  }

  const view = (current: number): ApplicationsView => ({
    epoch: current,
    rows: items.map(itemOf),
    total: total ?? items.length,
    hasMore: cursor !== null,
    jobsAppUrl: jobsLinks().app,
    jobsWebUrl: jobsLinks().web,
  })

  const load = async (current: number): Promise<ApplicationsView> => {
    if (epoch !== current) {
      const started = generation
      const wanted = items.length
      const first = await fetchApplicationsPage(api, null)
      const pages = [first]
      let next = first.nextCursor
      let count = first.items.length
      while (next !== null && count < wanted) {
        const page = await fetchApplicationsPage(api, next)
        pages.push(page)
        // A page with no rows, or the cursor it was read with, would never end the loop.
        next = page.items.length === 0 || page.nextCursor === next ? null : page.nextCursor
        count += page.items.length
      }
      if (started !== generation) return load(current)
      items = []
      for (const page of pages) append(page)
      list += 1
      epoch = current
    }
    return view(current)
  }

  return {
    // A different person signed in or out: the next load starts over.
    clear: () => {
      generation += 1
      epoch = null
      items = []
      cursor = null
      total = null
      list += 1
    },
    load,
    more: async (current: number) => {
      if (epoch === current && cursor !== null) {
        const started = list
        try {
          const page = await fetchApplicationsPage(api, cursor)
          if (started === list) append(page)
        } catch {
          return { ok: false }
        }
      }
      return { ok: true }
    },
  }
}
