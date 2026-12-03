// On iOS, Exact (db0da02) paints some boxes' backgrounds as sublayers of their own and places child views by index,
// so a child added after the box exists, at the front or into an empty box, goes under that opaque layer and is not
// drawn (docs/exact-issues/fill-covers-late-children.md). This flags a box that paints such a layer and whose first
// child is a `for`, `if` or `match`: what it shows first can arrive after the box. Put those children in an unpainted
// column made with the box, as BotBubble does.
// shortcut: reads one line per element and ignores `class=` styles (theme radii are all one radius); drop the whole
// check once Exact places children by their siblings.
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'

const has = (line: string, attr: string) => new RegExp(`(^|\\s)${attr}=`).test(line)

/** Why the box on `line` paints its background as a layer of its own, or null when it does not. */
export const ownFill = (line: string): string | null => {
  if (has(line, 'backgroundMaterial')) return null
  if (has(line, 'background-image') || /gradient\(/.test(line)) return 'a gradient or image background'
  if (!has(line, 'background-color')) return null
  if (has(line, 'border-radius') && /(^|\s)border-(top|bottom)-(left|right)-radius=/.test(line)) return 'two corner radii'
  if (has(line, 'box-shadow') && !/(^|\s)box-shadow="none"/.test(line) && !has(line, 'border')) return 'a background under an outer shadow'
  return null
}

const indent = (line: string) => line.length - line.trimStart().length
const code = (line: string) => line.trim() !== '' && !line.trim().startsWith('//')

/** `file:line: why` for each painted box whose first child can arrive after it. */
export const lateChildren = (source: string, file: string): string[] => {
  const lines = source.split('\n')
  const found: string[] = []
  lines.forEach((line, i) => {
    const why = ownFill(line)
    if (!why || /^\s*text\s/.test(line)) return
    const first = lines.slice(i + 1).find(code)
    if (!first || indent(first) <= indent(line)) return
    if (/^\s*(for|if|match)\s/.test(first)) found.push(`${file}:${i + 1}: a box with ${why} gets its first child late (${first.trim().split(' ')[0]})`)
  })
  return found
}

const contracts = (dir: string): string[] =>
  readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) return name.startsWith('.') || name === 'node_modules' || name === 'docs' ? [] : contracts(path)
    return name.endsWith('.contract') && !name.endsWith('.test.contract') ? [path] : []
  })

if (import.meta.main) {
  const root = join(import.meta.dir, '..')
  const found = contracts(root).flatMap((path) => lateChildren(readFileSync(path, 'utf8'), relative(root, path)))
  for (const line of found) console.error(line)
  if (found.length > 0) {
    console.error('Put these children in an unpainted column made with the box (docs/exact-issues/fill-covers-late-children.md).')
    process.exit(1)
  }
}
