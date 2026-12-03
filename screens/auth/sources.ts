import type { Sources } from '../../app.contract.d.ts'
import { termsSources } from '../../components/terms/sources'
import { recoverPurchases } from '../../data/purchases-runtime'
import { servicesFor } from '../../data/runtime'

export const authSources = {
  ...termsSources,
  // Entering the tabs settles store transactions left unverified, once per session (fo-mobile useRecoverPurchases).
  access: async (_args, store) => {
    const access = await servicesFor(store).entry.access()
    if (access.kind === 'admitted') await recoverPurchases(store)
    return access
  },
  sendCode: ([phone], store) => servicesFor(store).entry.sendCode(phone),
  verifyCode: ([phone, code], store) => servicesFor(store).entry.verifyCode(phone, code),
  agreeTerms: ([marketing], store) => servicesFor(store).entry.agreeTerms(marketing),
  recheck: (_args, store) => servicesFor(store).entry.recheck(),
  signOut: (_args, store) => servicesFor(store).entry.signOut(),
  openLink: ([link], store) => Promise.resolve(servicesFor(store).entry.openLink(link)),
} satisfies Partial<Sources>
