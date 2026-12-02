import { DomainError } from '../../domain/errors'
import type { ApiClient } from './client'

/** push-be `GET me/profile/changes/:id`: the fields a Bot run changed at once, and whether they were put back. */
export type ProfileChange = { id: string; fields: string[]; undone: boolean; createdAt: string }

/** `open`: it can be put back. `done`: it was. `gone`: the server no longer has it (fo-mobile hides the button). */
export type ChangeState = 'open' | 'done' | 'gone'

const path = (id: string) => `me/profile/changes/${encodeURIComponent(id)}`

export const changeState = async (api: ApiClient, id: string): Promise<ChangeState> => {
  try {
    return (await api.get<ProfileChange>(path(id))).undone ? 'done' : 'open'
  } catch (e) {
    if (e instanceof DomainError && e.failure.kind === 'notFound') return 'gone'
    throw e
  }
}

// fo-mobile useProfileUndo: a 409 means it can no longer be put back as asked, so its state is read again.
export const undoChange = async (api: ApiClient, id: string): Promise<{ state: ChangeState; failed: boolean }> => {
  try {
    await api.post(`${path(id)}/undo`)
    return { state: 'done', failed: false }
  } catch (e) {
    if (e instanceof DomainError && e.failure.kind === 'conflict') return { state: await changeState(api, id), failed: false }
    return { state: 'open', failed: true }
  }
}
