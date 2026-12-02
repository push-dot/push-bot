import { BILLING_COPY, isConsumable, type StoreItem, type VerifyBody, verifyBody, verifyFailureText } from '../domain/billing'

/** The store as the settle loop reads it: @exact/purchases on iOS (data/exact-store.ts), the fake one on the web host. */
export type StorePort = {
  /** What the store delivered and the app has not finished (Apple's `Transaction.unfinished`). */
  unfinished: () => Promise<StoreItem[]>
  /** What the person holds now; a restore verifies these again. */
  owned: () => Promise<StoreItem[]>
  /** `consume` for the top-up, `acknowledge` for a plan. */
  finish: (item: StoreItem) => Promise<void>
}

export type Settled = { ok: boolean; error: string; settled: string[] }

const byToken = (items: StoreItem[]) => [...new Map(items.map((i) => [i.purchaseToken, i])).values()]

/**
 * fo-mobile settlePurchase/settleRestored: each delivered transaction goes to POST billing/iap/verify, then is finished.
 * A refused one stays unfinished, so Apple delivers it again at the next launch and the next settle tries again.
 * One settle runs at a time: one asked for meanwhile has the running one read the queue again and answers at once.
 */
export const createSettler = (verify: (body: VerifyBody) => Promise<unknown>) => {
  let running = false
  let askedAgain = false
  return async (store: StorePort, restore: boolean): Promise<Settled> => {
    if (running) {
      askedAgain = true
      return { ok: true, error: '', settled: [] }
    }
    running = true
    const settled: string[] = []
    let error = ''
    try {
      let items = byToken([...(restore ? await store.owned() : []), ...(await store.unfinished())])
      do {
        askedAgain = false
        for (const item of items) {
          if (!item.purchased || settled.includes(item.purchaseToken)) continue
          const { jws } = item
          if (!jws) {
            error ||= BILLING_COPY.failed
            continue
          }
          try {
            await verify(verifyBody({ ...item, jws }))
            await store.finish(item)
            settled.push(item.purchaseToken)
          } catch (e) {
            error ||= verifyFailureText(e)
          }
        }
        if (askedAgain) items = await store.unfinished()
      } while (askedAgain)
      return { ok: error === '', error, settled }
    } finally {
      running = false
    }
  }
}

/**
 * The web host's stand-in for the App Store (it has none: `purchasesStatus().available` is false there), so the plan
 * screen's whole flow runs in web screen tests: a buy always succeeds and queues a transaction whose signedTransaction
 * is `fake.<itemId>.<n>`, which push-be refuses; tests answer POST billing/iap/verify themselves.
 */
export const createFakeStore = () => {
  let n = 0
  const queue: StoreItem[] = []
  const owned = new Map<string, StoreItem>()
  const store: StorePort = {
    unfinished: async () => [...queue],
    owned: async () => [...owned.values()],
    finish: async (item) => {
      const at = queue.findIndex((q) => q.purchaseToken === item.purchaseToken)
      if (at >= 0) queue.splice(at, 1)
      if (!isConsumable(item.itemId)) owned.set(item.itemId, item)
    },
  }
  return {
    store,
    buy: (itemId: string): StoreItem => {
      n += 1
      const item = { itemId, purchaseToken: `fake-${n}`, purchased: true, jws: `fake.${itemId}.${n}` }
      queue.push(item)
      return item
    },
  }
}
