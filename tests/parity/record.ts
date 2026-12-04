import { writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { record, scenarios } from './auth'
import { botScenarios, recordBots } from './bots'

export const FIXTURES = {
  auth: resolve(import.meta.dir, '../../data/src/auth/fixtures/parity.json'),
  bots: resolve(import.meta.dir, '../../data/src/bots/fixtures/parity.json'),
  chat: resolve(import.meta.dir, '../../data/src/chat/fixtures/parity.json'),
}

const recordChats = async () => {
  await import('./exact-stubs')
  const { chatScenarios, recordChat } = await import('./chat')
  return Promise.all(chatScenarios.map(recordChat))
}

export const recordAll = async () => {
  const zone = process.env.TZ
  process.env.TZ = 'Asia/Seoul'
  try {
    return {
      auth: await Promise.all(scenarios.map(record)),
      bots: await Promise.all(botScenarios.map(recordBots)),
      chat: await recordChats(),
    }
  } finally {
    if (zone === undefined) delete process.env.TZ
    else process.env.TZ = zone
  }
}

if (import.meta.main) {
  const all = await recordAll()
  for (const [name, path] of Object.entries(FIXTURES)) writeFileSync(path, `${JSON.stringify(all[name as keyof typeof all], null, 1)}\n`)
}
