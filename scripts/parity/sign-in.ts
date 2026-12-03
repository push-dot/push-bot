// Signs push-bot in on the parity simulator against a local push-be (scripts/smoke/push-be-local.ts), lets that user in,
// and fills the account with scripts/parity/seed.sql. Local only: it reads the code from push-be-local's SMS recorder.
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { createSim } from './capture'

const psql = (pgUrl: string, args: string[]) => {
  const r = spawnSync('psql', [pgUrl, '-v', 'ON_ERROR_STOP=1', '-At', ...args], { encoding: 'utf8' })
  if (r.status !== 0) throw new Error(`psql: ${r.stderr.trim()}`)
  return r.stdout.trim()
}

const LOCAL = new Set(['127.0.0.1', 'localhost', '[::1]', '::1'])

// It writes an admission and seed rows straight into the database: refuse anything but this machine.
export const assertLocal = (origin: string, pgUrl: string) => {
  for (const url of [origin, pgUrl]) {
    let host = ''
    try {
      host = new URL(url).hostname
    } catch {
      throw new Error(`--sign-in: not a URL: ${url}`)
    }
    if (!LOCAL.has(host)) throw new Error(`--sign-in writes to the database and reads SMS codes: only a local push-be and Postgres, not ${host}`)
  }
}

export const signIn = async (udid: string, origin: string, pgUrl: string, phone = '01055550101') => {
  assertLocal(origin, pgUrl)
  const sim = createSim(udid)
  sim.relaunch('app.push.bot', 'light')
  if (sim.tree().nodes.some((n) => n.label === '휴대폰 번호로 시작하기')) {
    sim.tap('휴대폰 번호로 시작하기')
    sim.type(phone)
    sim.tap('인증번호 받기')
    const intl = `+82${phone.slice(1)}`
    const { code } = (await (await fetch(`${origin}/__smoke/sms?phone=${encodeURIComponent(intl)}`)).json()) as { code: string }
    sim.type(code)
    sim.tap('확인')
    sim.tap('전체 동의')
    sim.tap('동의하고 시작하기')
  }
  const intl = `+82${phone.slice(1)}`
  const user = psql(pgUrl, ['-c', `select id from users where phone = '${intl}'`])
  if (!user) throw new Error(`no user for ${intl}: sign-in did not finish`)
  // A fresh database has no open seats configured; the parity account enters as staff. The app makes the Push Bot on its
  // own, so the seed is checked by its first Bot's id, not by an empty list.
  psql(pgUrl, [
    '-c',
    `insert into bot_access (user_id, status, source, admitted_at, invites_left) values ('${user}', 'ADMITTED', 'STAFF', now(), 2) on conflict (user_id) do update set status = 'ADMITTED', source = 'STAFF', seat = null, admitted_at = now()`,
  ])
  if (psql(pgUrl, ['-c', `select count(*) from bots where user_id = '${user}' and id = 'b0000000-0000-4000-8000-000000000001'`]) === '0')
    psql(pgUrl, ['-v', `u='${user}'`, '-f', join(import.meta.dir, 'seed.sql')])
  return user
}
