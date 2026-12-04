import type { Overlay, Result, Sources, Write } from '../../app.contract.d.ts'
import { createAuthApi } from '../../data/api/auth'
import type { BotColor, BotSearch } from '../../data/api/contract/bot-contract'
import { postingLinks } from '../../data/links'
import { servicesFor } from '../../data/runtime'
import type { Services } from '../../data/services'
import { type BotRow, botRow, dateOf, homeView, pollMsOf, rowTime, toBot, toBots } from '../../domain/bots/bot'
import { POSTING_SEARCH_LIMIT, T } from '../../domain/bots/copy'
import { asLink, colorA11y, limitCopy, linkResult, type PostingRow, postingRow } from '../../domain/bots/create'
import { okReply, type Reply, replyOf } from '../../domain/bots/errors'
import { bellLabel, notificationRows, unreadCount } from '../../domain/bots/notifications'
import { type BotEdit, editHome, editProfile, toggled, withoutRow, withoutSite } from '../../domain/bots/optimistic'
import { BOT_COLORS, paletteOf } from '../../domain/bots/palette'
import { type AllowedSite, companyNames, type ProfileRow, profileGroups, toProfile } from '../../domain/bots/profile'
import { type ScheduleDraft, scheduleBody, scheduleRow, scheduleSaveError } from '../../domain/bots/schedules'
import { DomainError } from '../../domain/errors'
import { keepHangulWords } from '../../domain/text'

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
  readMascot: 'idle',
  readA11y: '',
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
  // A write sends the newest revision this app has seen for the Bot, like fo-mobile's latestRevision: queued writes do not conflict with each other.
  const revisions = new Map<string, number>()
  let listed = false
  let signIns = 0
  services.sessions.onSignInOrOut(() => {
    revisions.clear()
    listed = false
    signIns += 1
  })

  const bots = async () => {
    const asked = signIns
    try {
      const list = await api.list()
      const all = toBots(list.data)
      const view = homeView(all, now())
      const limit = list.limit ? limitCopy(list.limit) : null
      if (asked === signIns) listed = true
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
        companyNames: companyNames(all),
        existing: all.flatMap((b) => (b.postingId ? [{ postingId: b.postingId, botId: b.id }] : [])),
        swatches,
      }
    } catch (error) {
      if (listed) throw error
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
        companyNames: [] as string[],
        existing: [] as { postingId: string; botId: string }[],
        swatches,
      }
    }
  }

  // `home` is the Bot list read with the search: fo-mobile shows a message hit's mascot as done when its Bot's home row
  // does (botShowsDone), from the live list, so a Bot read since is not done.
  const searchRows = (data: BotSearch, home: ReturnType<typeof toBots>) => ({
    bots: data.bots.flatMap((row) => {
      const bot = toBot(row)
      return bot ? [{ row: botRow(bot, now()), line: keepHangulWords(row.line) }] : []
    }),
    messages: data.messages.flatMap((m) => {
      const at = dateOf(m.at)
      if (!at) return []
      const time = rowTime(at, now())
      const bot = home.find((b) => b.id === m.bot.id)
      return [
        {
          botId: m.bot.id,
          messageId: m.messageId,
          name: m.bot.displayName,
          snippet: keepHangulWords(m.snippet),
          time,
          done: bot ? botRow(bot, now()).mascot === 'done' : false,
          ...paletteOf(m.bot.kind === 'push' ? 'push' : (m.bot.color ?? 'gray')),
          a11y: `${m.bot.displayName}${T.botSuffix}, ${m.snippet}, ${time}`,
        },
      ]
    }),
  })

  const botSearch = async (q: string) => {
    const query = q.trim()
    if (query === '')
      return { loaded: true, failed: false, botTitle: '', messageTitle: '', bots: [], messages: [] as ReturnType<typeof searchRows>['messages'], empty: false }
    try {
      // The list only colours the mascots: a list that fails leaves every hit not done instead of failing the search.
      const [data, home] = await Promise.all([
        api.search(query),
        api.list().then(
          (l) => toBots(l.data),
          () => [],
        ),
      ])
      const rows = searchRows(data, home)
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
        name: keepHangulWords(bot.name),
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

  // fo-mobile BotLimitRow reads each Bot's profile for its posting title; one that fails keeps just the time.
  const botLimitTitles = async (ids: string) => ({
    rows: await Promise.all(
      ids
        .split(',')
        .filter((id) => id !== '')
        .map(async (id) => ({
          id,
          title: await api.get(id).then(
            (d) => toProfile(d)?.posting?.title ?? '',
            () => '',
          ),
        })),
    ),
  })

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
    write(async () => {
      const bot = await api.update(id, {
        expectedRevision: Math.max(revision, revisions.get(id) ?? 0),
        ...(muted === '' ? {} : { notificationsMuted: muted === 'true' }),
        ...(color === '' ? {} : { color: color as BotColor }),
      })
      revisions.set(id, bot.revision)
    })

  const createBot = async (postingId: string, color: string) => {
    try {
      const bot = toBots([await api.create({ postingId, color: color as BotColor })])[0]
      return { ...okReply, botId: bot?.id ?? '' }
    } catch (error) {
      return { ...replyOf(error), botId: '' }
    }
  }

  /** The consent sheet's agree: save the reference-data consent (fo-mobile grantReferenceAccess), then create the Bot again. */
  const createBotConsented = async (postingId: string, color: string) => {
    const opened = formOpens
    try {
      await createAuthApi(services.api).grantReference()
    } catch {
      return { ok: false, code: 'CONSENT_SAVE_FAILED', title: '', body: '', botId: '' }
    }
    const reply = await createBot(postingId, color)
    // What the form behind the sheet shows, as fo-mobile's flow does: the limit screen or the retry alert.
    // Only the form that was open when the sheet asked: a later opening starts clean.
    if (!reply.ok && reply.code !== 'CONSENT_REQUIRED' && opened === formOpens) outcome = reply
    return reply
  }

  let outcome: (Reply & { botId: string }) | null = null
  let formOpens = 0
  const newBotOpened = async () => {
    formOpens += 1
    outcome = null
    return okReply
  }
  const takeCreateOutcome = async () => {
    const taken = outcome ?? { ...okReply, botId: '' }
    outcome = null
    return taken
  }

  const createSchedule = async (id: string, prompt: string, cadence: string, hour: number, weekday: number) => {
    const body = scheduleBody({ prompt, cadence: cadence as ScheduleDraft['cadence'], hour, weekday })
    if (!body) return { ok: false, code: 'SCHEDULE', title: '', body: scheduleSaveError(null) }
    try {
      await api.createSchedule(id, body)
      return okReply
    } catch (error) {
      // A dropped connection answers like any refusal: the form says it was not saved and keeps what was typed.
      return { ok: false, code: 'SCHEDULE', title: '', body: scheduleSaveError(error) }
    }
  }

  return {
    bots,
    botSearch,
    botProfile,
    botSchedules,
    botLimitTitles,
    newSearch,
    botNotifications,
    patchBot,
    createBot,
    createBotConsented,
    newBotOpened,
    takeCreateOutcome,
    createSchedule,
    deleteBot: (id: string) => write(() => api.remove(id)),
    markBotRead: (id: string) => write(() => api.markRead(id)),
    revokeSite: (id: string, host: string) => write(() => api.revokeSite(id, host)),
    setScheduleEnabled: (id: string, scheduleId: string, enabled: boolean) => write(() => api.updateSchedule(id, scheduleId, { enabled })),
    deleteSchedule: (id: string, scheduleId: string) => write(() => api.removeSchedule(id, scheduleId)),
    readNotification: (id: string) => write(() => api.readNotifications([id])),
    // fo-mobile sends `{all: true}`; this list holds only Bot notifications, so the view sends the unread Bot ids it shows.
    readAllNotifications: (ids: string) =>
      write(async () => {
        const unread = ids.split(',').filter((id) => id !== '')
        if (unread.length > 0) await api.readNotifications(unread)
      }),
  }
}

export type BotSources = ReturnType<typeof createBotSources>

const created = new WeakMap<Services, BotSources>()

const botSources = (store: Parameters<typeof servicesFor>[0]) => {
  const services = servicesFor(store)
  const found = created.get(services) ?? createBotSources(services, () => new Date())
  created.set(services, found)
  return found
}

export const botsSources = {
  bots: (_args, store) => botSources(store).bots(),
  botSwatches: () => swatches,
  botSearch: ([q], store) => botSources(store).botSearch(q),
  botNotifications: (_args, store) => botSources(store).botNotifications(),
  patchBot: ([id, revision, muted, color], store) => botSources(store).patchBot(id, revision, muted, color),
  markBotRead: ([id], store) => botSources(store).markBotRead(id),
  deleteBot: ([id], store) => botSources(store).deleteBot(id),
  botProfile: ([id], store) => botSources(store).botProfile(id),
  botSchedules: ([id], store) => botSources(store).botSchedules(id),
  botLimitTitles: ([ids], store) => botSources(store).botLimitTitles(ids),
  newSearch: ([q], store) => botSources(store).newSearch(q),
  createBot: ([postingId, color], store) => botSources(store).createBot(postingId, color),
  createBotConsented: ([postingId, color], store) => botSources(store).createBotConsented(postingId, color),
  newBotOpened: (_args, store) => botSources(store).newBotOpened(),
  takeCreateOutcome: (_args, store) => botSources(store).takeCreateOutcome(),
  revokeSite: ([id, host], store) => botSources(store).revokeSite(id, host),
  createSchedule: ([id, prompt, cadence, hour, weekday], store) => botSources(store).createSchedule(id, prompt, cadence, hour, weekday),
  setScheduleEnabled: ([id, scheduleId, enabled], store) => botSources(store).setScheduleEnabled(id, scheduleId, enabled),
  deleteSchedule: ([id, scheduleId], store) => botSources(store).deleteSchedule(id, scheduleId),
  readNotification: ([id], store) => botSources(store).readNotification(id),
  readAllNotifications: ([ids], store) => botSources(store).readAllNotifications(ids),
} satisfies Partial<Sources>

const refused = (reply: unknown) => typeof reply === 'object' && reply !== null && 'ok' in reply && reply.ok === false

const editOf = (write: Write): BotEdit | null => {
  if (refused(write.reply)) return null
  if (write.source === 'patchBot') {
    const [id, , muted, color] = write.args
    return { kind: 'patch', id, muted: muted === '' ? null : muted === 'true', color: color === '' ? null : (color as BotColor) }
  }
  if (write.source === 'markBotRead') return { kind: 'read', id: write.args[0] }
  if (write.source === 'deleteBot') return { kind: 'delete', id: write.args[0] }
  return null
}

/**
 * What the Bot writes show before their reply, as fo-mobile's optimistic hooks do. A refused reply
 * (`ok: false`) stops showing at once and the refresh that follows the write brings the server's Bot back.
 */
export const botsOverlay: Overlay = (source, args, answer, writes) => {
  const live = writes.filter((w) => !refused(w.reply))
  const edits = live.flatMap((w) => editOf(w) ?? [])
  if (source === 'bots') return editHome(answer as Result<'bots'>, edits) as never
  if (source === 'botProfile') {
    // The address may be the alias `push`; writes carry the Bot's own id, which the answer holds.
    const shown = answer as Result<'botProfile'>
    const revoked = live.flatMap((w) => (w.source === 'revokeSite' && w.args[0] === shown.id ? [w.args[1]] : []))
    return revoked.reduce((p, host) => withoutSite(p, host), editProfile(shown, edits)) as never
  }
  if (source === 'botSchedules') {
    const [id] = args as [string]
    const shown = answer as Result<'botSchedules'>
    const rows = live.reduce((acc, w) => {
      if (w.source === 'setScheduleEnabled' && w.args[0] === id) return toggled(acc, w.args[1], w.args[2])
      return w.source === 'deleteSchedule' && w.args[0] === id ? withoutRow(acc, w.args[1]) : acc
    }, shown.rows)
    return { ...shown, rows } as never
  }
  return undefined
}
