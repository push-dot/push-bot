import { acknowledge, consume, listPurchases, type PurchaseDetails, unfinishedPurchases } from '@exact/purchases'
import { isConsumable, type StoreItem } from '../domain/billing'
import type { StorePort } from './purchases'

const itemOf = (p: PurchaseDetails): StoreItem => ({
  itemId: p.itemId,
  purchaseToken: p.purchaseToken,
  purchased: p.purchaseState === 'purchased',
  jws: p.apple?.jwsRepresentation ?? null,
  // Apple answers the UUID in upper case; push-be's user ids are lower case.
  ...(p.apple?.appAccountToken ? { account: p.apple.appAccountToken.toLowerCase() } : {}),
})

/** The App Store through @exact/purchases (iOS). */
export const exactStore: StorePort = {
  unfinished: async () => (await unfinishedPurchases()).map(itemOf),
  owned: async () => (await listPurchases()).map(itemOf),
  finish: async (item) => {
    if (isConsumable(item.itemId)) await consume({ purchaseToken: item.purchaseToken })
    else await acknowledge({ purchaseToken: item.purchaseToken })
  },
}
