import { describe, expect, test } from 'bun:test'
import { BILLING_COPY, PRODUCTS, type StoreItem, type VerifyBody } from '../domain/billing'
import { DomainError } from '../domain/errors'
import { createFakeStore, createRecovery, type StorePort, createSettler as settlerFor } from './purchases'

const item = (itemId: string, token: string, extra: Partial<StoreItem> = {}): StoreItem => ({
  itemId,
  purchaseToken: token,
  purchased: true,
  jws: `jws-${token}`,
  ...extra,
})

const storeOf = (unfinished: StoreItem[], owned: StoreItem[] = []) => {
  const finished: string[] = []
  const port: StorePort = {
    unfinished: async () => unfinished.filter((i) => !finished.includes(i.purchaseToken)),
    owned: async () => owned,
    finish: async (i) => void finished.push(i.purchaseToken),
  }
  return { port, finished }
}

const never = async () => false

const ME = '6f1c2a4e-0000-4000-8000-00000000000b'
const OTHER = '6f1c2a4e-0000-4000-8000-00000000000a'
const createSettler = (verify: Parameters<typeof settlerFor>[0], applied: Parameters<typeof settlerFor>[1]) => settlerFor(verify, applied, async () => ME)

const refusal = (status: number, code: string, details: Record<string, unknown> | null = null, message = 'x') =>
  new DomainError({ kind: status === 409 ? 'conflict' : status === 400 ? 'invalid' : 'server', status, code, message, details })

