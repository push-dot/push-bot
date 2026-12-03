import { expect, test } from 'bun:test'
import { jobsLinks, postingLinks, postingsLinks } from './links'

test('a posting opens in the Push app first and on the web as a fallback', () => {
  expect(postingLinks('p1')).toEqual({
    app: 'push://postings/p1',
    web: 'https://push-fo-web.youngjoon568.workers.dev/postings/p1',
  })
})

test('a posting id stays one path segment, so a card cannot point the link at another page or query', () => {
  expect(postingLinks('../me?x=1#y')).toEqual({
    app: 'push://postings/..%2Fme%3Fx%3D1%23y',
    web: 'https://push-fo-web.youngjoon568.workers.dev/postings/..%2Fme%3Fx%3D1%23y',
  })
})

test('the jobs list opens in the Push app first and on the web as a fallback', () => {
  expect(jobsLinks()).toEqual({ app: 'push://jobs', web: 'https://push-fo-web.youngjoon568.workers.dev/jobs' })
})

test('the posting list opens in the Push app first and on the web as a fallback', () => {
  expect(postingsLinks()).toEqual({ app: 'push://postings', web: 'https://push-fo-web.youngjoon568.workers.dev/postings' })
})
