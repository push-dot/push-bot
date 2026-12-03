import { describe, expect, test } from 'bun:test'
import { BILLING_COPY, PRODUCTS, type StoreItem, type VerifyBody } from '../domain/billing'
import { DomainError } from '../domain/errors'
import { createFakeStore, createRecovery, createSettler, type StorePort } from './purchases'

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

describe('createSettler', () => {
  test('verifies each delivered transaction with its signedTransaction, then finishes it', async () => {
    const sent: VerifyBody[] = []
    const { port, finished } = storeOf([item(PRODUCTS.ULTRA, 't1'), item(PRODUCTS.TOPUP, 't2')])
    const r = await createSettler(async (b) => void sent.push(b))(port, false)
    expect(sent).toEqual([
      { platform: 'APP_STORE', productId: PRODUCTS.ULTRA, signedTransaction: 'jws-t1' },
      { platform: 'APP_STORE', productId: PRODUCTS.TOPUP, signedTransaction: 'jws-t2' },
    ])
    expect(finished).toEqual(['t1', 't2'])
    expect(r).toEqual({ ok: true, error: '', settled: ['t1', 't2'] })
  })

  test('a refused verify leaves the transaction unfinished and says why', async () => {
    const { port, finished } = storeOf([item(PRODUCTS.PRO, 't1')])
    const refuse = async () => {
      throw new DomainError({ kind: 'conflict', status: 409, code: 'CONFLICT', message: 'x', details: null })
    }
    const r = await createSettler(refuse)(port, false)
    expect(finished).toEqual([])
    expect(r).toEqual({ ok: false, error: BILLING_COPY.otherAccount, settled: [] })
  })

  test('a pending purchase waits, and one without a signedTransaction is not sent', async () => {
    const sent: VerifyBody[] = []
    const { port } = storeOf([item(PRODUCTS.PRO, 't1', { purchased: false }), item(PRODUCTS.PRO, 't2', { jws: null })])
    const r = await createSettler(async (b) => void sent.push(b))(port, false)
    expect(sent).toEqual([])
    expect(r.ok).toBe(false)
    expect(r.error).toBe(BILLING_COPY.failed)
  })

  test('a restore verifies what the person holds as well as the queue, once per transaction', async () => {
    const sent: string[] = []
    const held = item(PRODUCTS.PRO, 't1')
    const { port } = storeOf([held, item(PRODUCTS.TOPUP, 't2')], [held])
    await createSettler(async (b) => void sent.push(b.signedTransaction))(port, true)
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
    })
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
    })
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
    })
    void settle(port, false)
    await Bun.sleep(0)
    const restored = settle(port, true)
    release()
    expect((await restored).settled).toEqual(['t1', 'h1'])
    expect(sent).toEqual(['jws-t1', 'jws-h1'])
  })

  test('the next settle after one answered runs anew', async () => {
    const { port } = storeOf([item(PRODUCTS.PRO, 't1')])
    const settle = createSettler(async () => {
      throw new Error('offline')
    })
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
