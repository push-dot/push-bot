import { type Access, accessOf, needsConsent, needsPhone } from '../domain/access'
import type { BotAccess } from '../domain/bot-access'
import { needsTerms } from '../domain/consent'
import { DomainError } from '../domain/errors'
import { mapPhoneAuthError, type PhoneAuthFailure, phoneFailureLine } from '../domain/phone'
import { linkDestination, linkPath } from '../domain/routing'
import { sessionOf } from '../domain/session'
import type { AuthApi } from './api/auth'
import type { ApiClient } from './api/client'
import type { InviteStore } from './auth/invite-store'
import type { SessionStore } from './auth/session-store'
import { clearShared, type FilesFs } from './files'
import { PUSH_APP } from './push-devices'

export type PhoneReply = { ok: boolean; kind: PhoneAuthFailure['kind'] | 'ok'; message: string; retryAfterSec: number }

export type EntryDeps = {
  api: ApiClient
  auth: AuthApi
  sessions: SessionStore
  invites: InviteStore
  now: () => number
  /** Removes this app's push device and answers its token for auth/logout (data/push-devices). */
  releasePush: () => Promise<string | null>
  /** Drops the kept push token without a request, once the account is gone. */
  forgetPush: () => void
  /** Starts no new token refresh, and resolves once the one in flight has saved its rotated tokens (or after a short wait). */
  stopRefreshing: () => Promise<unknown>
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

export const createEntry = ({ api, auth, sessions, invites, now, releasePush, forgetPush, stopRefreshing }: EntryDeps) => {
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
      sessions.save(sessionOf(await auth.verifyPhoneCode(phone, code), now()))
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

  // What this account left on the phone: its session, a saved invite, its push token and its shared files.
  const forget = async (fs: FilesFs) => {
    forgetPush()
    invites.clear()
    sessions.clear()
    await clearShared(fs)
  }

  // The one sign-out, from settings and from the gate. push-be reads a logout without `app` as the Push app's and
  // removes its devices, so `app` always goes. Refreshing stops first, so the refresh token read below is the last one:
  // a logout with a rotated-away token would leave the rotated session orphaned, and the late exchange then fails on revokeAll.
  const signOut = async (fs: FilesFs): Promise<{ ok: boolean }> => {
    await stopRefreshing()
    const pushToken = await releasePush().catch(() => null)
    const refreshToken = sessions.load()?.refreshToken
    if (refreshToken) await api.post('auth/logout', { body: { refreshToken, app: PUSH_APP, ...(pushToken ? { pushToken } : {}) } }).catch(() => undefined)
    await forget(fs)
    return { ok: true }
  }

  /** After `DELETE me`: push-be revoked every token, so only this phone's copy is left to drop. */
  const accountDeleted = (fs: FilesFs) => forget(fs)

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

  return { access, recheck, sendCode, verifyCode, agreeTerms, signOut, accountDeleted, openLink }
}

export type Entry = ReturnType<typeof createEntry>
