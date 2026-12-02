import { type Application, type ApplicationRow, rowOf } from '../domain/applications'
import { type ApplicationsPage, fetchApplicationsPage } from './api/applications'
import type { ApiClient } from './api/client'
import { postingLinks } from './links'

export type ApplicationItem = ApplicationRow & { appUrl: string; webUrl: string }

export type ApplicationsView = { epoch: number; rows: ApplicationItem[]; total: number; hasMore: boolean }

const itemOf = (a: Application): ApplicationItem => {
  const links = postingLinks(a.jobId)
  return { ...rowOf(a), appUrl: links.app, webUrl: links.web }
}

// Pages of one list, kept between view reads. A new epoch (pull to refresh) starts over from the first page.
export const createApplicationsFeed = (api: ApiClient) => {
  let epoch: number | null = null
  let items: Application[] = []
  let cursor: string | null = null
  let total: number | null = null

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
  })

  return {
    // A different person signed in or out: the next load starts over.
    clear: () => {
      epoch = null
      items = []
      cursor = null
      total = null
    },
    load: async (current: number) => {
      if (epoch !== current) {
        const page = await fetchApplicationsPage(api, null)
        items = []
        take(page)
        epoch = current
      }
      return view(current)
    },
    more: async (current: number) => {
      if (epoch === current && cursor !== null) take(await fetchApplicationsPage(api, cursor))
      return { ok: true }
    },
  }
}
