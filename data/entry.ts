import { type Access, accessOf, needsConsent, needsPhone } from '../domain/access'
import type { BotAccess } from '../domain/bot-access'
import { needsTerms } from '../domain/consent'
import { DomainError } from '../domain/errors'
import { mapPhoneAuthError, type PhoneAuthFailure, phoneFailureLine } from '../domain/phone'
import { linkDestination, linkPath } from '../domain/routing'
import { sessionFromGrant } from '../domain/session'
import type { AuthApi } from './api/auth'
import type { ApiClient } from './api/client'
import type { InviteStore } from './auth/invite-store'
import type { SessionStore } from './auth/session-store'

export type PhoneReply = { ok: boolean; kind: PhoneAuthFailure['kind'] | 'ok'; message: string; retryAfterSec: number }

export type EntryDeps = {
  api: ApiClient
  auth: AuthApi
  sessions: SessionStore
  invites: InviteStore
  now: () => number
  /** Removes this app's push device and answers its token for auth/logout (data/push-devices). */
  releasePush: () => Promise<string | null>
}

const failureOf = (error: unknown) => {
  if (error instanceof DomainError) return error.failure
  throw error
}

const phoneReply = (error: unknown): PhoneReply => {
  const failure = mapPhoneAuthError(failureOf(error))
  return { ok: false, kind: failure.kind, message: phoneFailureLine(failure), retryAfterSec: failure.kind === 'cooldown' ? failure.retryAfterSec : 0 }
}

const OK: PhoneReply = { ok: true, kind: 'ok', message: '', retryAfterSec: 0 }

export const createEntry = ({ api, auth, sessions, invites, now, releasePush }: EntryDeps) => {
  // The root re-reads access every few seconds; an admitted person is not asked again until the session changes.
  let admitted = false
  // A waiting person is re-read at most this often by the root's 5s watch; recheck() and a new invite skip the wait.
  const WAITING_REREAD_MS = 30_000
  let waitingAt: number | null = null
  sessions.onSignInOrOut(() => {
    admitted = false
    waitingAt = null
  })

  // An invite goes first: applying first would spend an open seat the invite makes unnecessary.
  const redeemSaved = async (): Promise<{ access: BotAccess | null; failed: boolean }> => {
    const code = invites.load()
    if (code === null) return { access: null, failed: false }
    try {
      return { access: await auth.redeemInvite(code), failed: false }
    } catch (error) {
      const failure = failureOf(error)
      // A network, server or rate-limit error keeps the code for the next read; a refused code is spent.
      if (['network', 'server', 'unauthorized', 'forbidden', 'rateLimited'].includes(failure.kind)) throw error
      invites.clear()
      return { access: null, failed: true }
    }
  }

  const resolveAdmission = async (): Promise<Access> => {
    const current = await auth.botAccess()
    if (current.status === 'ADMITTED') {
      invites.clear()
      return accessOf(current.status)
    }
    const { access, failed } = await redeemSaved()
    if (access?.status === 'ADMITTED') {
      invites.clear()
      return accessOf(access.status)
    }
    const latest = access ?? current
    return accessOf((latest.status === 'NONE' ? await auth.applyBotAccess() : latest).status, failed)
  }

  const access = async (): Promise<Access> => {
    if (sessions.load() === null) return needsPhone()
    if (admitted) return accessOf('ADMITTED')
    if (waitingAt !== null && now() - waitingAt < WAITING_REREAD_MS) return accessOf('WAITLISTED')
    if (needsTerms(await auth.consents())) return needsConsent()
    const resolved = await resolveAdmission()
    admitted = resolved.kind === 'admitted'
    waitingAt = resolved.kind === 'waiting' && !resolved.inviteFailed ? now() : null
    return resolved
  }

  // retryAfterSec is how long until the next code may be asked for; the view turns it into a deadline on its own clock.
  const sendCode = async (phone: string): Promise<PhoneReply> => {
    try {
      return { ...OK, retryAfterSec: (await auth.sendPhoneCode(phone)).cooldownSeconds }
    } catch (error) {
      return phoneReply(error)
    }
  }

  const verifyCode = async (phone: string, code: string): Promise<PhoneReply> => {
    try {
      sessions.save(sessionFromGrant(await auth.verifyPhoneCode(phone, code), now()))
      return OK
    } catch (error) {
      return phoneReply(error)
    }
  }

  const agreeTerms = async (marketing: boolean): Promise<{ ok: boolean; message: string }> => {
    try {
      await auth.agreeTerms(marketing)
      return { ok: true, message: '' }
    } catch (error) {
      failureOf(error)
      return { ok: false, message: phoneFailureLine({ kind: 'unknown' }) }
    }
  }

  const signOut = async (): Promise<{ ok: boolean }> => {
    const refreshToken = sessions.load()?.refreshToken
    const pushToken = await releasePush().catch(() => null)
    if (refreshToken) await api.post('auth/logout', { body: { refreshToken, ...(pushToken ? { pushToken } : {}) } }).catch(() => undefined)
    invites.clear()
    sessions.clear()
    return { ok: true }
  }

  // The one place a launch or running-app link is read: an invite link keeps its code, the rest names the path to open.
  const openLink = (link: string): { path: string } => {
    const dest = linkDestination(link)
    if (dest.kind === 'invite') {
      invites.save(dest.code)
      waitingAt = null
    }
    return { path: dest.kind === 'invite' ? '/' : linkPath(dest, link) }
  }

  const recheck = (): { ok: boolean } => {
    waitingAt = null
    return { ok: true }
  }

  return { access, recheck, sendCode, verifyCode, agreeTerms, signOut, openLink }
}

export type Entry = ReturnType<typeof createEntry>
