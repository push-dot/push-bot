import { describe, expect, mock, test } from 'bun:test'

let status: { available: boolean; store: string } | Error = { available: true, store: 'app-store' }

mock.module('@exact/purchases', () => ({
  purchasesStatus: async () => {
    if (status instanceof Error) throw status
    return status
  },
  listPurchases: async () => [],
  unfinishedPurchases: async () => [],
  acknowledge: async () => {},
  consume: async () => {},
}))

// Its own copy: the fake store queues what these tests buy, and other test files read the shared one.
const own: string = './purchases-runtime.ts?own'
const { fakeBuy }: typeof import('./purchases-runtime') = await import(own)

describe('fakeBuy', () => {
  test('refuses on a host with a store, so an iOS build never queues a fake transaction', async () => {
    status = { available: true, store: 'app-store' }
    await expect(fakeBuy('push.bot.pro.monthly')).rejects.toThrow('only for a host without a store')
  })

  test('refuses when the store status fails', async () => {
    status = new Error('NotSupportedError')
    await expect(fakeBuy('push.bot.pro.monthly')).rejects.toThrow('NotSupportedError')
  })

  test('queues on the web host, which has no store', async () => {
    status = { available: false, store: 'none' }
    expect((await fakeBuy('push.bot.pro.monthly')).jws).toStartWith('fake.push.bot.pro.monthly.')
  })
})
