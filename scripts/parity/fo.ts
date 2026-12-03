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

// What a condition decides: true, false, or undefined when it could not be read.
const truth = (v: Val) => (v instanceof Raw ? undefined : Boolean(v))

// Names fo-mobile takes from React Native or JS. push-bot ships on iPhone only, so `Platform.OS` is 'ios'.
const GLOBALS: Record<string, Val> = {
  Platform: { OS: 'ios' },
  Math: { max: Math.max, min: Math.min, round: Math.round } as unknown as Val,
}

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
    else if (spec === '@push/shared') base = 'fe:packages/shared/src/index'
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

  const argsOf = (text: string, ctx: Ctx) => splitTop(text, (ch) => ch === ',').map((p) => evaluate(p.text, ctx))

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

  // The module that declares `const name`, following imports and re-exports, and where its value starts.
  const defOf = (id: string, name: string, seen = new Set<string>()): { mod: Module; start: number } | undefined => {
    const key = `${id}#${name}`
    if (seen.has(key)) return undefined
    seen.add(key)
    const mod = load(id)
    if (!mod) return undefined
    const m = new RegExp(`(?:^|\\n)\\s*(?:export\\s+)?const\\s+${name.replace('$', '\\$')}\\b\\s*(?::[^=\\n]+)?=\\s*`).exec(mod.src)
    if (m) return { mod, start: m.index + m[0].length }
    const imp = mod.imports.get(name) ?? mod.named.get(name)
    if (imp) return defOf(imp.from ?? id, imp.name, seen)
    for (const star of mod.stars) {
      const hit = defOf(star, name, seen)
      if (hit) return hit
    }
    return undefined
  }

  // Calls an arrow function const: an expression body, or a block of `const`, `if (...) return` and `return` lines.
  const call = (ctx: Ctx, name: string, args: Val[], raw: string): Val => {
    const out = run(ctx, name, args, raw)
    return out instanceof Raw ? new Raw(raw) : out
  }

  const run = (ctx: Ctx, name: string, args: Val[], raw: string): Val => {
    const def = defOf(ctx.mod.id, name)
    if (def?.mod.src[def.start] !== '(') return new Raw(raw)
    const src = def.mod.src
    const close = matchClose(src, def.start)
    const arrow = /^\s*(?::[^=]*?)?=>\s*/.exec(src.slice(close + 1))
    if (!arrow) return new Raw(raw)
    const locals: Record<string, Val> = {}
    const inner = { mod: def.mod, locals }
    splitTop(src.slice(def.start + 1, close), (ch) => ch === ',').forEach((p, i) => {
      const eq = splitTop(p.text, (ch, j) => ch === '=' && p.text[j + 1] !== '>')
      const param = (eq[0]?.text ?? '').split(':')[0]?.trim().replace(/\?$/, '') ?? ''
      locals[param] = i < args.length ? args[i] : eq[1] ? evaluate(p.text.slice(eq[1].at), inner) : undefined
    })
    const at = close + 1 + arrow[0].length
    if (src[at] === '(') return evaluate(src.slice(at, matchClose(src, at) + 1), inner)
    if (src[at] !== '{') return evaluate(splitTop(src.slice(at), (ch) => ch === '\n')[0]?.text ?? '', inner)
    for (const { text } of splitTop(src.slice(at + 1, matchClose(src, at)), (ch) => ch === '\n' || ch === ';')) {
      const s = text.trim()
      const cond = /^if\s*\(/.exec(s)
      if (cond) {
        const end = matchClose(s, cond[0].length - 1)
        const then = s.slice(end + 1).trim()
        const ok = truth(evaluate(s.slice(cond[0].length, end), inner))
        if (!then.startsWith('return') || ok === undefined) return new Raw(raw)
        if (ok) return evaluate(then.slice(6), inner)
      } else if (/^const\s+[\w$]+\s*=/.test(s))
        locals[(/^const\s+([\w$]+)/.exec(s) as RegExpExecArray)[1] as string] = evaluate(s.slice(s.indexOf('=') + 1), inner)
      else if (s.startsWith('return')) return evaluate(s.slice(6), inner)
      else return new Raw(raw)
    }
    return undefined
  }

  const evalChain = (e: string, ctx: Ctx): Val => {
    const head = /^[A-Za-z_$][\w$]*/.exec(e)?.[0]
    if (!head) return new Raw(e)
    let i = head.length
    let value: Val
    if (head in ctx.locals) {
      value = ctx.locals[head]
      // A hook the target gives by name (`useWindowDimensions`) stands for what the call returns.
      if (e[i] === '(') i = matchClose(e, i) + 1
    } else if (e[i] === '(') {
      const end = matchClose(e, i)
      value = call(ctx, head, argsOf(e.slice(i + 1, end), ctx), e)
      i = end + 1
    } else {
      value = lookup(ctx.mod.id, head) ?? GLOBALS[head]
      // A component's own const (`const maxWidth = botBubbleMax(useWindowDimensions().width)`) may read what the target gives.
      const own = value instanceof Raw && Object.keys(ctx.locals).length ? constExpr(ctx.mod.src, head) : undefined
      if (own !== undefined) value = evaluate(own, ctx)
    }
    // A name the target sets to undefined (an optional prop left out) is undefined, not unread.
    if (value === undefined) return head in ctx.locals && i >= e.length ? undefined : new Raw(e)
    while (i < e.length) {
      if (e[i] === '(' && typeof value === 'function') {
        const end = matchClose(e, i)
        const args = argsOf(e.slice(i + 1, end), ctx)
        value = args.every((a) => typeof a === 'number') ? (value as (...n: number[]) => number)(...(args as number[])) : new Raw(e)
        i = end + 1
      } else if (e.startsWith('?.', i) || e[i] === '.') {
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
    if (e === 'null') return undefined
    if (/=>/.test(e)) return new Raw(e)
    const ternary = splitTop(e, (ch, j) => ch === '?' && e[j + 1] !== '.' && e[j + 1] !== '?' && e[j - 1] !== '?')
    if (ternary.length > 1) {
      const ok = truth(evaluate(e.slice(0, (ternary[1] as { at: number }).at - 1), ctx))
      const rest = e.slice((ternary[1] as { at: number }).at)
      const colon = splitTop(rest, (ch) => ch === ':')
      if (ok === undefined || colon.length < 2) return new Raw(e)
      return evaluate(ok ? rest.slice(0, (colon[1] as { at: number }).at - 1) : rest.slice((colon[1] as { at: number }).at), ctx)
    }
    const or = splitTop(e, (ch, j) => ch === '|' && e[j + 1] === '|')
    if (or.length > 1) {
      const at = (or[1] as { at: number }).at
      const left = evaluate(e.slice(0, at - 1), ctx)
      const ok = truth(left)
      return ok === undefined ? new Raw(e) : ok ? left : evaluate(e.slice(at + 1), ctx)
    }
    const eq = splitTop(e, (ch, j) => (ch === '=' || ch === '!') && e[j + 1] === '=' && !'=!<>'.includes(e[j - 1] as string))
    if (eq.length > 1) {
      const at = (eq[1] as { at: number }).at
      const left = evaluate(e.slice(0, at - 1), ctx)
      const right = evaluate(e.slice(at).replace(/^=+/, ''), ctx)
      if (left instanceof Raw || right instanceof Raw) return new Raw(e)
      return (left === right) !== (e[at - 1] === '!')
    }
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
        if (spread === undefined) continue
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

  // `expr`: a style that is a call's result (`cardOn: selectedRing(theme.colors)`), not a literal or a function.
  type Block = { params: string[]; body: string | undefined; line: number; expr?: string }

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
        else if (!/^\s*(?::[^=]*?)?=>/.test(value.slice(matchClose(value, value.indexOf('(')) + 1)))
          out.set(key, { params: [], body: undefined, line, expr: value })
        else {
          const pOpen = value.indexOf('(')
          const pClose = matchClose(value, pOpen)
          const params = splitTop(value.slice(pOpen + 1, pClose), (ch) => ch === ',').map((p) => p.text.split(/[:=]/)[0]?.trim().replace(/\?$/, '') ?? '')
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
  tag?: string // find the first <tag ...> instead
  near?: string // look for the style or tag only after this text
  scope?: Record<string, string> // style call argument name -> `src/path.ts#EXPR`
  props?: string[] // JSX props to keep as values (e.g. Mascot size)
  args?: Record<string, Val> // a prop, local or hook result the code reads, by name: `{ on: true }`, `{ useWindowDimensions: { width: 402 } }`
  outer?: FoTarget // a wrapper View around only this element: its margins and max width count as the element's
  // A parent whose side padding push-bot puts on this element instead (`into` its padding or margin),
  // and with `gapAbove` the parent's gap as space above it.
  inset?: { parent: FoTarget; into: 'padding' | 'margin'; gapAbove?: boolean }
  variants?: Record<string, string> // the Unistyles variant each name takes: `{ large: 'false' }`
}

// WordClampText hands its props to Text, so it reads as one.
export const isText = (tag: string) => tag === 'Text' || tag === 'WordClampText'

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
  const from = target.near ? mod.src.indexOf(target.near) : 0
  if (from < 0) throw new Error(`"${target.near}" not in fo-mobile ${target.file}`)
  if (styles[0]) {
    for (const m of mod.src.matchAll(new RegExp(`styles\\.${styles[0]}\\b`, 'g'))) {
      at = m.index as number
      if (at < from) continue
      for (const t of mod.src.slice(0, at).matchAll(/<([A-Z][\w.]*)\b/g)) {
        const end = fo.tagEnd(mod.src, t.index as number)
        if (end > at) pos = t.index as number
      }
      if (pos >= 0) break
    }
  } else if (target.tag) pos = mod.src.indexOf(`<${target.tag}`, from)
  const ctx = { mod, locals: { ...target.args } as Record<string, Val> }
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
  if (isText(tag)) {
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
    if (block.body === undefined && block.expr === undefined) {
      unresolved.push(`styles.${key}`)
      continue
    }
    const locals: Record<string, Val> = { ...ctx.locals }
    if (themeParam) locals[themeParam] = fo.theme as unknown as Val
    block.params.forEach((p, i) => {
      locals[p] = args[i] === undefined ? new Raw(p) : fo.evaluate(args[i] as string, ctx)
    })
    const made = block.expr === undefined ? fo.object(block.body as string, { mod, locals }) : fo.evaluate(block.expr, { mod, locals })
    if (!isObj(made)) {
      unresolved.push(`styles.${key}`)
      continue
    }
    const style = made
    const variants = style.variants
    if (isObj(variants) && target.variants) {
      for (const [name, choice] of Object.entries(target.variants)) {
        const set = variants[name]
        if (isObj(set) && isObj(set[choice])) Object.assign(style, set[choice])
      }
      delete style.variants
    }
    for (const [k, v] of Object.entries(style)) {
      if (v instanceof Raw) unresolved.push(`${k}: ${v.expr}`)
      if (k === 'letterSpacing') styleTracking = true
      values[k === 'weight' ? 'fontWeight' : k] = v
    }
  }
  // fo-mobile Text scales the type's tracking to an overridden size and tightens text under 16 on iOS (text-words.ts).
  if (isText(tag) && !styleTracking && typeof values.fontSize === 'number' && typeof typeBase === 'number' && typeof typeTracking === 'number') {
    const fs = values.fontSize
    values.letterSpacing = (typeTracking / typeBase) * fs + (fs < 16 ? -0.0015 * (16 - fs) * fs : 0)
  }
  for (const p of target.props ?? []) values[p] = attr(p)
  if (target.outer)
    for (const [k, v] of Object.entries(foElement(fo, target.outer).values))
      if ((k.startsWith('margin') || k === 'maxWidth') && values[k] === undefined) values[k] = v
  const line = pos >= 0 ? lineAt(mod.src, pos) : (blocks.get(styles[0] ?? '')?.line ?? 0)
  return { values, file: target.file, line, tag, unresolved }
}
