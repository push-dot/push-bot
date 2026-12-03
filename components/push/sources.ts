import type { Sources } from '../../app.contract.d.ts'
import { servicesFor } from '../../data/runtime'

export const pushSources = {
  pushRegister: ([subscription], store) => servicesFor(store).push.register(subscription),
} satisfies Partial<Sources>
