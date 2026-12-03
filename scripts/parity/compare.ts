// Puts fo-mobile (React Native style) and push-bot (Contract, CSS-like) values on one scale and compares them by value,
// so `theme.colors.t3` and `push.t3` match when their light and dark colors match, whatever their names.
import { Color, Raw, type Val } from './fo'

export const KEYS = [
  'fontSize',
  'lineHeight',
  'fontWeight',
  'letterSpacing',
  'color',
  'backgroundColor',
  'borderRadius',
  'borderBottomLeftRadius',
  'borderBottomRightRadius',
  'borderWidth',
  'borderColor',
  'paddingTop',
  'paddingRight',
  'paddingBottom',
  'paddingLeft',
  'marginTop',
  'marginRight',
  'marginBottom',
  'marginLeft',
  'gap',
  'width',
  'height',
  'minHeight',
  'minWidth',
  'maxWidth',
  'opacity',
] as const

const SIDES = ['Top', 'Right', 'Bottom', 'Left'] as const

const camel = (k: string) => k.replace(/-(\w)/g, (_, c: string) => c.toUpperCase())

// RN: a side beats its axis, which beats the shorthand.
const foBox = (style: Record<string, Val>, box: 'padding' | 'margin', out: Record<string, Val>) => {
  for (const side of SIDES) {
    const axis = side === 'Top' || side === 'Bottom' ? 'Vertical' : 'Horizontal'
    const logical = side === 'Left' ? 'Start' : side === 'Right' ? 'End' : ''
    const v = style[box + side] ?? (logical ? style[box + logical] : undefined) ?? style[box + axis] ?? style[box]
    if (v !== undefined) out[box + side] = v
  }
}

export const canonFo = (values: Record<string, Val>, extra: string[] = []) => {
  const out: Record<string, Val> = {}
  foBox(values, 'padding', out)
  foBox(values, 'margin', out)
  for (const k of [...KEYS, ...extra]) {
    if (k.startsWith('padding') || k.startsWith('margin')) continue
    const v = values[k]
    if (v === undefined) continue
    out[k] = k === 'fontWeight' && typeof v === 'string' ? Number(v) : typeof v === 'string' && /^#|^rgba?\(|^transparent$/.test(v) ? new Color(v, v) : v
  }
  return out
}

// push-bot lengths: a bare number is px, rem is 16px.
export const px = (v: Val): Val => {
  if (typeof v !== 'string') return v
  const m = /^(-?[\d.]+)(px|rem)$/.exec(v.trim())
  if (!m) return v
  return Number(m[1]) * (m[2] === 'rem' ? 16 : 1)
}

const pbBox = (values: Record<string, Val>, box: 'padding' | 'margin', out: Record<string, Val>) => {
  const short = values[box]
  if (short !== undefined) {
    const parts = typeof short === 'string' ? short.trim().split(/\s+/).map(px) : [short]
    const [t, r = t, b = t, l = r] = parts
    Object.assign(out, { [`${box}Top`]: t, [`${box}Right`]: r, [`${box}Bottom`]: b, [`${box}Left`]: l })
  }
  const block = values[`${box}-block`]
  const inline = values[`${box}-inline`]
  if (block !== undefined) Object.assign(out, { [`${box}Top`]: px(block), [`${box}Bottom`]: px(block) })
  if (inline !== undefined) Object.assign(out, { [`${box}Left`]: px(inline), [`${box}Right`]: px(inline) })
  for (const side of SIDES) {
    const v = values[`${box}-${side.toLowerCase()}`]
    if (v !== undefined) out[box + side] = px(v)
  }
}

export const canonPb = (values: Record<string, Val>, extra: string[] = []) => {
  const out: Record<string, Val> = {}
  pbBox(values, 'padding', out)
  pbBox(values, 'margin', out)
  for (const [k, v] of Object.entries(values)) {
    const key = camel(k)
    if (key.startsWith('padding') || key.startsWith('margin')) continue
    if ((KEYS as readonly string[]).includes(key) || extra.includes(key)) out[key] = px(v)
  }
  if (out.gap === undefined && values['row-gap'] !== undefined) out.gap = px(values['row-gap'])
  // `border="2px solid"` sets the width; a border chosen by a condition cannot be read, so its width is unjudged.
  const border = values.border
  if (out.borderWidth === undefined && border !== undefined)
    out.borderWidth =
      typeof border === 'string' && /^[\d.]+px\b/.test(border) ? Number.parseFloat(border) : new Raw(String(border instanceof Raw ? border.expr : border))
  // A bare line-height under 4 is a multiple of the font size, as in CSS.
  if (typeof out.lineHeight === 'number' && out.lineHeight < 4 && typeof out.fontSize === 'number') out.lineHeight *= out.fontSize
  // An element that sets `box-sizing="border-box"` already sizes like fo-mobile.
  return values['box-sizing'] === 'border-box' ? out : outerSize(out)
}

