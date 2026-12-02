import { type BotRow, botRow, dateOf, homeView, pollMsOf, toBot, toBots } from '../../domain/bots/bot'
import { POSTING_SEARCH_LIMIT, SEARCH_EMPTY, T } from '../../domain/bots/copy'
import { asLink, colorA11y, limitCopy, linkResult, type PostingRow, postingRow } from '../../domain/bots/create'
import { botErrorCopy, okReply, type Reply, replyOf } from '../../domain/bots/errors'
import { bellLabel, notificationRows, unreadCount } from '../../domain/bots/notifications'
import { BOT_COLORS, paletteOf } from '../../domain/bots/palette'
import { type AllowedSite, companyNames, type ProfileRow, profileGroups, toProfile } from '../../domain/bots/profile'
import { type ScheduleDraft, scheduleBody, scheduleRow, scheduleSaveError } from '../../domain/bots/schedules'
import { DomainError } from '../../domain/errors'
import type { Sources } from '../../app.contract.d.ts'
import { servicesFor } from '../../data/runtime'
import type { BotColor, BotSearch } from '../../data/api/contract/bot-contract'
import { postingLinks } from '../../data/links'
import type { Services } from '../../data/services'

type NotificationRowWithLinks = ReturnType<typeof notificationRows>[number] & { appUrl: string; webUrl: string }
const NOTIFICATION_LIMIT = 50

const swatches = BOT_COLORS.map((name, index) => ({ name, ...paletteOf(name), a11y: colorA11y(index) }))

const linkStrings = (postingId: string) => {
  const { app, web } = postingLinks(postingId)
  return { appUrl: app, webUrl: web }
}

const emptyRow: BotRow = {
  id: '',
  name: '',
  push: false,
  mascot: 'idle',
  unreadDot: false,
  line: '',
  time: '',
  a11y: '',
  muted: false,
  revision: 0,
  ...paletteOf('gray'),
}

const failed = (error: unknown) => {
  if (error instanceof DomainError && error.failure.kind === 'unauthorized') throw error
  return true
}

