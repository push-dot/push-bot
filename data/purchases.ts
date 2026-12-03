import { BILLING_COPY, isConsumable, refusalOf, type StoreItem, type VerifyBody, verifyBody, verifyFailureText } from '../domain/billing'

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
 * A refusal that may pass later stays unfinished, so Apple delivers it again at the next launch and the next settle
 * tries again; one refused for good (refusalOf `final`) is finished too, so it stops coming back. A 409
 * ALREADY_SUBSCRIBED is finished quietly only when billing already holds that plan from this app (`applied`); otherwise
 * it stays unfinished with the plain failure, so a wrong guess never keeps a payment without its plan.
 * One settle runs at a time. One asked for meanwhile gets the running one's answer, and the running one reads the
 * store again before it answers, so a purchase made meanwhile is verified first. The later caller only awaits: Exact
 * refuses a native call continued from another answer's promise.
 */
export const createSettler = (
  verify: (body: VerifyBody) => Promise<unknown>,
  applied: (itemId: string) => Promise<boolean>,
  account: () => Promise<string>,
) => {
  let running: Promise<Settled> | null = null
  let again: 'queue' | 'restore' | null = null

  const read = async (store: StorePort, restore: boolean) => byToken([...(restore ? await store.owned() : []), ...(await store.unfinished())])

  const run = async (store: StorePort, restore: boolean): Promise<Settled> => {
    const settled: string[] = []
    const dropped: string[] = []
    let error = ''
    let restoring = restore
    let items = await read(store, restore)
    for (;;) {
      for (const item of items) {
        if (!item.purchased || settled.includes(item.purchaseToken) || dropped.includes(item.purchaseToken)) continue
        // Bought for another account (one signed in before on this phone): push-be gives a transaction to whoever
        // verifies it first, so it waits, unfinished, for that account. A restore says why it did not come back.
        // The account is read again for each such transaction: the session can change while a settle runs.
        if (item.account) {
          const mine = await account().then(
            (id) => id.toLowerCase(),
            () => null,
          )
          if (mine === null) error ||= BILLING_COPY.failed
          else if (item.account !== mine && restoring) error ||= BILLING_COPY.otherAccount
          if (item.account !== mine) continue
        }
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
          const refusal = refusalOf(e, item.itemId)
          if (refusal === 'subscribed' && (await applied(item.itemId).catch(() => false))) {
            await store.finish(item)
            settled.push(item.purchaseToken)
            continue
          }
          error ||= verifyFailureText(e)
          if (refusal !== 'final') continue
          dropped.push(item.purchaseToken)
          await store.finish(item).catch(() => undefined)
        }
      }
      if (!again) return { ok: error === '', error, settled }
      restoring = again === 'restore'
      again = null
      items = await read(store, restoring)
    }
  }

  return (store: StorePort, restore: boolean): Promise<Settled> => {
    if (running) {
      if (again !== 'restore') again = restore ? 'restore' : 'queue'
      return running
    }
    running = run(store, restore)
      .catch((error: unknown) => {
        // The waiters got this error as their answer; what they asked for must not run again inside the next settle.
        again = null
        throw error
      })
      .finally(() => {
        running = null
      })
    return running
  }
}

/**
 * fo-mobile useRecoverPurchases: once per session, the transactions left unverified (the app quit before verify, a
 * verify that failed, an approved Ask to Buy) are settled quietly. A settle that throws (no store status) tries again
 * at the next call; signing in or out starts a new session.
 */
export const createRecovery = (settle: () => Promise<unknown>, onSignInOrOut: (listener: () => void) => unknown) => {
  let done = false
  onSignInOrOut(() => {
    done = false
  })
  return async () => {
    if (done) return
    done = true
    await settle().catch(() => {
      done = false
    })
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
