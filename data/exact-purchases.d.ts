// @exact/purchases ships an Exact interface (exact.json), not TypeScript: the part of it this app's data code calls.
declare module '@exact/purchases' {
  export type PurchaseDetails = {
    itemId: string
    purchaseToken: string
    purchaseState: 'purchased' | 'pending'
    apple: { jwsRepresentation: string | null; appAccountToken: string | null } | null
  }
  export type PurchasesStatus = { available: boolean; store: 'app-store' | 'google-play' | 'none' }
  export const purchasesStatus: () => Promise<PurchasesStatus>
  /** What the person holds now. */
  export const listPurchases: () => Promise<PurchaseDetails[]>
  /** What the store delivered and the app has not finished. */
  export const unfinishedPurchases: () => Promise<PurchaseDetails[]>
  export const acknowledge: (options: { purchaseToken: string }) => Promise<void>
  export const consume: (options: { purchaseToken: string }) => Promise<void>
}
