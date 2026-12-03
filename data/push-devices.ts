import type { ExpoPushSubscription } from '@exact/push/expo'
import type { ApiClient } from './api/client'
import type { SecretStore } from './auth/session-store'

/** The key this app's registered Expo push token is kept under, so a logout after a relaunch still removes it. */
export const PUSH_TOKEN_SECRET = 'push-token'

/** push-be keeps one row per app (push-be #488): a push-bot device gets only Bot notifications. */
export const PUSH_APP = 'push-bot'

/** Turns the platform's APNs or FCM token into the Expo token push-be sends to (data/runtime uses @exact/push/expo). */
export type PushExchange = (subscription: ExpoPushSubscription) => Promise<string>

export type PushDevicesDeps = { api: ApiClient; store: SecretStore; exchange: PushExchange }

const platformOf = (s: ExpoPushSubscription | null) => (s?.apple ? 'ios' : s?.android ? 'android' : null)

const deviceOf = (token: string) => `me/devices/${encodeURIComponent(token)}`

export const createPushDevices = ({ api, store, exchange }: PushDevicesDeps) => {
  const saved = () => store.get(PUSH_TOKEN_SECRET)
  // Registrations run one at a time, so a second reads the token the first kept and a rotated row is removed;
  // a logout waits for them, so the row posted is the one release deletes and auth/logout names.
  let registering: Promise<unknown> = Promise.resolve()

  const send = async (subscription: ExpoPushSubscription | null): Promise<{ token: string }> => {
    const platform = platformOf(subscription)
    if (!subscription || !platform) return { token: '' }
    const token = await exchange(subscription)
    const old = saved()
    if (old && old !== token) await api.delete(deviceOf(old)).catch(() => undefined)
    await api.post<unknown>('me/devices', { body: { token, platform, app: PUSH_APP } })
    store.set(PUSH_TOKEN_SECRET, token)
    return { token }
  }

  /** Registers the live subscription (fo-mobile usePushRegistration). A rotated token replaces the old row. */
  const register = (subscription: ExpoPushSubscription | null) => {
    const job = registering.then(() => send(subscription))
    registering = job.catch(() => undefined)
    return job
  }

  /** Sign-out: removes this device's row while the session still holds, and hands the token to auth/logout. */
  const release = async (): Promise<string | null> => {
    await registering
    const token = saved()
    if (!token) return null
    await api.delete(deviceOf(token)).catch(() => undefined)
    store.forget(PUSH_TOKEN_SECRET)
    return token
  }

  const forget = () => store.forget(PUSH_TOKEN_SECRET)

  return { register, release, forget }
}

export type PushDevices = ReturnType<typeof createPushDevices>
