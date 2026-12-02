#!/usr/bin/env bun
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { pushFeCommit, showPushFe, showSubmodule, submoduleCommit, writeOrCheck } from './lib/upstream'

const DESIGN_TOKENS = 'packages/design-system/src/tokens.ts'
const FO_MOBILE = 'apps/fo-mobile'
const MOBILE_TOKENS = 'src/theme/tokens.ts'
const ROOT = resolve(import.meta.dir, '..')

type Mode = Record<string, string>
type DesignTokens = {
  colors: { light: Mode; dark: Mode }
  typography: Record<string, { fontSize: number; lineHeight: number; fontWeight: number; letterSpacing: number }>
  radius: Record<string, number>
}

const COLOR = /^(#[0-9a-fA-F]{3,8}|rgba?\([^()]*\))$/

const loadDesignTokens = async (): Promise<DesignTokens> => {
  const dir = mkdtempSync(join(tmpdir(), 'push-tokens-'))
  try {
    const file = join(dir, 'tokens.ts')
    writeFileSync(file, showPushFe(DESIGN_TOKENS))
    return (await import(file)) as DesignTokens
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

export const mobilePairs = (source: string, dark: Mode): Record<string, [string, string]> => {
  const pairs: Record<string, [string, string]> = {}
  const pattern = /export const (\w+) = \{ light: '([^']+)', dark: (?:'([^']+)'|palette\.dark\.(\w+)) \} as const/g
  for (const [, name, light, darkValue, darkRef] of source.matchAll(pattern)) {
    const resolved = darkValue ?? (darkRef ? dark[darkRef] : undefined)
    if (name && light && resolved) pairs[name] = [light, resolved]
  }
  return pairs
}

export const TOKEN_PREFIX = 'push.'

export const tokenLine = (name: string, light: string, dark: string) =>
  light === dark ? `  ${name} = ${light}  scheme=fixed` : `  ${name} = light-dark(${light}, ${dark})`

export const formaBody = (tokens: DesignTokens, mobile: Record<string, [string, string]>) => {
  const { light, dark } = tokens.colors
  const design = Object.keys(light)
    .filter((name) => COLOR.test(light[name] ?? '') && COLOR.test(dark[name] ?? ''))
    .map((name) => tokenLine(TOKEN_PREFIX + name, light[name] as string, dark[name] as string))
  const extra = Object.entries(mobile)
    .filter(([, [l, d]]) => COLOR.test(l) && COLOR.test(d))
    .map(([name, [l, d]]) => tokenLine(TOKEN_PREFIX + name, l, d))
  return ['forma push', '', 'theme', tokenLine('AccentColor', light.ac as string, dark.ac as string), ...design, ...extra, ''].join('\n')
}

const round = (value: number) => Math.round(value * 100) / 100

export const stylesBody = (tokens: DesignTokens) => {
  const type = Object.entries(tokens.typography).map(
    ([name, t]) =>
      `style ${name}\n  font-size=${t.fontSize} line-height="${t.lineHeight}px" font-weight=${t.fontWeight} letter-spacing=${round(t.fontSize * t.letterSpacing)}\n`,
  )
  const radius = Object.entries(tokens.radius).map(([name, value]) => `style radius${name[0]?.toUpperCase()}${name.slice(1)}\n  border-radius=${value}\n`)
  return [...type, ...radius].join('\n')
}

if (import.meta.main) {
  const commit = pushFeCommit()
  const tokens = await loadDesignTokens()
  const mobile = mobilePairs(showSubmodule(FO_MOBILE, MOBILE_TOKENS), tokens.colors.dark)
  const note = (file: string) =>
    `// Generated from push-fe ${file} at ${commit} by scripts/sync-tokens.ts.\n// Do not edit. Run \`bun scripts/sync-tokens.ts --write\` to generate again.\n`
  writeOrCheck([
    {
      target: join(ROOT, 'app.forma'),
      header: note(`${DESIGN_TOKENS} and fo-mobile ${MOBILE_TOKENS} (${submoduleCommit(FO_MOBILE)})`),
      body: formaBody(tokens, mobile),
    },
    { target: join(ROOT, 'theme/tokens.contract'), header: note(DESIGN_TOKENS), body: stylesBody(tokens) },
  ])
}
