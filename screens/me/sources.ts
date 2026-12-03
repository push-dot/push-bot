import type { Result, Sources } from '../../app.contract.d.ts'
import type { NotifyKey } from '../../data/api/me'
import { fakeBuy, recoverPurchases, settle, settleQuietly } from '../../data/purchases-runtime'
import { servicesFor } from '../../data/runtime'
import { BILLING_COPY, deferredNotice, paymentsOpen, planView } from '../../domain/billing'
import { DomainError } from '../../domain/errors'
import {
  ACCESS_MODES,
  agoText,
  careerPeriod,
  careersFromDrafts,
  countText,
  currentRole,
  DEFAULT_ACCESS_MODE,
  INVITE_LIMIT,
  invitesLeftText,
  monthDayText,
  OK,
  parseTenure,
  percentText,
  REPLY_COPY,
  refillText,
  replyFor,
  skillsFit,
  skillsFromText,
  TONES,
  tenureText,
  toCareerDraft,
  usageByBot,
  usageLineText,
  usagePercent,
  usagePlanText,
} from '../../domain/me'
import {
  businessLines,
  FAILED,
  failedText,
  LANGS,
  LEGAL_OPERATOR,
  marketingResult,
  READ_FILES_COPY,
  SUPPORT_MAIL,
  THEMES,
  toneRowLabel,
} from '../../domain/settings-copy'

// What the settings writes show before their reply (screens/me/overlay.ts); `app.ts` joins it with the other features' overlays.
export { meOverlay } from './overlay'

const NOTIFY_ROWS: { key: NotifyKey; label: string; sub: string }[] = [
  { key: 'notifyDeadline', label: '마감 임박 공고', sub: '북마크한 공고 마감 3일 전' },
  { key: 'notifyOffer', label: '제안 받음', sub: '' },
  { key: 'notifyComment', label: '댓글과 답글', sub: '' },
  { key: 'notifyAiDone', label: 'Bot 작업 완료', sub: '앱을 닫아도 끝나면 알려 드려요' },
  { key: 'notifyApplicationStage', label: '지원 상태 변경', sub: '' },
]

const initialOf = (name: string) => [...name][0] ?? ''

const attempt = async <T>(work: () => Promise<T>) => {
  try {
    return await work()
  } catch {
    return null
  }
}

// Each source answers one screen; a write answers {ok, error} instead of throwing.
const meOf = (store: Parameters<typeof servicesFor>[0]) => servicesFor(store).me

// `failure` is a fixed sentence for the writes fo-mobile answers with one alert whatever went wrong.
const write = async (work: () => Promise<unknown>, failure?: string) => {
  try {
    await work()
    return OK
  } catch (error) {
    return failure ? { ok: false, error: failure } : replyFor(error)
  }
}

