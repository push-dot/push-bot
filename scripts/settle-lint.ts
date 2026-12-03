// A tap that opens a sheet, a menu or a route starts a transition (about 400 ms). A tap or type
// that comes before the transition ends can land off screen or mid-motion, which fails only
// under load. `clock data` lands replies but does not end motion, so only `clock settle` or
// `clock +N` (N >= SETTLE_MS) counts. See README, "화면 테스트".
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'

export const SETTLE_MS = 300

// Targets whose tap opens a sheet, a menu, an alert or a route (testIds this app uses for them).
// A long press ("contextmenu") and `back` open or close one too.
const OPENERS =
  /(bell|chat-name|settings|more|open|submit|logout|delete|remove|clear|export|action|alert-ok|confirm|save|create|agree|start|close|go|apply)$|^(menu|open|plan|add)-|^(qs-doc|schedule-add)$|^bot-/

export type Finding = { line: number; opened: string; step: string }

const stepOf = (text: string) => {
  const [verb = '', ...rest] = text.trim().split(/\s+/)
  return { verb, rest }
}
const targetOf = (rest: string[]) => (rest[0] ?? '').replace(/^"|"$/g, '')

export function unsettledTaps(source: string): Finding[] {
  const findings: Finding[] = []
  let opened: { line: number; text: string } | null = null
  source.split('\n').forEach((raw, index) => {
    const text = raw.trim()
    const { verb, rest } = stepOf(text)
    if (verb === 'test') opened = null
    if (verb === 'clock') {
      const arg = rest[0] ?? ''
      if (arg === 'settle' || (arg.startsWith('+') && Number(arg.slice(1)) >= SETTLE_MS)) opened = null
      return
    }
    if (verb === 'tap' || verb === 'type' || verb === 'pick') {
      if (opened) findings.push({ line: index + 1, opened: opened.text, step: text })
      const opens = verb === 'tap' && (rest.includes('contextmenu') || OPENERS.test(targetOf(rest)))
      opened = opens ? { line: index + 1, text } : null
      return
    }
    if (verb === 'back') opened = { line: index + 1, text }
  })
  return findings
}

export function contractTests(root: string): string[] {
  const out: string[] = []
  for (const name of readdirSync(root)) {
    if (name.startsWith('.') || name === 'node_modules') continue
    const path = join(root, name)
    if (statSync(path).isDirectory()) out.push(...contractTests(path))
    else if (name.endsWith('.test.contract')) out.push(path)
  }
  return out.sort()
}

if (import.meta.main) {
  let bad = 0
  for (const file of contractTests('.')) {
    for (const f of unsettledTaps(readFileSync(file, 'utf8'))) {
      bad++
      console.log(`${file}:${f.line}: ${f.step}  <- after ${f.opened}`)
    }
  }
  console.log(`${bad} unsettled`)
}
