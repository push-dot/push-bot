import { HTTP_ACCEPTED } from '../../domain/constants'
import type { ApiClient } from './client'
import type { A2uiAnswerContext } from './contract/a2ui'
import type { CardAnswer } from './contract/bot-contract'

/** POST bots/{botId}/approvals/{cardId}. 202 means the answer started the run again: the chat follows the stream. */
export const answerCard = async (api: ApiClient, path: string, body: A2uiAnswerContext) => {
  const { status } = await api.withStatus<CardAnswer>('POST', path, { body })
  return { resumed: status === HTTP_ACCEPTED }
}
