import type { ApiClient } from './client'
import type * as C from './contract/bot-contract'
import type { AppNotification, ListEnvelope, PostingWire } from './wire'

/** Bot endpoints of push-be. `id` is a bot id or `push`, the caller's Push Bot. Verbs already return `data`; list-like replies keep their envelope for `limit` and `page`. */
export const createBotsApi = (c: ApiClient) => ({
  list: (query?: { postingId?: string }) => c.envelope<C.BotList>('GET', 'bots', { query }),
  search: async (q: string) => (await c.envelope<{ data: C.BotSearch }>('GET', 'bots/search', { query: { q } })).data,
  get: (id: string) => c.get<C.BotDetail>(`bots/${id}`),
  /** An existing bot for the posting's company comes back as the same bot; the caller finds it by postingId in the list. */
  create: (body: C.CreateBotBody) => c.post<C.Bot>('bots', { body }),
  update: (id: string, body: C.UpdateBotBody) => c.patch<C.Bot>(`bots/${id}`, { body }),
  remove: (id: string) => c.delete(`bots/${id}`),
  markRead: (id: string) => c.post<{ readAt: string }>(`bots/${id}/read`),
  revokeSite: (id: string, host: string) => c.delete(`bots/${id}/site-grants/${encodeURIComponent(host)}`),
  linkPreview: (url: string) => c.post<C.LinkPreview>('bots/link-preview', { body: { url } }),
  schedules: (id: string) => c.get<C.BotSchedule[]>(`bots/${id}/schedules`),
  createSchedule: (id: string, body: C.CreateBotScheduleBody) => c.post<C.BotSchedule>(`bots/${id}/schedules`, { body }),
  updateSchedule: (id: string, scheduleId: string, body: C.UpdateBotScheduleBody) => c.patch<C.BotSchedule>(`bots/${id}/schedules/${scheduleId}`, { body }),
  removeSchedule: (id: string, scheduleId: string) => c.delete(`bots/${id}/schedules/${scheduleId}`),
  searchPostings: (q: string, limit: number) => c.envelope<ListEnvelope<PostingWire>>('GET', 'postings', { query: { q, limit } }),
  /** `source=bot` keeps the notifications the bots raised (push-be #490 filter). */
  notifications: (limit: number) => c.envelope<ListEnvelope<AppNotification>>('GET', 'me/notifications', { query: { source: 'bot', limit } }),
  readNotifications: (ids: string[]) => c.post('me/notifications/read', { body: { ids } }),
})

export type BotsApi = ReturnType<typeof createBotsApi>
