import { purchasesStatus } from '@exact/purchases'
import { reflects } from '../domain/billing'
import type { SecretStore } from './auth/session-store'
import { exactStore } from './exact-store'
import { createFakeStore, createRecovery, createSettler, type Settled } from './purchases'
import { servicesFor } from './runtime'

// The web host has no store (`store: "none"`): the fake one stands in so the flow runs there. A status that fails is a
// failure, never the fake store, so a production build cannot send a fake transaction.
const fake = createFakeStore()
let settler: ReturnType<typeof createSettler> | null = null

const storeNow = async () => ((await purchasesStatus()).store === 'none' ? fake.store : exactStore)

/** Queues a fake transaction only where the store status says there is no store; anywhere else it refuses. */
export const fakeBuy = async (itemId: string) => {
  if ((await storeNow()) !== fake.store) throw new Error('the fake store is only for a host without a store')
  return fake.buy(itemId)
}

export const settle = async (store: SecretStore, restore: boolean): Promise<Settled> => {
  const me = servicesFor(store).me
  settler ??= createSettler(
    me.verifyPurchase,
    async (itemId) => reflects(await me.billing(), itemId),
    async () => (await me.profile()).userId,
  )
  return settler(await storeNow(), restore)
}

let recovery: (() => Promise<void>) | null = null

/** Settles unverified transactions once per session, after the tabs open. */
export const recoverPurchases = (store: SecretStore) => {
  recovery ??= createRecovery(() => settle(store, false), servicesFor(store).sessions.onSignInOrOut)
  return recovery()
}

/** The plan and usage pages settle the queue again as they open (an Ask to Buy approved since, a verify that failed); quietly. */
export const settleQuietly = (store: SecretStore) => settle(store, false).catch(() => undefined)
