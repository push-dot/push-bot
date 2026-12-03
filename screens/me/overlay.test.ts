import { expect, test } from 'bun:test'
import type { Result, Write } from '../../app.contract.d.ts'
import { meOverlay } from './overlay'

const settings = {
  loaded: true,
  name: '김푸시',
  initial: '김',
  profilePublic: true,
  notifications: [
    { key: 'notifyOffer', label: '제안 받음', sub: '', on: false },
    { key: 'notifyAiDone', label: 'Bot 작업 완료', sub: '', on: true },
  ],
  marketing: false,
  reference: true,
  readFiles: false,
  localeKey: 'ko',
  localeLabel: '한국어',
  localeOptions: [],
  themeOptions: [],
  toneKey: 'as_is',
  toneLabel: '말투 그대로',
  toneOptions: [],
  supportUrl: '',
  business: [],
} satisfies Result<'meSettings'>

const write = (source: string, args: unknown[], reply?: unknown) => ({ id: 1, mutation: 'changed', source, args, reply, answered: false }) as unknown as Write
const shown = (...writes: Write[]) => meOverlay('meSettings', [], settings as never, writes) as Result<'meSettings'>

test('a notification switch shows its new value before the reply', () => {
  const result = shown(write('meSetNotify', ['notifyOffer', true]))
  expect(result.notifications.map((n) => n.on)).toEqual([true, true])
})

test('the profile and read-files switches show their new value', () => {
  const result = shown(write('meSetNotify', ['profilePublic', false]), write('meSetNotify', ['allowAiReadMyFiles', true]))
  expect(result.profilePublic).toBe(false)
  expect(result.readFiles).toBe(true)
})

test('reference and marketing show their new value', () => {
  const result = shown(write('meSetReference', [false]), write('meSetMarketing', [true]))
  expect(result.reference).toBe(false)
  expect(result.marketing).toBe(true)
})

test('a picked language and tone show their label', () => {
  const result = shown(write('meSetTalk', ['locale', 'en']), write('meSetTalk', ['defaultTone', 'friendly']))
  expect(result.localeKey).toBe('en')
  expect(result.localeLabel).toBe('English')
  expect(result.toneKey).toBe('friendly')
})

test('a refused write goes back to the server value', () => {
  const result = shown(write('meSetNotify', ['notifyOffer', true], { ok: false, error: 'x' }))
  expect(result).toEqual(settings)
})

test('other sources show their answers', () => {
  expect(meOverlay('bots', [], {} as never, [])).toBeUndefined()
})

test('the last of two writes to one key is what shows', () => {
  const result = shown(write('meSetNotify', ['notifyOffer', true]), write('meSetNotify', ['notifyOffer', false]))
  expect(result.notifications.map((n) => n.on)).toEqual([false, true])
})

test('a refused write goes back while the next accepted one still shows', () => {
  const result = shown(
    write('meSetNotify', ['notifyOffer', true], { ok: false, error: 'x' }),
    write('meSetNotify', ['profilePublic', false], { ok: true, error: '' }),
  )
  expect(result.notifications.map((n) => n.on)).toEqual([false, true])
  expect(result.profilePublic).toBe(false)
})

test('a write that was answered but has no reply flag still shows once the server accepted it', () => {
  const accepted = { ...write('meSetTalk', ['defaultTone', 'friendly'], { ok: true, error: '' }), answered: true } as Write
  expect(shown(accepted).toneKey).toBe('friendly')
})

test('the home screen keys (access mode) leave the settings alone', () => {
  expect(shown(write('meSetTalk', ['aiAccessMode', 'ask']))).toEqual(settings)
})

test('an unknown notification key changes no row', () => {
  expect(shown(write('meSetNotify', ['notifyNothing', true])).notifications).toEqual(settings.notifications)
})
