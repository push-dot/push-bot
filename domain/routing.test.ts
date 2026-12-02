import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { linkDestination, pathOf, pushDestination, targetDestination } from './routing'

describe('notification targets', () => {
  test('bot opens its chat at the message, conversation opens Bot home, posting leaves the app', () => {
    expect(pathOf(targetDestination({ kind: 'bot', id: 'b1', messageId: 'm1' }))).toBe('/bots/b1?at=m1')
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

describe('push payloads', () => {
  test('read the same shape as a notification target', () => {
    expect(pathOf(pushDestination({ kind: 'bot', id: 'b1', messageId: 'm1' }))).toBe('/bots/b1?at=m1')
    expect(pathOf(pushDestination({ kind: 'bot', id: 'b1', messageId: 7 }))).toBe('/bots/b1')
  })
  test('anything malformed goes nowhere', () => {
    for (const data of [null, undefined, 'bot', 3, {}, { kind: 'bot' }, { kind: 1, id: 'b' }]) expect(pushDestination(data)).toEqual({ kind: 'none' })
  })
})

describe('links', () => {
  test('pushbot://bots/<id> and the path the router hands over open the chat', () => {
    expect(linkDestination('pushbot://bots/b1')).toEqual({ kind: 'chat', botId: 'b1', at: '' })
    expect(linkDestination('pushbot://bots/b1?at=m1')).toEqual({ kind: 'chat', botId: 'b1', at: 'm1' })
    expect(pathOf(linkDestination('/bots/b1?at=m%201'))).toBe('/bots/b1?at=m%201')
  })
  test('invite links keep the code upper-cased', () => {
    expect(linkDestination('pushbot://invite/abcd1234')).toEqual({ kind: 'invite', code: 'ABCD1234' })
    expect(pathOf(linkDestination('/invite/abcd1234'))).toBe('/invite/ABCD1234')
  })
  test('the app root is Bot home and unknown links go nowhere', () => {
    expect(linkDestination('pushbot://')).toEqual({ kind: 'home' })
    expect(linkDestination('/')).toEqual({ kind: 'home' })
    for (const link of ['', 'https://example.com/bots/b1', 'pushbot://bots/', 'pushbot://invite/short', 'pushbot://elsewhere/1'])
      expect(linkDestination(link)).toEqual({ kind: 'none' })
  })
})

describe('the table against app.contract', () => {
  const routes = readFileSync(new URL('../app.contract', import.meta.url), 'utf8')
  test('every path the table builds matches a declared route', () => {
    for (const pattern of ['/bots/:botId', '/invite/:code']) expect(routes).toContain(`"${pattern}"`)
    expect(routes).toMatch(/tab bots "\/"/)
  })
})
