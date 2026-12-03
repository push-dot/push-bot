// Reads push-bot style values from Contract: the attributes on one view line, the `class` styles from
// theme/tokens.contract, and the `push.*` colors from app.forma.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { Color, Raw, type Val } from './fo'
import { splitTop } from './scan'

export type PbTarget = {
  file: string // e.g. screens/bots/home.contract
  find: string // text on the view line, e.g. `text row.name`
  nth?: number // which match, from 1
}

export type PbElement = { values: Record<string, Val>; file: string; line: number }

export const formaColors = (forma: string) => {
  const out: Record<string, Color> = {}
  for (const [, name, value] of forma.matchAll(/^\s+([\w.]+) = (.+?)\s*$/gm)) {
    const pair = /^light-dark\((.+), (.+)\)$/.exec(value as string)
    const fixed = (value as string).replace(/\s+scheme=fixed$/, '')
    out[name as string] = pair ? new Color(pair[1] as string, pair[2] as string, name) : new Color(fixed, fixed, name)
  }
  return out
}

export const styleClasses = (tokens: string) => {
  const out: Record<string, Record<string, string>> = {}
  for (const [, name, body] of tokens.matchAll(/^style (\w+)\n((?: {2}.*\n?)+)/gm)) out[name as string] = attrsOf((body as string).trim())
  return out
}

const unquote = (v: string) => (/^".*"$/.test(v) ? v.slice(1, -1) : v)

export const attrsOf = (text: string) => {
  const out: Record<string, string> = {}
  for (const { text: token } of splitTop(text, (ch) => ch === ' ' || ch === ',')) {
    const eq = token.indexOf('=')
    if (eq > 0 && /^[\w-]+$/.test(token.slice(0, eq).trim())) out[token.slice(0, eq).trim()] = token.slice(eq + 1).trim()
  }
  return out
}

const value = (v: string, colors: Record<string, Color>): Val => {
  const s = unquote(v)
  if (/^-?(\d+\.?\d*|\.\d+)$/.test(s)) return Number(s)
  if (colors[s]) return colors[s]
  if (/^#[0-9a-fA-F]{3,8}$|^rgba?\(|^transparent$/.test(s)) return new Color(s, s)
  if (/^".*"$/.test(v)) return s
  return new Raw(v)
}

export const createPb = (root: string) => {
  const colors = formaColors(readFileSync(join(root, 'app.forma'), 'utf8'))
  const classes = styleClasses(readFileSync(join(root, 'theme/tokens.contract'), 'utf8'))
  const element = (target: PbTarget): PbElement => {
    const lines = readFileSync(join(root, target.file), 'utf8').split('\n')
    const hits = lines.flatMap((l, i) => (l.includes(target.find) ? [i] : []))
    const index = hits[(target.nth ?? 1) - 1]
    if (index === undefined) throw new Error(`"${target.find}" not in push-bot ${target.file}`)
    const line = (lines[index] as string).trim()
    // `Mascot(size=52, ...)` is a component call; anything else is `<element> <first arg> attr=value ...`.
    const call = /^[A-Z]\w*\((.*)\)$/.exec(line)
    const attrs = attrsOf(call ? (call[1] as string) : line)
    const values: Record<string, Val> = {}
    for (const name of (attrs.class ?? '').split(/[\s,[\]]+/).filter(Boolean)) {
      for (const [k, v] of Object.entries(classes[name] ?? {})) values[k] = value(v, colors)
      if (classes[name]) values.__class = name
    }
    for (const [k, v] of Object.entries(attrs)) if (k !== 'class') values[k] = value(v, colors)
    return { values, file: target.file, line: index + 1 }
  }
  return { element, colors, classes }
}
