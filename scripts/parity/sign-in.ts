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

export const signIn = async (udid: string, origin: string, pgUrl: string, phone = '01055550101') => {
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
  // A fresh database has no open seats configured; the parity account enters as staff.
  psql(pgUrl, [
    '-c',
    `insert into bot_access (user_id, status, source, admitted_at, invites_left) values ('${user}', 'ADMITTED', 'STAFF', now(), 2) on conflict (user_id) do update set status = 'ADMITTED', source = 'STAFF', seat = null, admitted_at = now()`,
  ])
  if (psql(pgUrl, ['-c', `select count(*) from bots where user_id = '${user}'`]) === '0')
    psql(pgUrl, ['-v', `u='${user}'`, '-f', join(import.meta.dir, 'seed.sql')])
  return user
}