// fo-mobile (React Native) sizes include padding and border; an Exact box is content-box, so its size excludes them.
// The outer size is the push-bot value plus the element's own padding and border, which is what fo-mobile's value means.
const WIDTHS = ['width', 'minWidth', 'maxWidth'] as const
const HEIGHTS = ['height', 'minHeight'] as const

const plus = (size: Val, extra: Val[], isMin = false): Val => {
  if (size instanceof Raw || (isMin && size === 0)) return size // unread already; a zero minimum is no minimum in either box
  if (extra.some((e) => e !== undefined && typeof e !== 'number')) return new Raw(`${show(size)} + (padding or border not a number)`)
  const sum = (extra as number[]).reduce((a, b) => a + (b ?? 0), 0)
  if (sum === 0) return size
  if (typeof size === 'number') return size + sum
  // shortcut: a percent or calc of the parent has no single number once padding is added, so it stays unjudged; judge it by hand.
  return new Raw(`${show(size)} + ${sum}px`)
}

export const outerSize = (v: Record<string, Val>) => {
  const border = v.borderWidth === undefined ? [] : [v.borderWidth, v.borderWidth]
  for (const k of WIDTHS) if (v[k] !== undefined) v[k] = plus(v[k], [v.paddingLeft, v.paddingRight, ...border], k === 'minWidth')
  for (const k of HEIGHTS) if (v[k] !== undefined) v[k] = plus(v[k], [v.paddingTop, v.paddingBottom, ...border], k === 'minHeight')
  return v
}

const hex = (c: string) => {
  const s = c
    .trim()
    .toLowerCase()
    .replace(/\s+/g, '')
    .replace(/(^|[(,])\./g, '$10.')
  const short = /^#([0-9a-f])([0-9a-f])([0-9a-f])$/.exec(s)
  return short ? `#${short[1]}${short[1]}${short[2]}${short[2]}${short[3]}${short[3]}` : s
}

export const show = (v: Val): string => {
  if (v === undefined) return '없음'
  if (v instanceof Color) return v.light === v.dark ? `${v.token ? `${v.token} ` : ''}${v.light}` : `${v.token ? `${v.token} ` : ''}${v.light} / ${v.dark}`
  if (v instanceof Raw) return `\`${v.expr}\``
  if (typeof v === 'number') return String(Math.round(v * 100) / 100)
  return typeof v === 'object' ? JSON.stringify(v) : String(v)
}

export type Verdict = 'same' | 'diff' | 'fo-only' | 'pb-only' | 'unknown'

export const verdict = (fo: Val, pb: Val, lightOnly = false): Verdict => {
  if (fo instanceof Raw || pb instanceof Raw) return 'unknown'
  if (fo === undefined) return 'pb-only'
  if (pb === undefined) return 'fo-only'
  if (typeof fo === 'number' && typeof pb === 'number') return Math.abs(fo - pb) < 0.02 ? 'same' : 'diff'
  if (fo instanceof Color && pb instanceof Color) return hex(fo.light) === hex(pb.light) && (lightOnly || hex(fo.dark) === hex(pb.dark)) ? 'same' : 'diff'
  return String(fo) === String(pb) ? 'same' : 'diff'
}

export type Row = { key: string; fo: string; pb: string; verdict: Verdict }

// What a side that leaves a key out gets: RN and CSS agree on these, so leaving one out is not a difference.
const DEFAULTS: Record<string, Val> = {
  gap: 0,
  minWidth: 0,
  minHeight: 0,
  fontWeight: 400,
  letterSpacing: 0,
  opacity: 1,
  borderWidth: 0,
  backgroundColor: new Color('transparent', 'transparent'),
}
const fallback = (key: string) => (/^(padding|margin)/.test(key) ? 0 : DEFAULTS[key])

export const TEXT_KEYS = ['fontSize', 'lineHeight', 'fontWeight', 'letterSpacing', 'color']

export type DiffOptions = {
  inherit?: Color // the color a push-bot text takes from its screen, which every screen sets to push.t1
  foOpen?: boolean // fo-mobile's style spreads something unread (`...x`): a key it leaves out may still be set
  lightOnly?: boolean // the element is always light (a paper page under `color-scheme="light"`): dark values do not apply
}

export const diff = (fo: Record<string, Val>, pb: Record<string, Val>, options: DiffOptions = {}): Row[] =>
  [...new Set([...Object.keys(fo), ...Object.keys(pb)])]
    .filter((k) => fo[k] !== undefined || pb[k] !== undefined)
    .map((key) => {
      const f = fo[key] ?? fallback(key)
      const p = pb[key] ?? (key === 'color' ? options.inherit : undefined) ?? fallback(key)
      const shown = (v: Val, own: Val) => (own === undefined && v !== undefined ? `${show(v)} (기본값)` : show(v))
      const open = options.foOpen && fo[key] === undefined
      return { key, fo: open ? '읽지 못한 펼침' : shown(f, fo[key]), pb: shown(p, pb[key]), verdict: open ? 'unknown' : verdict(f, p, options.lightOnly) }
    })