export const meSources = {
  meHome: async (_args, store): Promise<Result<'meHome'>> => {
    const api = meOf(store)
    const [profile, billing, settings, memories] = await Promise.all([attempt(api.profile), attempt(api.billing), attempt(api.settings), attempt(api.memories)])
    if (!profile && !billing && !settings) throw new Error('account unavailable')
    const percent = billing ? usagePercent(billing.spentMicroCredits, billing.monthlyMicroCredits) : -1
    return {
      name: profile?.displayName ?? '',
      initial: initialOf(profile?.displayName ?? ''),
      role: (profile && currentRole(profile)) || '희망 직무',
      tenure: tenureText(profile?.tenureYears),
      plan: billing ? (billing.plan ?? 'FREE') : '',
      usage: percent < 0 ? '' : usageLineText(percent),
      toneKey: settings?.defaultTone ?? 'as_is',
      accessKey: settings?.aiAccessMode ?? DEFAULT_ACCESS_MODE,
      toneOptions: TONES.map((t) => ({ key: t.key, label: t.label })),
      accessOptions: ACCESS_MODES.map((m) => ({ key: m.key, label: m.label })),
      memories: countText(memories?.length),
    }
  },
  meSetTalk: ([key, value], store) => write(() => meOf(store).updateSettings({ [key]: value })),

  meBilling: async (_args, store): Promise<Result<'meBilling'>> => {
    await settleQuietly(store)
    const b = await meOf(store).billing()
    const percent = usagePercent(b.spentMicroCredits, b.monthlyMicroCredits)
    return {
      plan: b.plan ?? 'FREE',
      hasUsage: percent >= 0,
      percent: Math.max(percent, 0),
      percentText: percentText(Math.max(percent, 0)),
      planLine: usagePlanText(b.plan ?? 'FREE'),
      refill: refillText(monthDayText(b.creditsRefillAt)),
      open: paymentsOpen(b),
      bots: usageByBot(b).map((u) => ({ name: u.name, percent: percentText(u.percent) })),
    }
  },
  mePlans: async (_args, store): Promise<Result<'mePlans'>> => {
    await settleQuietly(store)
    return planView(await meOf(store).billing())
  },
  meFakeBuy: async ([itemId]) => {
    try {
      await fakeBuy(itemId)
      return OK
    } catch {
      return { ok: false, error: BILLING_COPY.failed }
    }
  },
  meAccount: async (_args, store) => {
    try {
      return { id: (await meOf(store).profile()).userId }
    } catch {
      return { id: '' }
    }
  },
  meRecover: async (_args, store) => {
    await recoverPurchases(store)
    return OK
  },
  meSettle: async ([restore, itemId, plan], store) => {
    try {
      const r = await settle(store, restore)
      return { ok: r.ok, error: r.error, notice: r.ok ? deferredNotice(itemId, plan) : '' }
    } catch {
      return { ok: false, error: BILLING_COPY.failed, notice: '' }
    }
  },

  meMemories: async (_args, store): Promise<Result<'meMemories'>> => {
    const now = Date.now()
    const rows = await meOf(store).memories()
    return { loaded: true, items: rows.map((m) => ({ id: m.id, text: m.text, ago: agoText(m.updatedAt, now) })) }
  },
  meEditMemory: ([id, text], store) => write(() => meOf(store).updateMemory(id, text), failedText(FAILED.memoryUpdate)),
  meRemoveMemory: ([id], store) => write(() => meOf(store).removeMemory(id), failedText(FAILED.memoryRemove)),
  meClearMemories: (_args, store) => write(() => meOf(store).clearMemories(), failedText(FAILED.memoryRemove)),

  meProfile: async (_args, store): Promise<Result<'meProfile'>> => {
    const p = await meOf(store).profile()
    return {
      loaded: true,
      name: p.displayName,
      initial: initialOf(p.displayName),
      photo: p.avatarUrl !== null && p.avatarUrl !== '',
      headline: p.headline,
      tenure: tenureText(p.tenureYears),
      tenureYears: p.tenureYears === null ? '' : String(p.tenureYears),
      intro: p.intro,
      skills: p.skills,
      skillsText: p.skills.join(', '),
      careers: p.careers.map((c) => ({ role: c.role, company: c.company, period: careerPeriod(c) })),
      careerDrafts: p.careers.map(toCareerDraft),
    }
  },
  meSaveProfile: ([section, name, headline, years, intro, skills], store) =>
    write(() => {
      if (section === 'basic') {
        const tenureYears = parseTenure(years)
        if (tenureYears === undefined) throw new DomainError({ kind: 'invalid', status: 422, code: 'TENURE_INVALID', message: 'invalid tenure', details: null })
        return meOf(store).updateProfile({ displayName: name, headline, tenureYears })
      }
      if (section === 'intro') return meOf(store).updateProfile({ intro })
      const list = skillsFromText(skills)
      if (!skillsFit(list)) throw new DomainError({ kind: 'invalid', status: 422, code: 'SKILLS_INVALID', message: 'invalid skills', details: null })
      return meOf(store).updateProfile({ skills: list })
    }),

  meSaveCareers: ([drafts], store) =>
    write(async () => {
      const careers = careersFromDrafts(drafts)
      if (!careers) throw new DomainError({ kind: 'invalid', status: 422, code: 'CAREER_INVALID', message: 'invalid career', details: null })
      await meOf(store).updateProfile({ careers })
    }),

  meInvites: async (_args, store): Promise<Result<'meInvites'>> => {
    const api = meOf(store)
    const access = await api.botAccess()
    const admitted = access.status === 'ADMITTED'
    const links = admitted ? await api.invites() : []
    const left = Math.max(0, Math.min(access.invitesLeft, INVITE_LIMIT))
    return {
      loaded: true,
      admitted,
      left,
      leftText: invitesLeftText(left),
      links: links.map((l) => ({ code: l.code, url: l.url, used: l.usedAt !== null })),
    }
  },
  meCreateInvite: async (_args, store): Promise<Result<'meCreateInvite'>> => {
    try {
      const invite = await meOf(store).createInvite()
      return { ok: true, error: '', url: invite.url }
    } catch (error) {
      return { ...replyFor(error), url: '' }
    }
  },

  meSettings: async (_args, store): Promise<Result<'meSettings'>> => {
    const api = meOf(store)
    const [s, consent, profile] = await Promise.all([api.settings(), attempt(api.consents), attempt(api.profile)])
    const tone = TONES.find((t) => t.key === s.defaultTone) ?? TONES[0]
    const locale = LANGS.find((l) => l.key === s.locale) ?? LANGS[0]
    return {
      loaded: true,
      name: profile?.displayName ?? '',
      initial: initialOf(profile?.displayName ?? ''),
      profilePublic: s.profilePublic ?? false,
      notifications: NOTIFY_ROWS.map((r) => ({ ...r, on: s[r.key] ?? false })),
      marketing: consent?.terms?.marketing ?? false,
      reference: consent?.referenceData ?? false,
      readFiles: s[READ_FILES_COPY.key] ?? false,
      localeKey: locale.key,
      localeLabel: locale.label,
      localeOptions: LANGS.map((l) => ({ key: l.key, label: l.label })),
      themeOptions: THEMES.map((t) => ({ key: t.key, label: t.label })),
      toneKey: tone.key,
      toneLabel: toneRowLabel(tone.label),
      toneOptions: TONES.map((t) => ({ key: t.key, label: t.label })),
      supportUrl: SUPPORT_MAIL,
      business: businessLines(LEGAL_OPERATOR),
    }
  },
  meSetReference: ([on], store) => write(() => meOf(store).updateReference(on), FAILED.reference),
  meSetMarketing: async ([on], store) => {
    try {
      const consent = await meOf(store).updateMarketing(on)
      return { ok: true, error: '', message: marketingResult(consent.terms?.marketing ?? on, consent.terms?.marketingAt ?? null, new Date()) }
    } catch {
      return { ok: false, error: FAILED.marketing, message: '' }
    }
  },
  meSetNotify: ([key, on], store) => write(() => meOf(store).updateSettings({ [key]: on })),
  meLogout: (_args, store, storage) => write(() => servicesFor(store).entry.signOut(storage.fs)),

  meSendCode: async (_args, store) => {
    try {
      await meOf(store).sendCode()
      return OK
    } catch (error) {
      return replyFor(error)
    }
  },
  meDeleteAccount: async ([code], store, storage) => {
    const api = meOf(store)
    try {
      await api.reauthenticate(code)
    } catch (error) {
      return replyFor(error, REPLY_COPY.deleteFailed, REPLY_COPY.codeWrong)
    }
    try {
      await api.deleteAccount()
    } catch (error) {
      return replyFor(error, REPLY_COPY.deleteFailed)
    }
    await servicesFor(store).entry.accountDeleted(storage.fs)
    return OK
  },
} satisfies Partial<Sources>
