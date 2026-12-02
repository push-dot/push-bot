import { expect, test } from 'bun:test'
import { A2UI_NOT_ANSWERABLE } from '../domain/a2ui'
import { card } from '../tests/a2ui-fixtures'
import { fakeServer, json, memoryStore } from '../tests/fakes'
import { createCards } from './a2ui-cards'
import { createServices } from './services'

const BASE = 'https://api.test/api/v1'
const CARD = '00000000-0000-4000-8000-00000000c0de'

const cardsWith = (status: number, body: unknown) => {
  const server = fakeServer(() => json(status, body))
  const { api } = createServices({ store: memoryStore(), baseUrl: BASE, fetch: server.fetch, now: () => 0 })
  return { cards: createCards(api), calls: server.calls }
}

const frame = (name: string) => card(name)

test('an answer posts the body to the approvals route; 202 says the run resumed, 200 that it did not', async () => {
  const accepted = cardsWith(202, { data: { id: CARD, status: 'APPROVED', optionId: 'submit' } })
  expect(await accepted.cards.answer('b1', frame('choice-multiple'), 'resume', ['resume', 'cover_letter'])).toEqual({
    ok: true,
    resumed: true,
    code: '',
    message: '',
    retry: 'none',
  })
  expect(accepted.calls[0]).toMatchObject({
    method: 'POST',
    url: `${BASE}/bots/b1/approvals/${CARD}`,
    body: { optionId: 'resume', optionIds: ['resume', 'cover_letter'] },
  })
  const done = cardsWith(200, { data: { id: CARD, status: 'APPROVED', optionId: 'approve' } })
  expect(await done.cards.answer('b1', frame('approval-tool'), 'approve', [])).toMatchObject({ ok: true, resumed: false })
  expect(done.calls[0]?.body).toEqual({ optionId: 'approve' })
})

test('an expired card offers 다시 요청, a settled one nothing, any other failure the same answer again', async () => {
  const expired = cardsWith(410, { error: { code: 'APPROVAL_EXPIRED', message: 'the card expired' } })
  expect(await expired.cards.answer('b1', frame('approval-tool'), 'approve', [])).toEqual({
    ok: false,
    resumed: false,
    code: 'APPROVAL_EXPIRED',
    message: '시간이 지나서 답할 수 없어요.',
    retry: 'card',
  })
  const resolved = cardsWith(409, { error: { code: 'APPROVAL_ALREADY_RESOLVED', message: 'resolved' } })
  expect(await resolved.cards.answer('b1', frame('approval-tool'), 'approve', [])).toMatchObject({ ok: false, retry: 'none' })
  const down = cardsWith(503, { error: { code: 'UNAVAILABLE', message: 'down' } })
  expect(await down.cards.answer('b1', frame('approval-tool'), 'approve', [])).toMatchObject({ ok: false, retry: 'answer', message: '답을 보내지 못했어요.' })
})

test('a card that takes no answer is refused without a request', async () => {
  const { cards, calls } = cardsWith(200, { data: {} })
  expect(await cards.answer('b1', frame('result'), 'x', [])).toMatchObject({ ok: false, code: A2UI_NOT_ANSWERABLE, retry: 'none' })
  expect(await cards.answer('b1', { ...card('approval-tool'), messages: 'not json' }, 'x', [])).toMatchObject({ ok: false, code: A2UI_NOT_ANSWERABLE })
  expect(calls).toEqual([])
})

test('다시 요청 posts the retry route and reports a superseded card', async () => {
  const reopened = cardsWith(200, { data: { id: CARD, status: 'PENDING', openedAt: 'x', expiresAt: 'y' } })
  expect(await reopened.cards.retry('b1', CARD)).toMatchObject({ ok: true })
  expect(reopened.calls[0]).toMatchObject({ method: 'POST', url: `${BASE}/bots/b1/approvals/${CARD}/retry` })
  const superseded = cardsWith(409, { error: { code: 'APPROVAL_SUPERSEDED', message: 'moved on' } })
  expect(await superseded.cards.retry('b1', CARD)).toMatchObject({ ok: false, retry: 'none', message: '이미 지난 요청이에요.' })
})
