import { type Application, appliedOnly } from '../../domain/applications'
import type { ApiClient } from './client'

export const APPLICATIONS_PAGE_SIZE = 50

type PageInfo = { nextCursor: string | null; hasMore: boolean; total?: number }
type ApplicationsReply = { data: Application[]; page: PageInfo }

export type ApplicationsPage = { items: Application[]; nextCursor: string | null; total: number | null }

// GET applications?applied=true, the same query fo-mobile's 지원한 공고 list sends.
export const fetchApplicationsPage = async (api: ApiClient, cursor: string | null): Promise<ApplicationsPage> => {
  const reply = await api.envelope<ApplicationsReply>('GET', 'applications', {
    query: { limit: APPLICATIONS_PAGE_SIZE, applied: true, cursor },
  })
  const { hasMore, nextCursor, total } = reply.page
  return { items: appliedOnly(reply.data), nextCursor: hasMore ? nextCursor : null, total: total ?? null }
}
