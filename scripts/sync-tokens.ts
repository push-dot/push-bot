#!/usr/bin/env bun
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { pushFeCommit, showPushFe, showSubmodule, submoduleCommit, writeOrCheck } from './lib/upstream'

const DESIGN_TOKENS = 'packages/design-system/src/tokens.ts'
const FO_MOBILE = 'apps/fo-mobile'
const MOBILE_TOKENS = 'src/theme/tokens.ts'
const CHAT_CONSTANTS = 'src/features/chat/constants.ts'
const ROOT = resolve(import.meta.dir, '..')

type Mode = Record<string, string>
type Type = { fontSize: number; lineHeight: number; fontWeight: number; letterSpacing: number }
export type DesignTokens = {
  colors: { light: Mode; dark: Mode }
  typography: Record<string, Type>
  largeText?: Record<string, { fontSize: number; lineHeight: number }>
  spacing?: Record<string, number>
  radius: Record<string, number>
  shadows?: { light: Mode; dark: Mode }
  tile?: Mode
  glow?: Mode
  photo?: Mode
  toast?: Mode
}

export const TOKEN_PREFIX = 'push.'

const COLOR = /^(#[0-9a-fA-F]{3,8}|rgba?\([^()]*\))$/
const COLOR_IN = /(rgba?\([^()]*\)|#[0-9a-fA-F]{3,8})/

export const loadDesignTokens = async (): Promise<DesignTokens> => {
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

export const mobileStrings = (source: string): Mode =>
  Object.fromEntries([...source.matchAll(/export const (\w+) = '([^']+)'/g)].map(([, name, value]) => [name as string, value as string]))

export const mobileGroups = (source: string): Record<string, Mode> =>
  Object.fromEntries(
    [...source.matchAll(/export const (\w+) = \{([^{}]*)\} as const/g)]
      .filter(([, , body]) => !/\blight:/.test(body ?? ''))
      .map(([, name, body]) => [
        name as string,
        Object.fromEntries([...(body ?? '').matchAll(/(\w+): '([^']+)'/g)].map(([, k, v]) => [k as string, v as string])),
      ]),
  )

export const tokenLine = (name: string, light: string, dark: string) =>
  light === dark ? `  ${name} = ${light}  scheme=fixed` : `  ${name} = light-dark(${light}, ${dark})`

const splitLayers = (shadow: string) => {
  const layers: string[] = []
  let depth = 0
  let current = ''
  for (const char of shadow) {
    if (char === '(') depth += 1
    if (char === ')') depth -= 1
    if (char === ',' && depth === 0) {
      layers.push(current.trim())
      current = ''
    } else current += char
  }
  return [...layers, current.trim()]
}

const layerParts = (layer: string) => {
  const color = layer.match(COLOR_IN)?.[1] ?? ''
  return { color, geometry: layer.replace(color, '').replace(/\s+/g, ' ').trim() }
}

const fixedShadow = (name: string, shadow: string) =>
  `  ${name}: box-shadow = ${splitLayers(shadow)
    .map(layerParts)
    .map(({ color, geometry }) => `${geometry} ${color}`)
    .join(', ')}`

const padded = (layers: { color: string; geometry: string }[], to: { geometry: string }[]) => [
  ...layers,
  ...to.slice(layers.length).map(({ geometry }) => ({ geometry, color: 'transparent' })),
]

const sameShape = (a: { geometry: string }[], b: { geometry: string }[]) => a.map((l) => l.geometry).join('|') === b.map((l) => l.geometry).join('|')

export const shadowLines = (name: string, light: string, dark: string = light) => {
  let lightLayers = splitLayers(light).map(layerParts)
  let darkLayers = splitLayers(dark).map(layerParts)
  lightLayers = padded(lightLayers, darkLayers)
  darkLayers = padded(darkLayers, lightLayers)
  if (!sameShape(lightLayers, darkLayers)) return [fixedShadow(`${name}Light`, light), fixedShadow(`${name}Dark`, dark)]
  const colors: string[] = []
  const layers = lightLayers.map(({ color, geometry }, i) => {
    const darkColor = darkLayers[i]?.color ?? color
    if (color === darkColor) return `${geometry} ${color}`
    colors.push(tokenLine(`${name}.c${i}`, color, darkColor))
    return `${geometry} ${name}.c${i}`
  })
  return [...colors, `  ${name}: box-shadow = ${layers.join(', ')}`]
}

const isColor = (value: string | undefined) => COLOR.test(value ?? '')

const camel = (snake: string) => snake.toLowerCase().replace(/_(\w)/g, (_, c: string) => c.toUpperCase())

/**
 * fo-mobile chat constants `X_SHADOW = (color: string) => \`…${color}…\``: a shadow drawn with one theme colour, which
 * its parameter names (COMPOSER_ATTACHMENT_SHADOW takes `line`). Each becomes `push.shadow.x` in both schemes.
 */
export const chatShadows = (source: string, light: Mode, dark: Mode) =>
  [...source.matchAll(/export const (\w+)_SHADOW = \((\w+): string\) => `([^`]*)`/g)].flatMap(([, name, param, body]) => {
    const l = light[param as string]
    const d = dark[param as string]
    if (!name || !body || !isColor(l) || !isColor(d)) return []
    const fill = (color: string) => body.replaceAll(`\${${param}}`, color)
    return shadowLines(`${TOKEN_PREFIX}shadow.${camel(name)}`, fill(l as string), fill(d as string))
  })

export const formaBody = (tokens: DesignTokens, mobileSource: string, chatSource = '') => {
  const { light, dark } = tokens.colors
  const named = (name: string) => TOKEN_PREFIX + name
  const colors = Object.keys(light)
    .filter((name) => isColor(light[name]) && isColor(dark[name]))
    .map((name) => tokenLine(named(name), light[name] as string, dark[name] as string))
  const colorShadows = Object.keys(light)
    .filter((name) => !isColor(light[name]) && !isColor(dark[name]))
    .flatMap((name) => shadowLines(named(`shadow.${name.replace(/Shadow$/, '')}`), light[name] as string, dark[name] as string))
  const pairs = Object.entries(mobilePairs(mobileSource, dark))
    .filter(([, [l, d]]) => isColor(l) && isColor(d))
    .map(([name, [l, d]]) => tokenLine(named(name), l, d))
  const singles = Object.entries(mobileStrings(mobileSource))
    .filter(([, value]) => isColor(value))
    .map(([name, value]) => tokenLine(named(name), value, value))
  const groups = (['tile', 'glow', 'photo', 'toast'] as const).flatMap((group) =>
    Object.entries(tokens[group] ?? {}).map(([name, value]) => tokenLine(named(`${group}.${name}`), value, value)),
  )
  const spacing = Object.entries(tokens.spacing ?? {}).map(([step, px]) => `  ${named(`sp${step}`)}: length = ${px}px`)
  const shadows = Object.keys(tokens.shadows?.light ?? {}).flatMap((name) =>
    shadowLines(named(`shadow.${name}`), tokens.shadows?.light[name] as string, tokens.shadows?.dark[name] as string),
  )
  const mobileShadows = Object.entries(mobileGroups(mobileSource))
    .filter(([group]) => /shadow/i.test(group))
    .flatMap(([group, values]) =>
      Object.entries(values).flatMap(([name, value]) =>
        shadowLines(named(`shadow.${group.replace(/shadow$/i, '')}${name[0]?.toUpperCase()}${name.slice(1)}`), value),
      ),
    )
  return [
    'forma push',
    '',
    'theme',
    tokenLine('AccentColor', light.ac as string, dark.ac as string),
    ...colors,
    ...pairs,
    ...singles,
    ...groups,
    ...spacing,
    ...shadows,
    ...colorShadows,
    ...mobileShadows,
    ...chatShadows(chatSource, light, dark),
    '',
  ].join('\n')
}

const round = (value: number) => Math.round(value * 100) / 100

// fo-mobile Text tightens iOS text under 16px by 0.0015em per px below 16 (src/shared/components/text-words.ts boardTracking).
export const tracking = (fontSize: number, em: number) => round(fontSize * em - (fontSize < 16 ? 0.0015 * (16 - fontSize) * fontSize : 0))

const typeStyle = (name: string, fontSize: number, lineHeight: number, t: Type) =>
  `style ${name}\n  font-size=${fontSize} line-height="${lineHeight}px" font-weight=${t.fontWeight} letter-spacing=${tracking(fontSize, t.letterSpacing)}\n`

export const stylesBody = (tokens: DesignTokens) => {
  const type = Object.entries(tokens.typography).map(([name, t]) => typeStyle(name, t.fontSize, t.lineHeight, t))
  const large = Object.entries(tokens.largeText ?? {}).flatMap(([name, l]) => {
    const t = tokens.typography[name]
    return t ? [typeStyle(`${name}Large`, l.fontSize, l.lineHeight, t)] : []
  })
  const radius = Object.entries(tokens.radius).map(([name, value]) => `style radius${name[0]?.toUpperCase()}${name.slice(1)}\n  border-radius=${value}\n`)
  return [...type, ...large, ...radius].join('\n')
}

if (import.meta.main) {
  const commit = pushFeCommit()
  const tokens = await loadDesignTokens()
  const mobile = showSubmodule(FO_MOBILE, MOBILE_TOKENS)
  const chat = showSubmodule(FO_MOBILE, CHAT_CONSTANTS)
  const note = (file: string) =>
    `// Generated from push-fe ${file} at ${commit} by scripts/sync-tokens.ts.\n// Do not edit. Run \`bun scripts/sync-tokens.ts --write\` to generate again.\n`
  writeOrCheck([
    {
      target: join(ROOT, 'app.forma'),
      header: note(`${DESIGN_TOKENS} and fo-mobile ${MOBILE_TOKENS}, ${CHAT_CONSTANTS} (${submoduleCommit(FO_MOBILE)})`),
      body: formaBody(tokens, mobile, chat),
    },
    { target: join(ROOT, 'theme/tokens.contract'), header: note(DESIGN_TOKENS), body: stylesBody(tokens) },
  ])
}