/** Bot screens' data sources. Every read answers `loaded`/`failed` so the view shows loading, error and retry itself. */
export const createBotSources = (services: Services, now: () => Date) => {
  const api = services.bots

  const bots = async () => {
    try {
      const list = await api.list()
      const all = toBots(list.data)
      const view = homeView(all, now())
      const limit = list.limit ? limitCopy(list.limit) : null
      return {
        loaded: true,
        failed: false,
        hasPush: view.push !== null,
        push: view.push ?? emptyRow,
        companies: view.companies,
        pollMs: pollMsOf(all) ?? 0,
        hasLimit: limit !== null,
        limitTitle: limit?.title ?? '',
        limitBody: limit?.body ?? '',
        limitRows: limit?.rows ?? [],
        limitFull: list.limit ? list.limit.max !== null && list.limit.used >= list.limit.max : false,
        companyNames: companyNames(all),
        existing: all.flatMap((b) => (b.postingId ? [{ postingId: b.postingId, botId: b.id }] : [])),
        swatches,
      }
    } catch (error) {
      return {
        loaded: false,
        failed: failed(error),
        hasPush: false,
        push: emptyRow,
        companies: [] as BotRow[],
        pollMs: 0,
        hasLimit: false,
        limitTitle: '',
        limitBody: '',
        limitRows: [] as { plan: string; value: string; current: boolean }[],
        limitFull: false,
        companyNames: [] as string[],
        existing: [] as { postingId: string; botId: string }[],
        swatches,
      }
    }
  }

  const searchRows = (data: BotSearch) => ({
    bots: data.bots.flatMap((row) => {
      const bot = toBot(row)
      return bot ? [{ row: botRow(bot, now()), line: row.line }] : []
    }),
    messages: data.messages.flatMap((m) => {
      const at = dateOf(m.at)
      return at
        ? [
            {
              botId: m.bot.id,
              messageId: m.messageId,
              name: m.bot.displayName,
              snippet: m.snippet,
              time: '',
              done: false,
              ...paletteOf(m.bot.kind === 'push' ? 'push' : (m.bot.color ?? 'gray')),
              a11y: `${m.bot.displayName}${T.botSuffix}, ${m.snippet}`,
            },
          ]
        : []
    }),
  })

  const botSearch = async (q: string) => {
    const query = q.trim()
    if (query === '')
      return { loaded: true, failed: false, botTitle: '', messageTitle: '', bots: [], messages: [] as ReturnType<typeof searchRows>['messages'], empty: false }
    try {
      const data = await api.search(query)
      const rows = searchRows(data)
      return {
        loaded: true,
        failed: false,
        botTitle: rows.bots.length > 0 ? `${T.botPrefix}${data.botTotal}` : '',
        messageTitle: rows.messages.length > 0 ? `${T.conversations}${data.messageTotal}` : '',
        ...rows,
        empty: rows.bots.length === 0 && rows.messages.length === 0,
      }
    } catch (error) {
      return {
        loaded: false,
        failed: failed(error),
        botTitle: '',
        messageTitle: '',
        bots: [],
        messages: [] as ReturnType<typeof searchRows>['messages'],
        empty: false,
      }
    }
  }

  const noProfile = {
    loaded: false,
    failed: false,
    id: '',
    name: '',
    sub: '',
    push: false,
    hasPosting: false,
    postingId: '',
    appUrl: '',
    webUrl: '',
    muted: false,
    revision: 0,
    colorName: '',
    body: '',
    foldDark: '',
    foldLight: '',
    groups: [] as { key: string; rows: ProfileRow[] }[],
    sites: [] as AllowedSite[],
    swatches: [] as typeof swatches,
    companies: [] as string[],
  }

  const botProfile = async (id: string) => {
    if (id === '') return noProfile
    try {
      const [detail, schedules, list] = await Promise.all([
        api.get(id),
        api.schedules(id).catch(() => null),
        id === 'push' ? api.list().catch(() => null) : null,
      ])
      const profile = toProfile(detail)
      if (!profile) return { ...noProfile, failed: true }
      const { bot, posting } = profile
      const companies = list ? companyNames(toBots(list.data)) : []
      const groups = profileGroups({
        kind: bot.kind,
        hasPosting: posting !== null,
        deadline: posting?.deadline ?? null,
        fitScore: profile.fitScore,
        materialCount: profile.materialCount,
        companyCount: companies.length,
        allowedCount: profile.allowedSites?.length ?? 0,
        scheduleCount: schedules ? schedules.length : null,
      })
      return {
        loaded: true,
        failed: false,
        id: bot.id,
        name: bot.name,
        sub: posting?.title ?? '',
        push: bot.kind === 'push',
        hasPosting: posting !== null,
        postingId: posting?.id ?? '',
        ...(posting ? linkStrings(posting.id) : { appUrl: '', webUrl: '' }),
        muted: bot.muted,
        revision: bot.revision,
        colorName: bot.color ?? '',
        ...paletteOf(bot.color ?? 'push'),
        groups: groups.map((rows) => ({ key: rows[0]?.id ?? '', rows })),
        sites: profile.allowedSites ?? [],
        swatches,
        companies,
      }
    } catch (error) {
      return { ...noProfile, failed: failed(error) }
    }
  }

  const botSchedules = async (id: string) => {
    if (id === '') return { loaded: false, failed: false, rows: [] as ReturnType<typeof scheduleRow>[] }
    try {
      return { loaded: true, failed: false, rows: (await api.schedules(id)).map(scheduleRow) }
    } catch (error) {
      return { loaded: false, failed: failed(error), rows: [] as ReturnType<typeof scheduleRow>[] }
    }
  }

  const noLink: PostingRow = { postingId: '', company: '', title: '', meta: '', line: '', host: '' }
  const noSearch = { loaded: true, failed: false, isLink: false, linkStatus: 'idle', link: noLink, rows: [] as PostingRow[], empty: false }

  /** One source for the new-Bot search box: a typed link is previewed, anything else searches postings. */
  const newSearch = async (q: string) => {
    const query = q.trim()
    if (query === '') return noSearch
    const url = asLink(query)
    try {
      if (url) {
        const result = linkResult(await api.linkPreview(url))
        return { ...noSearch, isLink: true, linkStatus: result.status, link: result.status === 'found' ? result.row : noLink }
      }
      const rows = (await api.searchPostings(query, POSTING_SEARCH_LIMIT)).data.map(postingRow)
      return { ...noSearch, rows, empty: rows.length === 0 }
    } catch (error) {
      return { ...noSearch, loaded: false, failed: failed(error), isLink: url !== null, linkStatus: url ? 'error' : 'idle' }
    }
  }

  const botNotifications = async () => {
    try {
      const list = (await api.notifications(NOTIFICATION_LIMIT)).data
      const rows = notificationRows(list, now()).map((r) => ({ ...r, ...(r.targetKind === 'posting' ? linkStrings(r.targetId) : { appUrl: '', webUrl: '' }) }))
      return { loaded: true, failed: false, unread: unreadCount(list), label: bellLabel(unreadCount(list)), rows }
    } catch (error) {
      return { loaded: false, failed: failed(error), unread: 0, label: bellLabel(0), rows: [] as NotificationRowWithLinks[] }
    }
  }

  const write = async (run: () => Promise<unknown>): Promise<Reply> => {
    try {
      await run()
      return okReply
    } catch (error) {
      return replyOf(error)
    }
  }

  const patchBot = (id: string, revision: number, muted: string, color: string) =>
    write(() =>
      api.update(id, {
        expectedRevision: revision,
        ...(muted === '' ? {} : { notificationsMuted: muted === 'true' }),
        ...(color === '' ? {} : { color: color as BotColor }),
      }),
    )

  const createBot = async (postingId: string, color: string) => {
    try {
      const bot = toBots([await api.create({ postingId, color: color as BotColor })])[0]
      return { ...okReply, botId: bot?.id ?? '' }
    } catch (error) {
      return { ...replyOf(error), botId: '' }
    }
  }

  const createSchedule = async (id: string, prompt: string, cadence: string, hour: number, weekday: number) => {
    const body = scheduleBody({ prompt, cadence: cadence as ScheduleDraft['cadence'], hour, weekday })
    if (!body) return { ok: false, code: 'SCHEDULE', title: '', body: scheduleSaveError(null) }
    try {
      await api.createSchedule(id, body)
      return okReply
    } catch (error) {
      if (error instanceof DomainError && error.failure.kind === 'network') throw error
      return { ok: false, code: 'SCHEDULE', title: '', body: scheduleSaveError(error) }
    }
  }

  return {
    bots,
    botSearch,
    botProfile,
    botSchedules,
    newSearch,
    botNotifications,
    patchBot,
    createBot,
    createSchedule,
    deleteBot: (id: string) => write(() => api.remove(id)),
    markBotRead: (id: string) => write(() => api.markRead(id)),
    revokeSite: (id: string, host: string) => write(() => api.revokeSite(id, host)),
    setScheduleEnabled: (id: string, scheduleId: string, enabled: boolean) => write(() => api.updateSchedule(id, scheduleId, { enabled })),
    deleteSchedule: (id: string, scheduleId: string) => write(() => api.removeSchedule(id, scheduleId)),
    readNotification: (id: string) => write(() => api.readNotifications([id])),
  }
}