describe('createSettler', () => {
  test('a transaction bought for the account signed in before waits, unfinished, for that account; a restore says why', async () => {
    const sent: string[] = []
    const { port, finished } = storeOf([item(PRODUCTS.PRO, 'a1', { account: OTHER }), item(PRODUCTS.TOPUP, 'b1', { account: ME })])
    const settle = settlerFor(
      async (b) => void sent.push(b.signedTransaction),
      never,
      async () => ME.toUpperCase(),
    )
    expect(await settle(port, false)).toEqual({ ok: true, error: '', settled: ['b1'] })
    expect(await settle(port, true)).toEqual({ ok: false, error: BILLING_COPY.otherAccount, settled: [] })
    expect(sent).toEqual(['jws-b1'])
    expect(finished).toEqual(['b1'])
  })

  // The session a verify goes out with is whoever is signed in when it is sent.
  const switching = () => {
    let session = ME
    let release = () => {}
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    const sent: string[] = []
    const verify = async (b: VerifyBody) => {
      sent.push(`${b.signedTransaction}@${session}`)
      if (sent.length === 1) await held
    }
    return {
      sent,
      verify,
      release,
      signIn: (id: string) => {
        session = id
      },
      account: async () => session,
    }
  }

  test("a settle joined after another account signed in verifies none of the first account's transactions", async () => {
    const s = switching()
    const unfinished = [item(PRODUCTS.TOPUP, 'j1', { account: ME })]
    const { port, finished } = storeOf(unfinished)
    const settle = settlerFor(s.verify, never, s.account)
    const first = settle(port, false)
    await Bun.sleep(0)
    s.signIn(OTHER)
    unfinished.push(item(PRODUCTS.TOPUP, 'j2', { account: ME }))
    const joined = settle(port, false)
    s.release()
    expect(await joined).toEqual(await first)
    expect(s.sent).toEqual([`jws-j1@${ME}`])
    expect(finished).toEqual(['j1'])
  })

  test("a session that changes in the middle of a pass verifies none of the first account's transactions after it", async () => {
    const s = switching()
    const { port, finished } = storeOf([item(PRODUCTS.TOPUP, 'j1', { account: ME }), item(PRODUCTS.TOPUP, 'j2', { account: ME })])
    const first = settlerFor(s.verify, never, s.account)(port, false)
    await Bun.sleep(0)
    s.signIn(OTHER)
    s.release()
    expect((await first).settled).toEqual(['j1'])
    expect(s.sent).toEqual([`jws-j1@${ME}`])
    expect(finished).toEqual(['j1'])
  })

  test('an account that cannot be read holds back only the transactions that name one', async () => {
    const sent: string[] = []
    const { port, finished } = storeOf([item(PRODUCTS.TOPUP, 't1'), item(PRODUCTS.TOPUP, 't2', { account: ME })])
    const r = await settlerFor(
      async (b) => void sent.push(b.signedTransaction),
      never,
      async () => {
        throw new Error('offline')
      },
    )(port, false)
    expect(r).toEqual({ ok: false, error: BILLING_COPY.failed, settled: ['t1'] })
    expect(sent).toEqual(['jws-t1'])
    expect(finished).toEqual(['t1'])
  })

  test('the account is read for each transaction that names one, and only for those', async () => {
    let reads = 0
    const { port } = storeOf([item(PRODUCTS.TOPUP, 't1'), item(PRODUCTS.TOPUP, 't2', { account: ME }), item(PRODUCTS.TOPUP, 't3', { account: ME })])
    const r = await settlerFor(
      async () => undefined,
      never,
      async () => {
        reads += 1
        return ME
      },
    )(port, false)
    expect(r.settled).toEqual(['t1', 't2', 't3'])
    expect(reads).toBe(2)
  })

  test('verifies each delivered transaction with its signedTransaction, then finishes it', async () => {
    const sent: VerifyBody[] = []
    const { port, finished } = storeOf([item(PRODUCTS.ULTRA, 't1'), item(PRODUCTS.TOPUP, 't2')])
    const r = await createSettler(async (b) => void sent.push(b), never)(port, false)
    expect(sent).toEqual([
      { platform: 'APP_STORE', productId: PRODUCTS.ULTRA, signedTransaction: 'jws-t1' },
      { platform: 'APP_STORE', productId: PRODUCTS.TOPUP, signedTransaction: 'jws-t2' },
    ])
    expect(finished).toEqual(['t1', 't2'])
    expect(r).toEqual({ ok: true, error: '', settled: ['t1', 't2'] })
  })

  test('a refusal that may pass later leaves the transaction unfinished and says why', async () => {
    const { port, finished } = storeOf([item(PRODUCTS.PRO, 't1'), item(PRODUCTS.TOPUP, 't2')])
    const refusals = [refusal(503, 'PAYMENTS_DISABLED'), refusal(400, 'VALIDATION_ERROR', { field: 'productId' })]
    const r = await createSettler(async () => {
      throw refusals.shift()
    }, never)(port, false)
    expect(finished).toEqual([])
    expect(r).toEqual({ ok: false, error: BILLING_COPY.closed, settled: [] })
  })

  test.each([
    ['another account', refusal(409, 'CONFLICT'), BILLING_COPY.otherAccount],
    ['an expired, replaced or sandbox plan', refusal(400, 'VALIDATION_ERROR', null, 'purchase is not valid'), BILLING_COPY.failed],
  ])('a refusal for good (%s) finishes the transaction, so it stops coming back, and says why', async (_, error, text) => {
    const { port, finished } = storeOf([item(PRODUCTS.PRO, 't1')])
    const settle = createSettler(async () => {
      throw error
    }, never)
    expect(await settle(port, false)).toEqual({ ok: false, error: text, settled: [] })
    expect(finished).toEqual(['t1'])
    expect(await settle(port, false)).toEqual({ ok: true, error: '', settled: [] })
  })

  test.each([
    ['a request field', refusal(400, 'VALIDATION_ERROR', { field: 'signedTransaction' }), PRODUCTS.PRO],
    ['the platform field', refusal(400, 'VALIDATION_ERROR', { field: 'platform' }), PRODUCTS.PRO],
    [
      'a signature or root certificate setting',
      new DomainError({ kind: 'invalid', status: 400, code: 'VALIDATION_ERROR', message: 'invalid webhook signature', details: null }),
      PRODUCTS.PRO,
    ],
    [
      'a store payload',
      new DomainError({ kind: 'invalid', status: 400, code: 'VALIDATION_ERROR', message: 'invalid store payload', details: null }),
      PRODUCTS.ULTRA,
    ],
    ['a top-up refused as not valid (a bundle setting answers the same)', refusal(400, 'VALIDATION_ERROR', null, 'purchase is not valid'), PRODUCTS.TOPUP],
    ['a store outage', refusal(502, 'PROVIDER_ERROR'), PRODUCTS.PRO],
    ['a Stripe lookup that failed (push-be #492)', refusal(502, 'PROVIDER_ERROR', null, 'stripe subscription lookup failed'), PRODUCTS.ULTRA],
    ['a server error', refusal(500, 'INTERNAL'), PRODUCTS.PRO],
    ['a gateway timeout', refusal(504, 'HTTP_ERROR'), PRODUCTS.TOPUP],
    ['a missing configuration', refusal(503, 'NOT_CONFIGURED'), PRODUCTS.TOPUP],
  ])('a server-side refusal (%s) stays unfinished for the next settle', async (_, error, itemId) => {
    const { port, finished } = storeOf([item(itemId, 't1')])
    const r = await createSettler(async () => {
      throw error
    }, never)(port, false)
    expect(r).toEqual({ ok: false, error: BILLING_COPY.failed, settled: [] })
    expect(finished).toEqual([])
  })

  test('ALREADY_SUBSCRIBED for a plan billing already holds from this app is finished quietly', async () => {
    const asked: string[] = []
    const { port, finished } = storeOf([item(PRODUCTS.ULTRA, 't1')])
    const r = await createSettler(
      async () => {
        throw refusal(409, 'ALREADY_SUBSCRIBED')
      },
      async (itemId) => {
        asked.push(itemId)
        return true
      },
    )(port, false)
    expect(asked).toEqual([PRODUCTS.ULTRA])
    expect(r).toEqual({ ok: true, error: '', settled: ['t1'] })
    expect(finished).toEqual(['t1'])
  })

  test.each([
    ['billing holds another plan', async () => false],
    ['billing cannot be read', async () => Promise.reject(new Error('offline'))],
  ])('ALREADY_SUBSCRIBED when %s stays unfinished with the plain failure', async (_, applied) => {
    const { port, finished } = storeOf([item(PRODUCTS.ULTRA, 't1')])
    const r = await createSettler(async () => {
      throw refusal(409, 'ALREADY_SUBSCRIBED')
    }, applied)(port, false)
    expect(r).toEqual({ ok: false, error: BILLING_COPY.failed, settled: [] })
    expect(finished).toEqual([])
  })

  test('a restore re-reading what the person holds does not verify a purchase refused for good twice', async () => {
    const held = item(PRODUCTS.PRO, 'h1')
    const { port } = storeOf([], [held])
    let calls = 0
    let release = () => {}
    const settle = createSettler(async () => {
      calls += 1
      if (calls === 1) await new Promise<void>((r) => (release = r))
      throw refusal(409, 'CONFLICT')
    }, never)
    const first = settle(port, true)
    await Bun.sleep(0)
    const second = settle(port, true)
    release()
    await first
    expect((await second).error).toBe(BILLING_COPY.otherAccount)
    expect(calls).toBe(1)
  })

  test('a pending purchase waits, and one without a signedTransaction is not sent', async () => {
    const sent: VerifyBody[] = []
    const { port } = storeOf([item(PRODUCTS.PRO, 't1', { purchased: false }), item(PRODUCTS.PRO, 't2', { jws: null })])
    const r = await createSettler(async (b) => void sent.push(b), never)(port, false)
    expect(sent).toEqual([])
    expect(r.ok).toBe(false)
    expect(r.error).toBe(BILLING_COPY.failed)
  })

  test('a restore verifies what the person holds as well as the queue, once per transaction', async () => {
    const sent: string[] = []
    const held = item(PRODUCTS.PRO, 't1')
    const { port } = storeOf([held, item(PRODUCTS.TOPUP, 't2')], [held])
    await createSettler(async (b) => void sent.push(b.signedTransaction), never)(port, true)
    expect(sent).toEqual(['jws-t1', 'jws-t2'])
  })

  test('a settle asked for while one runs waits for it, and the running one verifies what was bought meanwhile', async () => {
    const queue = [item(PRODUCTS.PRO, 't1')]
    const { port, finished } = storeOf(queue)
    let release = () => {}
    const sent: string[] = []
    const settle = createSettler(async (b) => {
      sent.push(b.signedTransaction)
      if (sent.length === 1) await new Promise<void>((r) => (release = r))
    }, never)
    const first = settle(port, false)
    await Bun.sleep(0)
    queue.push(item(PRODUCTS.TOPUP, 't2'))
    let answered = false
    const second = settle(port, false).then((r) => {
      answered = true
      return r
    })
    await Bun.sleep(0)
    expect(answered).toBe(false)
    release()
    expect(await second).toEqual({ ok: true, error: '', settled: ['t1', 't2'] })
    expect(await first).toEqual(await second)
    expect(sent).toEqual(['jws-t1', 'jws-t2'])
    expect(finished).toEqual(['t1', 't2'])
  })

  test('a purchase refused while another settle runs reaches its caller as the error', async () => {
    const queue = [item(PRODUCTS.PRO, 't1')]
    const { port, finished } = storeOf(queue)
    let release = () => {}
    let calls = 0
    const settle = createSettler(async () => {
      calls += 1
      if (calls === 1) await new Promise<void>((r) => (release = r))
      else throw new DomainError({ kind: 'server', status: 503, code: 'PAYMENTS_DISABLED', message: 'x', details: null })
    }, never)
    const first = settle(port, false)
    await Bun.sleep(0)
    queue.push(item(PRODUCTS.TOPUP, 't2'))
    const second = settle(port, false)
    release()
    expect(await second).toEqual({ ok: false, error: BILLING_COPY.closed, settled: ['t1'] })
    expect(await first).toEqual(await second)
    expect(finished).toEqual(['t1'])
  })

  test('a restore asked for while a queue settle runs also reads what the person holds', async () => {
    const held = item(PRODUCTS.ULTRA, 'h1')
    const { port } = storeOf([item(PRODUCTS.PRO, 't1')], [held])
    let release = () => {}
    const sent: string[] = []
    const settle = createSettler(async (b) => {
      sent.push(b.signedTransaction)
      if (sent.length === 1) await new Promise<void>((r) => (release = r))
    }, never)
    void settle(port, false)
    await Bun.sleep(0)
    const restored = settle(port, true)
    release()
    expect((await restored).settled).toEqual(['t1', 'h1'])
    expect(sent).toEqual(['jws-t1', 'jws-h1'])
  })

  test('a restore asked for during a settle that threw is answered with the error, and the next settle does not restore', async () => {
    let reads = 0
    let fail: () => void = () => {}
    const port: StorePort = {
      unfinished: async () => {
        if (++reads === 1) await new Promise<void>((_, reject) => (fail = () => reject(new Error('no store status'))))
        return []
      },
      owned: async () => [item(PRODUCTS.ULTRA, 'h1')],
      finish: async () => {},
    }
    const sent: string[] = []
    const settle = createSettler(async (b) => void sent.push(b.signedTransaction), never)
    const first = settle(port, false)
    const restored = settle(port, true)
    fail()
    await expect(first).rejects.toThrow('no store status')
    await expect(restored).rejects.toThrow('no store status')
    expect((await settle(port, false)).settled).toEqual([])
    expect(sent).toEqual([])
  })

  test('the next settle after one answered runs anew', async () => {
    const { port } = storeOf([item(PRODUCTS.PRO, 't1')])
    const settle = createSettler(async () => {
      throw new Error('offline')
    }, never)
    expect((await settle(port, false)).ok).toBe(false)
    expect((await settle(port, false)).error).toBe(BILLING_COPY.failed)
  })
})

