import { expect, test } from 'bun:test'
import { postingLinks } from './links'

test('a posting opens in the Push app first and on the web as a fallback', () => {
  expect(postingLinks('p1')).toEqual({
    app: 'push://postings/p1',
    web: 'https://push-fo-web.youngjoon568.workers.dev/postings/p1',
  })
})