export type BotSources = ReturnType<typeof createBotSources>

const botSources = (store: Parameters<typeof servicesFor>[0]) => createBotSources(servicesFor(store), () => new Date())

export const botsSources = {
  bots: (_args, store) => botSources(store).bots(),
  botSearch: ([q], store) => botSources(store).botSearch(q),
  botNotifications: (_args, store) => botSources(store).botNotifications(),
  patchBot: ([id, revision, muted, color], store) => botSources(store).patchBot(id, revision, muted, color),
  markBotRead: ([id], store) => botSources(store).markBotRead(id),
  deleteBot: ([id], store) => botSources(store).deleteBot(id),
  botProfile: ([id], store) => botSources(store).botProfile(id),
  botSchedules: ([id], store) => botSources(store).botSchedules(id),
  newSearch: ([q], store) => botSources(store).newSearch(q),
  createBot: ([postingId, color], store) => botSources(store).createBot(postingId, color),
  revokeSite: ([id, host], store) => botSources(store).revokeSite(id, host),
  createSchedule: ([id, prompt, cadence, hour, weekday], store) => botSources(store).createSchedule(id, prompt, cadence, hour, weekday),
  setScheduleEnabled: ([id, scheduleId, enabled], store) => botSources(store).setScheduleEnabled(id, scheduleId, enabled),
  deleteSchedule: ([id, scheduleId], store) => botSources(store).deleteSchedule(id, scheduleId),
  readNotification: ([id], store) => botSources(store).readNotification(id),
} satisfies Partial<Sources>