describe('createRecovery', () => {
  test('settles once per session, again after signing in or out, and again after a settle that threw', async () => {
    let runs = 0
    let fail = true
    let changed = () => {}
    const recover = createRecovery(
      async () => {
        runs += 1
        if (fail) throw new Error('no store status')
      },
      (listener) => (changed = listener),
    )
    await recover()
    fail = false
    await recover()
    await recover()
    expect(runs).toBe(2)
    changed()
    await recover()
    expect(runs).toBe(3)
  })
})

describe('createFakeStore', () => {
  test('a buy queues a purchased transaction; finishing keeps a plan and spends a top-up', async () => {
    const fake = createFakeStore()
    fake.buy(PRODUCTS.ULTRA)
    fake.buy(PRODUCTS.TOPUP)
    const queued = await fake.store.unfinished()
    expect(queued.map((i) => [i.itemId, i.purchased, i.jws])).toEqual([
      [PRODUCTS.ULTRA, true, `fake.${PRODUCTS.ULTRA}.1`],
      [PRODUCTS.TOPUP, true, `fake.${PRODUCTS.TOPUP}.2`],
    ])
    for (const i of queued) await fake.store.finish(i)
    expect(await fake.store.unfinished()).toEqual([])
    expect((await fake.store.owned()).map((i) => i.itemId)).toEqual([PRODUCTS.ULTRA])
  })
})
