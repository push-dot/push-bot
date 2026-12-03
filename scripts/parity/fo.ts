// Reads fo-mobile style values without running it: StyleSheet.create blocks, the JSX props of the element that uses
// a style, and the constants and theme tokens those refer to. Anything it cannot resolve stays as source text (Raw).
import { lineAt, matchClose, splitTop } from './scan'

export class Color {
  constructor(
    readonly light: string,
    readonly dark: string,
    readonly token?: string,
  ) {}
}
export class Raw {
  constructor(readonly expr: string) {}
}
export type Val = number | string | boolean | Color | Raw | undefined | Val[] | { [key: string]: Val }

export type Read = (id: string) => string | undefined
export type Theme = { colors: Record<string, Color>; radius: Record<string, number>; spacing: Record<string, number>; type: Record<string, Val> }
// The theme fo-mobile's unistyles hands each StyleSheet.create callback (src/theme/unistyles.ts).
export type ThemeTokens = {
  colors: { light: Record<string, string>; dark: Record<string, string> }
  typography: Record<string, { fontSize: number; lineHeight: number; fontWeight: number; letterSpacing: number }>
  radius: Record<string, number>
  spacing?: Record<string, number>
}

export const themeOf = (t: ThemeTokens): Theme => ({
  colors: Object.fromEntries(Object.keys(t.colors.light).map((k) => [k, new Color(t.colors.light[k] as string, t.colors.dark[k] as string, k)])),
  radius: t.radius,
  spacing: t.spacing ?? {},
  // src/theme/tokens.ts `type`: letterSpacing in px, weight as a string.
  type: Object.fromEntries(
    Object.entries(t.typography).map(([k, v]) => [
      k,
      { fontSize: v.fontSize, lineHeight: v.lineHeight, weight: String(v.fontWeight), letterSpacing: v.fontSize * v.letterSpacing },
    ]),
  ),
})

const isObj = (v: Val): v is { [key: string]: Val } => typeof v === 'object' && v !== null && !Array.isArray(v) && !(v instanceof Color) && !(v instanceof Raw)

type Module = {
  id: string
  src: string
  imports: Map<string, { from: string; name: string }>
  stars: string[]
  named: Map<string, { from?: string; name: string }>
}

const IDENT = /^[A-Za-z_$][\w$]*$/

