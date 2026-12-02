import { A2UI_NOT_ANSWERABLE, A2UI_OK, type A2uiReply, a2uiFailure, answerRequest, type CardInput, surfaceOf } from '../domain/a2ui'
import { DomainError } from '../domain/errors'
import { answerCard, retryCard } from './api/a2ui'
import type { ApiClient } from './api/client'

const settle = (reply: Promise<A2uiReply>) =>
  reply.catch((error: unknown) => {
    if (error instanceof DomainError) return a2uiFailure(error.failure)
    throw error
  })

/** Answers and reopens Bot cards. A refusal the server or the network gives is a reply the card shows, never a throw. */
export const createCards = (api: ApiClient) => ({
  answer: (botId: string, card: CardInput, optionId: string, optionIds: readonly string[]): Promise<A2uiReply> => {
    const parsed = surfaceOf(card)
    const body = optionIds.length > 0 ? { optionId, optionIds: [...optionIds] } : { optionId }
    const request = parsed.ok ? answerRequest(botId, parsed.surface, body) : undefined
    if (!request) return Promise.resolve(a2uiFailure({ code: A2UI_NOT_ANSWERABLE }))
    return settle(answerCard(api, request.path, request.body).then(({ resumed }) => A2UI_OK(resumed)))
  },
  retry: (botId: string, cardId: string): Promise<A2uiReply> => settle(retryCard(api, botId, cardId).then(() => A2UI_OK(false))),
})
