import type { Sources } from '../../app.contract.d.ts'
import { termsSources } from '../../components/terms/sources'
import { servicesFor } from '../../data/runtime'

export const authSources = {
  ...termsSources,
  access: (_args, store) => servicesFor(store).entry.access(),
  sendCode: ([phone], store) => servicesFor(store).entry.sendCode(phone),
  verifyCode: ([phone, code], store) => servicesFor(store).entry.verifyCode(phone, code),
  agreeTerms: ([marketing], store) => servicesFor(store).entry.agreeTerms(marketing),
  recheck: (_args, store) => servicesFor(store).entry.recheck(),
  signOut: (_args, store) => servicesFor(store).entry.signOut(),
  keepInvite: ([link], store) => Promise.resolve(servicesFor(store).entry.keepInvite(link)),
} satisfies Partial<Sources>