export const createFo = (read: Read, theme: Theme) => {
  const modules = new Map<string, Module | undefined>()
  const consts = new Map<string, Val>()

  const resolve = (from: string, spec: string) => {
    const [repo, path] = from.split(':') as [string, string]
    let base: string
    if (spec.startsWith('@/')) base = `mobile:src/${spec.slice(2)}`
    else if (spec === '@push/design-system') base = 'fe:packages/design-system/src/index'
    else if (spec.startsWith('.')) {
      const parts = path.split('/').slice(0, -1)
      for (const seg of spec.split('/')) {
        if (seg === '..') parts.pop()
        else if (seg !== '.') parts.push(seg)
      }
      base = `${repo}:${parts.join('/')}`
    } else return undefined
    const tries = /\.tsx?$/.test(base) ? [base] : ['.ios.ts', '.ios.tsx', '.ts', '.tsx', '/index.ts', '/index.tsx'].map((s) => base + s)
    return tries.find((id) => load(id))
  }

  const load = (id: string): Module | undefined => {
    if (modules.has(id)) return modules.get(id)
    const src = read(id)
    if (src === undefined) {
      modules.set(id, undefined)
      return undefined
    }
    const mod: Module = { id, src, imports: new Map(), stars: [], named: new Map() }
    modules.set(id, mod)
    for (const [, names, spec] of src.matchAll(/import\s+(?:type\s+)?\{([^}]*)\}\s+from\s+'([^']+)'/g)) {
      const target = resolve(id, spec as string)
      if (!target) continue
      for (const part of (names as string).split(',')) {
        const [orig, local] = part
          .replace(/\btype\s+/, '')
          .trim()
          .split(/\s+as\s+/)
        if (orig) mod.imports.set((local ?? orig).trim(), { from: target, name: orig.trim() })
      }
    }
    for (const [, names, spec] of src.matchAll(/export\s+(?:type\s+)?\{([^}]*)\}(?:\s+from\s+'([^']+)')?/g)) {
      const target = spec ? resolve(id, spec) : undefined
      for (const part of (names as string).split(',')) {
        const [orig, exported] = part
          .replace(/\btype\s+/, '')
          .trim()
          .split(/\s+as\s+/)
        if (orig) mod.named.set((exported ?? orig).trim(), { from: target, name: orig.trim() })
      }
    }
    for (const [, spec] of src.matchAll(/export\s+\*\s+from\s+'([^']+)'/g)) {
      const target = resolve(id, spec as string)
      if (target) mod.stars.push(target)
    }
    return mod
  }

  const constExpr = (src: string, name: string) => {
    const m = new RegExp(`(?:^|\\n)\\s*(?:export\\s+)?const\\s+${name.replace('$', '\\$')}\\b\\s*(?::[^=\\n]+)?=\\s*`).exec(src)
    if (!m) return undefined
    const start = m.index + m[0].length
    const first = src[start] as string
    if ('{[('.includes(first)) {
      const end = matchClose(src, start)
      const rest = src.slice(end + 1).match(/^\s*(as const|satisfies [^\n]+)?/)?.[0] ?? ''
      // An arrow `(x) => ...` starts with a paren but goes on; keep the whole line then.
      if (/^\s*=>/.test(src.slice(end + 1))) return src.slice(start, src.indexOf('\n', start) < 0 ? undefined : src.indexOf('\n', start))
      return src.slice(start, end + 1) + rest
    }
    const part = splitTop(src.slice(start), (ch) => ch === '\n')[0]
    return part?.text
  }

  // The value `name` has inside module `id`: a local const, an import, or a re-export.
  const lookup = (id: string, name: string, seen = new Set<string>()): Val => {
    const key = `${id}#${name}`
    if (consts.has(key)) return consts.get(key)
    if (seen.has(key)) return undefined
    seen.add(key)
    const mod = load(id)
    if (!mod) return undefined
    let value: Val
    const expr = constExpr(mod.src, name)
    if (expr !== undefined) value = evaluate(expr, { mod, locals: {} })
    else if (mod.imports.has(name)) {
      const imp = mod.imports.get(name) as { from: string; name: string }
      value = lookup(imp.from, imp.name, seen)
    } else if (mod.named.has(name)) {
      const re = mod.named.get(name) as { from?: string; name: string }
      value = lookup(re.from ?? id, re.name, seen)
    } else {
      for (const star of mod.stars) {
        value = lookup(star, name, seen)
        if (value !== undefined) break
      }
    }
    consts.set(key, value)
    return value
  }

  type Ctx = { mod: Module; locals: Record<string, Val> }

  const access = (base: Val, prop: string, raw: string): Val => {
    if (Array.isArray(base) && /^\d+$/.test(prop)) return base[Number(prop)]
    if (isObj(base)) {
      if (prop === '__mode') {
        const { light, dark } = base
        return typeof light === 'string' && typeof dark === 'string' ? new Color(light, dark) : new Raw(raw)
      }
      return prop in base ? base[prop] : new Raw(raw)
    }
    return new Raw(raw)
  }

  const evalChain = (e: string, ctx: Ctx): Val => {
    const head = /^[A-Za-z_$][\w$]*/.exec(e)?.[0]
    if (!head) return new Raw(e)
    let value: Val = head in ctx.locals ? ctx.locals[head] : lookup(ctx.mod.id, head)
    if (value === undefined) return new Raw(e)
    let i = head.length
    while (i < e.length) {
      if (e.startsWith('?.', i) || e[i] === '.') {
        i += e[i] === '?' ? 2 : 1
        const prop = /^[\w$]+/.exec(e.slice(i))?.[0]
        if (!prop) return new Raw(e)
        value = access(value, prop, e)
        i += prop.length
      } else if (e[i] === '[') {
        const end = matchClose(e, i)
        const inner = e.slice(i + 1, end).trim()
        // `x[theme.mode]` on a { light, dark } pair is that pair as one color.
        const key = /(^|\.)mode$/.test(inner) ? '__mode' : evaluate(inner, ctx)
        value = typeof key === 'string' || typeof key === 'number' ? access(value, String(key), e) : new Raw(e)
        i = end + 1
      } else return new Raw(e)
    }
    return value
  }

  const binary = (e: string, ops: string, ctx: Ctx): Val | undefined => {
    const cuts = splitTop(
      e,
      (ch, j) => ops.includes(ch) && j > 0 && /[\w)\]\s]/.test(e[j - 1] as string) && !/[eE]/.test(e[j - 1] as string) && e[j + 1] !== '>',
    )
    if (cuts.length < 2) return undefined
    const last = cuts[cuts.length - 1] as { text: string; at: number }
    const op = e[last.at - 1] as string
    const left = evaluate(e.slice(0, last.at - 1), ctx)
    const right = evaluate(last.text, ctx)
    if (typeof left !== 'number' || typeof right !== 'number') return new Raw(e)
    return op === '+' ? left + right : op === '-' ? left - right : op === '*' ? left * right : left / right
  }

  const evaluate = (expr: string, ctx: Ctx): Val => {
    let e = expr
      .trim()
      .replace(/\s+as const$/, '')
      .replace(/\s+satisfies [\w<>[\], ]+$/, '')
    while (e.startsWith('(') && matchClose(e, 0) === e.length - 1) e = e.slice(1, -1).trim()
    if (/^-?(\d+\.?\d*|\.\d+)$/.test(e)) return Number(e)
    if (/^'[^']*'$|^"[^"]*"$/.test(e)) return e.slice(1, -1)
    if (e === 'true' || e === 'false') return e === 'true'
    if (e === 'undefined') return undefined
    if (e.startsWith('{') && matchClose(e, 0) === e.length - 1) return object(e.slice(1, -1), ctx)
    if (e.startsWith('[') && matchClose(e, 0) === e.length - 1) return splitTop(e.slice(1, -1), (ch) => ch === ',').map((p) => evaluate(p.text, ctx))
    if (/=>/.test(e) || splitTop(e, (ch, j) => ch === '?' && e[j + 1] !== '.' && e[j + 1] !== '?' && e[j - 1] !== '?').length > 1) return new Raw(e)
    const nullish = e.indexOf('??')
    if (nullish > 0 && splitTop(e, (ch, j) => ch === '?' && e[j + 1] === '?').length > 1) {
      const left = evaluate(e.slice(0, nullish), ctx)
      return left === undefined || left instanceof Raw ? evaluate(e.slice(nullish + 2), ctx) : left
    }
    const sum = binary(e, '+-', ctx)
    if (sum !== undefined) return sum
    const product = binary(e, '*/', ctx)
    if (product !== undefined) return product
    if (/^-[A-Za-z_$]/.test(e)) {
      const v = evaluate(e.slice(1), ctx)
      return typeof v === 'number' ? -v : new Raw(e)
    }
    return evalChain(e, ctx)
  }

  const object = (inner: string, ctx: Ctx) => {
    const out: { [key: string]: Val } = {}
    for (const { text } of splitTop(inner, (ch) => ch === ',')) {
      const t = text.trim()
      if (t.startsWith('...')) {
        const spread = evaluate(t.slice(3), ctx)
        if (isObj(spread)) Object.assign(out, spread)
        else out[`...${t.slice(3)}`] = new Raw(t)
        continue
      }
      const colon = splitTop(t, (ch) => ch === ':')
      if (colon.length < 2) {
        if (IDENT.test(t)) out[t] = evaluate(t, ctx)
        continue
      }
      const key = (colon[0] as { text: string }).text.trim().replace(/^['"]|['"]$/g, '')
      out[key] = evaluate(t.slice((colon[1] as { at: number }).at), ctx)
    }
    return out
  }

  type Block = { params: string[]; body: string | undefined; line: number }

  const blocks = (mod: Module) => {
    const out = new Map<string, Block>()
    let themeParam = ''
    for (const m of mod.src.matchAll(/StyleSheet\.create\(/g)) {
      const open = (m.index as number) + m[0].length - 1
      const arg = mod.src.slice(open + 1, matchClose(mod.src, open))
      const arrow = /^\s*\(\s*(\w*)\s*\)\s*=>\s*\(/.exec(arg)
      themeParam = arrow?.[1] ?? ''
      const objStart = arrow ? arg.indexOf('{', arrow[0].length - 1) : arg.indexOf('{')
      const objText = arg.slice(objStart + 1, matchClose(arg, objStart))
      const base = open + 1 + objStart + 1
      for (const { text, at } of splitTop(objText, (ch) => ch === ',')) {
        const colon = splitTop(text, (ch) => ch === ':')[0]
        if (!colon) continue
        const key = colon.text.trim()
        const value = text.slice(colon.text.length + 1).trim()
        const line = lineAt(mod.src, base + at + text.indexOf(key))
        if (value.startsWith('{')) out.set(key, { params: [], body: value.slice(1, matchClose(value, 0)), line })
        else {
          const pOpen = value.indexOf('(')
          const pClose = matchClose(value, pOpen)
          const params = splitTop(value.slice(pOpen + 1, pClose), (ch) => ch === ',').map((p) => p.text.split(/[:=]/)[0]?.trim() ?? '')
          const after = value
            .slice(pClose + 1)
            .replace(/^\s*:\s*[^=]+?(?==>)/, '')
            .replace(/^\s*=>\s*/, '')
          const body = after.startsWith('(') ? after.slice(after.indexOf('{') + 1, matchClose(after, after.indexOf('{'))) : undefined
          out.set(key, { params, body, line })
        }
      }
    }
    return { blocks: out, themeParam }
  }

  // Where a JSX tag that starts at `pos` ends (its `>`), skipping `{...}` attribute values.
  const tagEnd = (src: string, pos: number) => {
    for (let j = pos + 1; j < src.length; j++) {
      const ch = src[j]
      if (ch === '{') j = matchClose(src, j)
      else if (ch === '"' || ch === "'") j = src.indexOf(ch, j + 1)
      else if (ch === '>') return j
    }
    return -1
  }

  const jsxAttrs = (text: string) => {
    const out: Record<string, string> = {}
    let i = 0
    while (i < text.length) {
      const name = /^\s*([\w-]+)/.exec(text.slice(i))
      if (!name) {
        i += 1
        continue
      }
      i += name[0].length
      if (text[i] !== '=') {
        out[name[1] as string] = 'true'
        continue
      }
      i += 1
      if (text[i] === '{') {
        const end = matchClose(text, i)
        out[name[1] as string] = text.slice(i + 1, end)
        i = end + 1
      } else {
        const end = text.indexOf(text[i] as string, i + 1)
        out[name[1] as string] = text.slice(i, end + 1)
        i = end + 1
      }
    }
    return out
  }

  return { load, lookup, evaluate, object, blocks, tagEnd, jsxAttrs, theme }
}

export type Fo = ReturnType<typeof createFo>

export type FoTarget = {
  file: string // under fo-mobile, e.g. src/features/bots/components/home/bot-home-row.tsx
  style?: string | string[] // StyleSheet key(s) the element uses; the first finds the element
  tag?: string // find the first <tag ...> instead (with `near`, the first after that text)
  near?: string
  scope?: Record<string, string> // style call argument name -> `src/path.ts#EXPR`
  props?: string[] // JSX props to keep as values (e.g. Mascot size)
}

export type FoElement = { values: Record<string, Val>; file: string; line: number; tag: string; unresolved: string[] }

// The style values an element ends up with: the fo-mobile `Text` defaults (v, color, weight), its styles, its props.
export const foElement = (fo: Fo, target: FoTarget): FoElement => {
  const id = `mobile:${target.file}`
  const mod = fo.load(id)
  if (!mod) throw new Error(`fo-mobile ${target.file} not found`)
  const { blocks, themeParam } = fo.blocks(mod)
  const styles = typeof target.style === 'string' ? [target.style] : (target.style ?? [])
  let pos = -1
  let at = -1
  if (styles[0]) {
    for (const m of mod.src.matchAll(new RegExp(`styles\\.${styles[0]}\\b`, 'g'))) {
      at = m.index as number
      for (const t of mod.src.slice(0, at).matchAll(/<([A-Z][\w.]*)\b/g)) {
        const end = fo.tagEnd(mod.src, t.index as number)
        if (end > at) pos = t.index as number
      }
      if (pos >= 0) break
    }
  } else if (target.tag) {
    const from = target.near ? mod.src.indexOf(target.near) : 0
    if (from < 0) throw new Error(`"${target.near}" not in fo-mobile ${target.file}`)
    pos = mod.src.indexOf(`<${target.tag}`, from)
  }
  const ctx = { mod, locals: {} as Record<string, Val> }
  for (const [name, ref] of Object.entries(target.scope ?? {})) {
    const [file, expr] = ref.split('#') as [string, string]
    const other = fo.load(`mobile:${file}`)
    ctx.locals[name] = other ? fo.evaluate(expr, { mod: other, locals: {} }) : new Raw(ref)
  }
  const tag = pos >= 0 ? (/^<([\w.]+)/.exec(mod.src.slice(pos))?.[1] ?? '') : ''
  const attrs = pos >= 0 ? fo.jsxAttrs(mod.src.slice(pos + 1 + tag.length, fo.tagEnd(mod.src, pos))) : {}
  const attr = (name: string) => (attrs[name] === undefined ? undefined : fo.evaluate(attrs[name] as string, ctx))
  const values: Record<string, Val> = {}
  const unresolved: string[] = []
  if (tag === 'Text') {
    const v = attr('v') ?? 'b2'
    const t = fo.theme.type[String(v)] as Record<string, Val> | undefined
    if (t) Object.assign(values, { fontSize: t.fontSize, lineHeight: t.lineHeight, fontWeight: t.weight, letterSpacing: t.letterSpacing, __type: v })
    const color = attr('color') ?? 't1'
    values.color = typeof color === 'string' ? (fo.theme.colors[color] ?? color) : color
    const weight = attr('weight')
    if (weight !== undefined) values.fontWeight = weight
  }
  // Every `styles.key(...)` the element's style prop names, in order; else the keys the target lists.
  const refs = attrs.style ? [...attrs.style.matchAll(/styles\.(\w+)(\()?/g)] : []
  // Conditional styles (`busy && styles.ctaBusy`) count only when the target names them.
  const called = refs.map((m) => {
    const open = (m.index as number) + m[0].length - 1
    const args = m[2] ? splitTop((attrs.style as string).slice(open + 1, matchClose(attrs.style as string, open)), (ch) => ch === ',').map((p) => p.text) : []
    return { key: m[1] as string, args }
  })
  const calls = styles.length ? styles.map((key) => called.find((c) => c.key === key) ?? { key, args: [] as string[] }) : called
  const typeBase = values.fontSize
  const typeTracking = values.letterSpacing
  let styleTracking = false
  for (const { key, args } of calls) {
    const block = blocks.get(key)
    if (!block) continue
    if (block.body === undefined) {
      unresolved.push(`styles.${key}`)
      continue
    }
    const locals: Record<string, Val> = { ...ctx.locals }
    if (themeParam) locals[themeParam] = fo.theme as unknown as Val
    block.params.forEach((p, i) => {
      locals[p] = args[i] === undefined ? new Raw(p) : fo.evaluate(args[i] as string, ctx)
    })
    const style = fo.object(block.body, { mod, locals })
    for (const [k, v] of Object.entries(style)) {
      if (v instanceof Raw) unresolved.push(`${k}: ${v.expr}`)
      if (k === 'letterSpacing') styleTracking = true
      values[k === 'weight' ? 'fontWeight' : k] = v
    }
  }
  // fo-mobile Text scales the type's tracking to an overridden size and tightens text under 16 on iOS (text-words.ts).
  if (tag === 'Text' && !styleTracking && typeof values.fontSize === 'number' && typeof typeBase === 'number' && typeof typeTracking === 'number') {
    const fs = values.fontSize
    values.letterSpacing = (typeTracking / typeBase) * fs + (fs < 16 ? -0.0015 * (16 - fs) * fs : 0)
  }
  for (const p of target.props ?? []) values[p] = attr(p)
  const line = pos >= 0 ? lineAt(mod.src, pos) : (blocks.get(styles[0] ?? '')?.line ?? 0)
  return { values, file: target.file, line, tag, unresolved }
}
