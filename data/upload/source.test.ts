import { expect, test } from 'bun:test'
import { memoryFs, memoryStore } from '../../tests/fakes'
import type { ExactInit } from '../api/client'
import { SESSION_SECRET } from '../auth/session-store'
import { createServices } from '../services'
import { INLINE_BODY_LIMIT, uploadSource } from './source'

const BASE = 'https://api.test/api/v1'
const store = () => memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: Date.now() + 600_000 }) })
const REPLY = { id: 's1', fileName: '이력서 "최종".pdf', mimeType: 'application/pdf', size: 3, status: 'STORED', jobId: 'j1' }

// What push-be's `ctx.request.formData()` reads from the body this module sent.
const formOf = async (init: ExactInit, fs: ReturnType<typeof memoryFs>) => {
  const body = (init.exactBodyFrom ? fs.files.get(init.exactBodyFrom) : init.body) as BodyInit
  return new Request(`${BASE}/sources`, { method: 'POST', headers: init.headers as Record<string, string>, body }).formData()
}

const setup = (file: Uint8Array) => {
  const fs = memoryFs({ 'app:/tmp/picked/1.pdf': file })
  const sent: { url: string; init: ExactInit; form: FormData }[] = []
  const fetch = async (url: string, init: ExactInit) => {
    sent.push({ url, init, form: await formOf(init, fs) })
    return new Response(JSON.stringify({ data: REPLY }), { status: 201, headers: { 'Content-Type': 'application/json' } })
  }
  const { api } = createServices({ store: store(), baseUrl: BASE, fetch, now: () => Date.now() })
  return { fs, sent, deps: { api, fs, boundary: () => 'pushbotBOUNDARY', nextId: () => '7' } }
}

const fail = (): never => {
  throw new Error('nothing was sent')
}

const picked = (size: number) => ({ path: 'app:/tmp/picked/1.pdf', name: '이력서 "최종".pdf', type: 'application/pdf', size })

test('a small file goes inline as multipart that a server form parser reads back', async () => {
  const bytes = new Uint8Array([0x25, 0x50, 0x44])
  const { sent, deps } = setup(bytes)
  expect(await uploadSource(deps, picked(3))).toEqual(REPLY)
  const { url, init, form } = sent[0] ?? fail()
  expect(url).toBe(`${BASE}/sources`)
  expect(init.exactBodyFrom).toBeUndefined()
  expect((init.headers as Record<string, string>)['Content-Type']).toBe('multipart/form-data; boundary=pushbotBOUNDARY')
  expect((init.headers as Record<string, string>).Authorization).toBe('Bearer t')
  expect(form.get('kind')).toBe('RESUME')
  const file = form.get('file') as File
  // A quote travels percent-encoded, as a browser's FormData sends it.
  expect(file.name).toBe('이력서 %22최종%22.pdf')
  expect(file.type).toBe('application/pdf')
  expect(new Uint8Array(await file.arrayBuffer())).toEqual(bytes)
})

test('a file past the inline bound is framed in an app file, sent with exactBodyFrom, then removed', async () => {
  const big = new Uint8Array(INLINE_BODY_LIMIT).fill(7)
  const { fs, sent, deps } = setup(big)
  await uploadSource(deps, picked(big.length))
  const { init, form } = sent[0] ?? fail()
  expect(init.exactBodyFrom).toBe('app:/tmp/upload/7.multipart')
  expect(init.body).toBeUndefined()
  const file = form.get('file') as File
  expect(file.size).toBe(big.length)
  expect(new Uint8Array(await file.arrayBuffer())).toEqual(big)
  expect(fs.files.has('app:/tmp/upload/7.multipart')).toBe(false)
})

test('a refused upload is a DomainError and leaves no framed file behind', async () => {
  const fs = memoryFs({ 'app:/tmp/picked/1.pdf': new Uint8Array(INLINE_BODY_LIMIT) })
  const fetch = async () => new Response(JSON.stringify({ error: { code: 'PAYLOAD_TOO_LARGE', message: 'too large' } }), { status: 413 })
  const { api } = createServices({ store: store(), baseUrl: BASE, fetch, now: () => Date.now() })
  await expect(uploadSource({ api, fs, boundary: () => 'b', nextId: () => '1' }, picked(INLINE_BODY_LIMIT))).rejects.toMatchObject({
    failure: { status: 413, code: 'PAYLOAD_TOO_LARGE' },
  })
  expect([...fs.files.keys()]).toEqual(['app:/tmp/picked/1.pdf'])
})

test('a Korean name picked in decomposed jamo goes up composed', async () => {
  const { sent, deps } = setup(new Uint8Array([0x25]))
  await uploadSource(deps, { ...picked(1), name: '게이트 이력서.pdf'.normalize('NFD') })
  const file = (sent[0] ?? fail()).form.get('file') as File
  expect(file.name).toBe('게이트 이력서.pdf'.normalize('NFC'))
})
