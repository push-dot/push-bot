import { expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { REFRESH_RESUME_DELAY_MS, RESUME_DELAYS_MS } from '../domain/chat/constants'

// A Contract timer takes a literal interval, so screens/chat/chat.contract spells each resume delay as its own task.
// A delay with no task leaves the run on 생각 중 for good: this reads the tasks back and checks they cover every delay.
const chat = readFileSync(join(import.meta.dir, '../screens/chat/chat.contract'), 'utf8')

const fired = (delay: number) =>
  [...chat.matchAll(/task \w+ when view\.link == "resume" and view\.delayMs (==|<) (\d+) key=view\.version\n\s+after\((\d+), resume\)/g)].some(
    ([, op, bound, after]) => (op === '==' ? delay === Number(bound) && Number(after) === delay : delay < Number(bound) && Number(after) <= 1),
  )

test('every resume delay the stream can ask for has a chat task that waits that long', () => {
  for (const delay of [...RESUME_DELAYS_MS, REFRESH_RESUME_DELAY_MS]) expect({ delay, fired: fired(delay) }).toEqual({ delay, fired: true })
})
