#!/usr/bin/env bun
// bun run parity [--capture [--sign-in]] [--only <key,key>] [--out <dir>] [--summary <svg>]
// Code half always: fo-mobile at push-fe PUSH_FE_REF's submodule commit against this checkout's Contract.
// --capture adds the simulator half: FO_SIM (default "parity-fo") runs fo-mobile in mock mode, PB_SIM runs push-bot.
// --sign-in first signs push-bot in on PB_SIM against PUSH_BOT_API_ORIGIN's local push-be and seeds PG_URL.
import { spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { showPushFe, showSubmodule, submoduleCommit } from '../lib/upstream'
import { loadDesignTokens } from '../sync-tokens'
import { type CaptureResult, runCapture } from './capture'
import { runCode } from './code'
import { createFo, themeOf } from './fo'
import { html, markdown, svg } from './report'
import { CONSENT_DEVICE, SCREENS } from './screens'
import { signIn } from './sign-in'

const ROOT = resolve(import.meta.dir, '../..')
const FO_MOBILE = 'apps/fo-mobile'

const arg = (name: string) => {
  const i = process.argv.indexOf(name)
  return i < 0 ? undefined : process.argv[i + 1]
}

const readUpstream = (id: string) => {
  const [repo, path] = id.split(':') as [string, string]
  try {
    return repo === 'fe' ? showPushFe(path) : showSubmodule(FO_MOBILE, path)
  } catch {
    return undefined
  }
}

const simOf = (nameOrUdid: string) => {
  const list = JSON.parse(spawnSync('xcrun', ['simctl', 'list', 'devices', '-j'], { encoding: 'utf8' }).stdout) as {
    devices: Record<string, { udid: string; name: string; deviceTypeIdentifier: string }[]>
  }
  const hit = Object.values(list.devices)
    .flat()
    .find((d) => d.udid === nameOrUdid || d.name === nameOrUdid)
  if (!hit) throw new Error(`no simulator named ${nameOrUdid}`)
  return hit
}
const udidOf = (nameOrUdid: string) => simOf(nameOrUdid).udid

// The consent tap is a point on screen; on another device it would land somewhere else without failing.
const foUdid = () => {
  const sim = simOf(process.env.FO_SIM ?? 'parity-fo')
  if (!sim.deviceTypeIdentifier.endsWith(CONSENT_DEVICE) && !process.env.FO_CONSENT_POINT)
    throw new Error(`FO_SIM is ${sim.deviceTypeIdentifier}: set FO_CONSENT_POINT=x,y for fo-mobile's consent button on it`)
  return sim.udid
}

const out = resolve(arg('--out') ?? process.env.PARITY_OUT ?? join(tmpdir(), 'push-bot-parity'))
mkdirSync(out, { recursive: true })

const fo = createFo(readUpstream, themeOf(await loadDesignTokens()))
const only = arg('--only')?.split(',')
const screens = only ? SCREENS.filter((s) => only.includes(s.key)) : SCREENS
const code = runCode(fo, ROOT, screens)

let capture: CaptureResult[] = []
if (process.argv.includes('--capture')) {
  const pbSim = process.env.PB_SIM
  if (!pbSim) throw new Error('PB_SIM: the simulator push-bot is installed and signed in on')
  if (process.argv.includes('--sign-in'))
    await signIn(udidOf(pbSim), process.env.PUSH_BOT_API_ORIGIN ?? 'http://127.0.0.1:8787', process.env.PG_URL ?? 'postgres://push@127.0.0.1:5488/push')
  capture = runCapture(
    screens,
    [
      { name: 'fo', udid: foUdid(), bundle: 'app.push.mobile' },
      { name: 'pb', udid: udidOf(pbSim), bundle: 'app.push.bot' },
    ],
    out,
  )
}

const pbCommit = spawnSync('git', ['-C', ROOT, 'rev-parse', '--short', 'HEAD'], { encoding: 'utf8' }).stdout.trim()
const meta = {
  foCommit: submoduleCommit(FO_MOBILE).slice(0, 8),
  pbCommit,
  when: new Date().toISOString(),
  device: capture.length ? `시뮬레이터 ${process.env.FO_SIM ?? 'parity-fo'}, ${process.env.PB_SIM}` : undefined,
}
writeFileSync(join(out, 'index.html'), html(code, capture, meta))
writeFileSync(join(out, 'summary.md'), markdown(code, capture))
const summary = arg('--summary')
if (summary) writeFileSync(resolve(summary), svg(code, capture))
for (const r of code) console.log(`${r.title.padEnd(10)} 일치 ${r.same} 불일치 ${r.differ} 판정 불가 ${r.unknown}`)
console.log(`report   ${join(out, 'index.html')}`)
