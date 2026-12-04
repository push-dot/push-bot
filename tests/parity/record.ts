import { writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { record, scenarios } from './auth'

export const FIXTURE = resolve(import.meta.dir, '../../data/src/auth/fixtures/parity.json')

export const recordAll = async () => Promise.all(scenarios.map(record))

if (import.meta.main) writeFileSync(FIXTURE, `${JSON.stringify(await recordAll(), null, 1)}\n`)
