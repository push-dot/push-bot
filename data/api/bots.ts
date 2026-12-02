import type { ApiClient } from './client'
import type * as C from './contract/bot-contract'
import type { AppNotification, DataEnvelope, ListEnvelope, PostingWire } from './wire'

const unwrap = async <T>(p: Promise<DataEnvelope<T>>) => (await p).data

/** Bot endpoints of push-be. `id` is a bot id or `push`, the caller's Push Bot. */
export const createBotsApi = (c: ApiClient) => ({
  list: (query?: { postingId?: string }) => c.get<C.BotList>('bots', { query }),
  search: async (q: string) => (await c.get<{ data: C.BotSearch }>('bots/search', { query: { q } })).data,
  get: (id: string) => unwrap(c.get<DataEnvelope<C.BotDetail>>(`bots/${id}`)),
  /** An existing bot for the posting's company comes back as the same bot; the caller finds it by postingId in the list. */
  create: (body: C.CreateBotBody) => unwrap(c.post<DataEnvelope<C.Bot>>('bots', { body })),
  update: (id: string, body: C.UpdateBotBody) => unwrap(c.patch<DataEnvelope<C.Bot>>(`bots/${id}`, { body })),
  remove: (id: string) => c.delete<void>(`bots/${id}`),
  markRead: (id: string) => unwrap(c.post<DataEnvelope<{ readAt: string }>>(`bots/${id}/read`)),
  revokeSite: (id: string, host: string) => c.delete<void>(`bots/${id}/site-grants/${encodeURIComponent(host)}`),
  linkPreview: (url: string) => unwrap(c.post<DataEnvelope<C.LinkPreview>>('bots/link-preview', { body: { url } })),
  schedules: (id: string) => unwrap(c.get<DataEnvelope<C.BotSchedule[]>>(`bots/${id}/schedules`)),
  createSchedule: (id: string, body: C.CreateBotScheduleBody) => unwrap(c.post<DataEnvelope<C.BotSchedule>>(`bots/${id}/schedules`, { body })),
  updateSchedule: (id: string, scheduleId: string, body: C.UpdateBotScheduleBody) =>
    unwrap(c.patch<DataEnvelope<C.BotSchedule>>(`bots/${id}/schedules/${scheduleId}`, { body })),
  removeSchedule: (id: string, scheduleId: string) => c.delete<void>(`bots/${id}/schedules/${scheduleId}`),
  searchPostings: (q: string, limit: number) => c.get<ListEnvelope<PostingWire>>('postings', { query: { q, limit } }),
  /** `source=bot` keeps the notifications the bots raised (push-be #490 filter). */
  notifications: (limit: number) => c.get<ListEnvelope<AppNotification>>('me/notifications', { query: { source: 'bot', limit } }),
  readNotifications: (ids: string[]) => c.post<void>('me/notifications/read', { body: { ids } }),
})

export type BotsApi = ReturnType<typeof createBotsApi>
