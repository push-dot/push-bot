import type { Result, Sources } from '../../app.contract.d.ts'
import { servicesFor } from '../../data/runtime'
import { accessOf } from '../../domain/access'

export const authSources = {
  // shortcut: admission is always granted until push-be exposes the invite check (plan §9); swap 'admitted' for that answer then.
  access: (_args, store): Result<'access'> => accessOf(servicesFor(store).sessions.load(), 'admitted'),
} satisfies Partial<Sources>
