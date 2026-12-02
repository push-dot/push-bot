import { expect, test } from 'bun:test'
import { failureFrom, kindOfStatus } from './errors'

test('each status maps to the kind a screen branches on', () => {
  expect([0, 400, 401, 403, 404, 409, 422, 429, 500, 503, 418].map(kindOfStatus)).toEqual([
    'network',
    'invalid',
    'unauthorized',
    'forbidden',
    'notFound',
    'conflict',
    'invalid',
    'rateLimited',
    'server',
    'server',
    'unknown',
  ])
})

test('the server error envelope keeps its code, message and details', () => {
  const body = { error: { code: 'REVISION_CONFLICT', message: 'stale', details: { revision: 3 } } }
  expect(failureFrom(409, body)).toEqual({
    kind: 'conflict',
    status: 409,
    code: 'REVISION_CONFLICT',
    message: 'stale',
    details: { revision: 3 },
  })
})

test('a body without the envelope falls back to a generic code', () => {
  expect(failureFrom(502, '<html>', 'Bad Gateway')).toEqual({
    kind: 'server',
    status: 502,
    code: 'HTTP_ERROR',
    message: 'Bad Gateway',
    details: null,
  })
})
