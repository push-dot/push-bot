import { describe, expect, test } from 'bun:test'
import { linkDestination, pathOf, targetDestination } from './routing'

describe('notification targets', () => {
  test('bot opens its chat, conversation opens Bot home, posting leaves the app', () => {
    expect(pathOf(targetDestination({ kind: 'bot', id: 'b1' }))).toBe('/bots/b1')
    expect(pathOf(targetDestination({ kind: 'conversation', id: 'c1' }))).toBe('/')
    expect(targetDestination({ kind: 'posting', id: 'p1' })).toEqual({ kind: 'posting', id: 'p1' })
    expect(pathOf(targetDestination({ kind: 'posting', id: 'p1' }))).toBe('')
  })
  test('kinds the app has no screen for stay put', () => {
    for (const kind of ['offer', 'post', 'calendar', 'activity', 'x']) expect(targetDestination({ kind, id: '1' })).toEqual({ kind: 'none' })
    expect(targetDestination({ kind: 'bot', id: '' })).toEqual({ kind: 'none' })
  })
})

describe('links', () => {
  test('pushbot://bots/<id> and the path the router hands over are one link, query kept', () => {
    expect(linkDestination('pushbot://bots/b1')).toEqual({ kind: 'chat', botId: 'b1', search: '' })
    expect(linkDestination('/bots/b1')).toEqual({ kind: 'chat', botId: 'b1', search: '' })
    expect(pathOf(linkDestination('pushbot:///bots/b1?at=a1'))).toBe('/bots/b1?at=a1')
  })
  test('invite links keep the code upper-cased, and only by their path', () => {
    expect(linkDestination('pushbot://invite/abcd1234')).toEqual({ kind: 'invite', code: 'ABCD1234' })
    expect(pathOf(linkDestination('/invite/abcd1234'))).toBe('/invite/ABCD1234')
    for (const link of ['abcd1234', 'invite12', 'pushbot://invite/short', 'https://x.dev/invite/ABCD1234'])
      expect(linkDestination(link)).toEqual({ kind: 'none' })
  })
  test('the app root is Bot home and unknown links go nowhere', () => {
    expect(linkDestination('pushbot://')).toEqual({ kind: 'home' })
    expect(linkDestination('/')).toEqual({ kind: 'home' })
    for (const link of ['', 'https://example.com/bots/b1', 'pushbot://bots/', 'pushbot://elsewhere/1']) expect(linkDestination(link)).toEqual({ kind: 'none' })
  })
})
