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

// Pages of one list, kept between view reads. A new epoch (pull to refresh) starts over from the first page.
export const createApplicationsFeed = (api: ApiClient) => {
  let epoch: number | null = null
  let items: Application[] = []
  let cursor: string | null = null
  let total: number | null = null
  let generation = 0 // bumped by clear(); a reply that started before it belongs to the previous person

  const take = (page: ApplicationsPage) => {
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
      const page = await fetchApplicationsPage(api, null)
      if (started !== generation) return load(current)
      items = []
      take(page)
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
    },
    load,
    more: async (current: number) => {
      if (epoch === current && cursor !== null) {
        const started = generation
        try {
          const page = await fetchApplicationsPage(api, cursor)
          if (started === generation) take(page)
        } catch {
          return { ok: false }
        }
      }
      return { ok: true }
    },
  }
}
