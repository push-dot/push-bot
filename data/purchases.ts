import { BILLING_COPY, isConsumable, quietNotice, refusedForGood, type StoreItem, type VerifyBody, verifyBody, verifyFailureText } from '../domain/billing'

/** The store as the settle loop reads it: @exact/purchases on iOS (data/exact-store.ts), the fake one on the web host. */
export type StorePort = {
  /** What the store delivered and the app has not finished (Apple's `Transaction.unfinished`). */
  unfinished: () => Promise<StoreItem[]>
  /** What the person holds now; a restore verifies these again. */
  owned: () => Promise<StoreItem[]>
  /** `consume` for the top-up, `acknowledge` for a plan. */
  finish: (item: StoreItem) => Promise<void>
}

/** `notice`: what to tell the person even when nobody pressed a button (a refused charge to refund). */
export type Settled = { ok: boolean; error: string; notice: string; settled: string[] }

const byToken = (items: StoreItem[]) => [...new Map(items.map((i) => [i.purchaseToken, i])).values()]

/**
 * fo-mobile settlePurchase/settleRestored: each delivered transaction goes to POST billing/iap/verify, then is finished.
 * A refusal that may pass later stays unfinished, so Apple delivers it again at the next launch and the next settle
 * tries again; one refused for good (refusedForGood) is finished too, so it stops coming back.
 * One settle runs at a time. One asked for meanwhile gets the running one's answer, and the running one reads the
 * store again before it answers, so a purchase made meanwhile is verified first. The later caller only awaits: Exact
 * refuses a native call continued from another answer's promise.
 */
export const createSettler = (verify: (body: VerifyBody) => Promise<unknown>) => {
  let running: Promise<Settled> | null = null
  let again: 'queue' | 'restore' | null = null

  const read = async (store: StorePort, restore: boolean) => byToken([...(restore ? await store.owned() : []), ...(await store.unfinished())])

  const run = async (store: StorePort, restore: boolean): Promise<Settled> => {
    const settled: string[] = []
    const dropped: string[] = []
    let error = ''
    let notice = ''
    let items = await read(store, restore)
    for (;;) {
      for (const item of items) {
        if (!item.purchased || settled.includes(item.purchaseToken) || dropped.includes(item.purchaseToken)) continue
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
          if (!refusedForGood(e)) continue
          notice ||= quietNotice(e)
          dropped.push(item.purchaseToken)
          await store.finish(item).catch(() => undefined)
        }
      }
      if (!again) return { ok: error === '', error, notice, settled }
      const more = again === 'restore'
      again = null
      items = await read(store, more)
    }
  }

  return (store: StorePort, restore: boolean): Promise<Settled> => {
    if (running) {
      if (again !== 'restore') again = restore ? 'restore' : 'queue'
      return running
    }
    running = run(store, restore).finally(() => {
      running = null
    })
    return running
  }
}

/**
 * fo-mobile useRecoverPurchases: once per session, the transactions left unverified (the app quit before verify, a
 * verify that failed, an approved Ask to Buy) are settled quietly; it answers only the settle's `notice`. A settle that
 * throws (no store status) tries again at the next call; signing in or out starts a new session.
 */
export const createRecovery = (settle: () => Promise<Pick<Settled, 'notice'>>, onSignInOrOut: (listener: () => void) => unknown) => {
  let done = false
  onSignInOrOut(() => {
    done = false
  })
  return async () => {
    if (done) return ''
    done = true
    return settle().then(
      (r) => r.notice,
      () => {
        done = false
        return ''
      },
    )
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
