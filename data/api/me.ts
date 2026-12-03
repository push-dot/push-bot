import type { BillingSource, VerifyBody } from '../../domain/billing'
import type { Consent } from '../../domain/consent'
import { DomainError } from '../../domain/errors'
import { type PlanKey, toE164 } from '../../domain/me'
import { type Session, type SessionGrant, sessionFromGrant } from '../../domain/session'
import type { SessionStore } from '../auth/session-store'
import type { ApiClient } from './client'

export type Tone = 'as_is' | 'professional' | 'confident' | 'concise' | 'technical' | 'friendly'
export type AccessModeKey = 'ALWAYS_ASK' | 'AUTO' | 'BYPASS'

export type Career = { company: string; role: string; startedOn: string | null; endedOn: string | null; description: string }
export type Profile = {
  userId: string
  displayName: string
  avatarUrl: string | null
  headline: string
  tenureYears: number | null
  intro: string
  careers: Career[]
  skills: string[]
}

export type Settings = {
  notifyDeadline: boolean
  notifyOffer: boolean
  notifyComment: boolean
  notifyAiDone: boolean
  notifyApplicationStage?: boolean
  defaultTone: Tone
  aiAccessMode: AccessModeKey | null
  allowAiReadMyFiles?: boolean
  profilePublic?: boolean
  locale?: 'ko' | 'en'
}
export type NotifyKey = 'notifyDeadline' | 'notifyOffer' | 'notifyComment' | 'notifyAiDone' | 'notifyApplicationStage'

export type Memory = { id: string; text: string; createdAt: string; updatedAt: string }
export type BotAccess = { status: 'NONE' | 'WAITLISTED' | 'ADMITTED'; invitesLeft: number }
export type Invite = { code: string; url: string; createdAt: string; usedAt: string | null }
export type Contact = { phone: string | null }
export type BillingStatus = BillingSource & { plan: PlanKey | null }
export type Verified = { plan: PlanKey | null; periodEndsAt: string | null }

export type MeApiDeps = {
  api: ApiClient
  sessions: SessionStore
  now: () => number
  /** Removes this app's push device and answers its token, if any; logout sends it so only this app's device is removed. */
  releasePush: () => Promise<string | null>
}

export const createMeApi = ({ api, sessions, now, releasePush }: MeApiDeps) => {
  const phone = async () => {
    const contact = await api.get<Contact>('me/contact')
    return contact.phone ?? ''
  }

  return {
    billing: () => api.get<BillingStatus>('billing'),
    /** push-be #489: an App Store transaction's signedTransaction; the plan or credits follow on success. */
    verifyPurchase: (body: VerifyBody) => api.post<Verified>('billing/iap/verify', { body }),
    profile: () => api.get<Profile>('me/profile'),
    updateProfile: (patch: Partial<Pick<Profile, 'displayName' | 'headline' | 'tenureYears' | 'intro' | 'skills' | 'careers'>>) =>
      api.patch<Profile>('me/profile', { body: patch }),
    settings: () => api.get<Settings>('me/settings'),
    updateSettings: (patch: Partial<Settings>) => api.patch<Settings>('me/settings', { body: patch }),
    consents: () => api.get<Consent>('me/consents'),
    updateReference: (referenceData: boolean) => api.put<Consent>('me/consents', { body: { referenceData } }),
    updateMarketing: (marketing: boolean) => api.put<Consent>('me/consents/terms', { body: { marketing } }),
    memories: () => api.get<Memory[]>('me/memories'),
    updateMemory: (id: string, text: string) => api.patch<Memory>(`me/memories/${encodeURIComponent(id)}`, { body: { text } }),
    removeMemory: (id: string) => api.delete(`me/memories/${encodeURIComponent(id)}`),
    clearMemories: () => api.delete('me/memories'),
    botAccess: () => api.get<BotAccess>('me/bot-access'),
    invites: () => api.get<Invite[]>('me/bot-access/invites'),
    createInvite: () => api.post<Invite>('me/bot-access/invites'),
    phone,
    sendCode: async () => {
      const e164 = toE164(await phone())
      if (!e164) throw new DomainError({ kind: 'invalid', status: 422, code: 'PHONE_MISSING', message: 'no phone on the account', details: null })
      return api.post<{ cooldownSeconds: number; expiresAt: string }>('auth/phone/send', { body: { phone: e164 } })
    },
    /** Signs in again with the phone code; the fresh session is what makes the delete recent enough. */
    reauthenticate: async (code: string): Promise<Session> => {
      const grant = await api.post<SessionGrant>('auth/phone/verify', { body: { phone: toE164(await phone()), code } })
      const session = sessionFromGrant(grant, now())
      sessions.save(session)
      return session
    },
    deleteAccount: async () => {
      await api.delete('me')
      sessions.clear()
    },
    logout: async () => {
      const refreshToken = sessions.load()?.refreshToken
      try {
        const token = await releasePush()
        await api.post<void>('auth/logout', { body: { ...(refreshToken ? { refreshToken } : {}), ...(token ? { pushToken: token } : {}) } })
      } finally {
        sessions.clear()
      }
    },
  }
}

export type MeApi = ReturnType<typeof createMeApi>

export const isReauthRequired = (error: unknown) => error instanceof DomainError && error.failure.code === 'REAUTH_REQUIRED'
