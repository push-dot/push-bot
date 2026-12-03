// The capture half of the parity report: on a simulator, are a screen's elements drawn, inside the screen, and not
// covered by another? It reads the accessibility tree through AXe (bundled with XcodeBuildMCP), which works on a
// headless simulator where `simctl io screenshot` hangs. It measures nothing in pixels: sizes are the code half's job.
import { spawnSync } from 'node:child_process'
import { existsSync, readdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

export type Frame = { x: number; y: number; width: number; height: number }
// `layer`: which child of the window the node sits under; a sheet or modal is a later child than the screen behind it.
// `inBar`: the node is part of the tab bar (a descendant of the group labeled 탭 막대).
export type Node = { label: string; type: string; frame: Frame; leaf: boolean; layer: number; inBar: boolean }
type Raw = { AXLabel?: string | null; AXValue?: string | null; title?: string | null; type?: string; frame?: Frame; children?: Raw[] }

export const findAxe = () => {
  if (process.env.AXE) return process.env.AXE
  const npx = join(homedir(), '.npm/_npx')
  const hit = existsSync(npx)
    ? readdirSync(npx)
        .map((d) => join(npx, d, 'node_modules/xcodebuildmcp/bundled/axe'))
        .find(existsSync)
    : undefined
  if (!hit) throw new Error('AXe not found: run XcodeBuildMCP once (npx xcodebuildmcp) or set AXE=<path to axe>')
  return hit
}

// AXe and simctl fail now and then while an app starts or a sheet animates; three tries.
const run = (cmd: string, args: string[]) => {
  let error = ''
  for (let tries = 0; tries < 3; tries++) {
    const r = spawnSync(cmd, args, { encoding: 'utf8', timeout: 60_000 })
    if (r.status === 0) return r.stdout
    error = `${cmd} ${args.join(' ')}: ${(r.stderr || r.stdout).trim().split('\n').pop()}`
    Bun.sleepSync(1000)
  }
  throw new Error(error)
}

const TAB_BAR = '탭 막대'

export const flatten = (roots: Raw[]): Node[] => {
  const out: Node[] = []
  const walk = (n: Raw, path: number[], inBar: boolean): boolean => {
    const label = (n.AXLabel || n.title || n.AXValue || '').trim()
    const bar = inBar || label === TAB_BAR
    let labeledBelow = false
    for (const [i, c] of (n.children ?? []).entries()) labeledBelow = walk(c, [...path, i], bar) || labeledBelow
    if (label && n.frame) out.push({ label, type: n.type ?? '', frame: n.frame, leaf: !labeledBelow, layer: path[2] ?? 0, inBar: bar })
    return labeledBelow || label !== ''
  }
  for (const [i, r] of roots.entries()) walk(r, [i], false)
  return out
}

const area = (f: Frame) => Math.max(0, f.width) * Math.max(0, f.height)
const intersect = (a: Frame, b: Frame) =>
  area({
    x: Math.max(a.x, b.x),
    y: Math.max(a.y, b.y),
    width: Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x),
    height: Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y),
  })
const contains = (a: Frame, b: Frame) => a.x <= b.x && a.y <= b.y && a.x + a.width >= b.x + b.width && a.y + a.height >= b.y + b.height

export type Finding = { kind: 'missing' | 'offscreen' | 'overlap' | 'blank'; detail: string }

// Missing or cut-off expected labels, labeled leaves that cover each other by over a third of the smaller, a near-empty screen.
// Only the front layer counts: what a sheet covers is not on screen.
export const check = (all: Node[], expect: string[], screen: Frame): Finding[] => {
  const front = Math.max(0, ...all.map((n) => n.layer))
  const nodes = all.filter((n) => n.layer === front)
  const findings: Finding[] = []
  for (const text of expect) {
    const hits = nodes.filter((n) => n.label.includes(text))
    if (!hits.length) findings.push({ kind: 'missing', detail: text })
    else if (!hits.some((n) => contains(screen, n.frame) && area(n.frame) > 0)) findings.push({ kind: 'offscreen', detail: text })
  }
  // Scroll bars sit over content by design; LogBox is fo-mobile's development toast, not its design.
  // Text over text, or text under a control, is what hides words; controls floating over a list (a glass search bar,
  // the tab bar) cover rows by design and scroll away.
  const isText = (n: Node) => n.type === 'StaticText' || n.type === 'Heading'
  // Rows scroll under the floating tab bar by design: only what sits wholly inside or wholly clear of it counts.
  const bar = nodes.find((n) => n.label === TAB_BAR)?.frame
  const clearOfBar = (n: Node) => !bar || n.inBar || intersect(bar, n.frame) === 0
  const leaves = nodes.filter(
    (n) => n.leaf && area(n.frame) > 0 && contains(screen, n.frame) && n.type !== 'Slider' && !n.label.startsWith('!, Open debugger') && clearOfBar(n),
  )
  for (const [i, a] of leaves.entries()) {
    for (const b of leaves.slice(i + 1)) {
      if (!isText(a) && !isText(b)) continue
      if (contains(a.frame, b.frame) || contains(b.frame, a.frame)) continue
      if (intersect(a.frame, b.frame) > Math.min(area(a.frame), area(b.frame)) / 3) findings.push({ kind: 'overlap', detail: `${a.label} / ${b.label}` })
    }
  }
  if (leaves.length < 3) findings.push({ kind: 'blank', detail: `보이는 요소 ${leaves.length}개` })
  return findings
}

// The element labeled exactly `text`, else the one label that starts with it, else the one that contains it. Two different
// labels at the same step are an error, not a guess: a wrong tap would judge the wrong screen.
export const pick = (nodes: Node[], text: string) => {
  const exact = nodes.find((n) => n.label === text)
  if (exact) return exact
  for (const test of [(l: string) => l.startsWith(text), (l: string) => l.includes(text)]) {
    const hits = nodes.filter((n) => test(n.label))
    const labels = new Set(hits.map((n) => n.label))
    if (labels.size > 1) throw new Error(`"${text}" matches ${[...labels].map((l) => `"${l}"`).join(', ')}: name the step exactly`)
    if (hits[0]) return hits[0]
  }
  return undefined
}

export const createSim = (udid: string, axe = findAxe()) => {
  const tree = (): { nodes: Node[]; screen: Frame } => {
    const roots = JSON.parse(run(axe, ['describe-ui', '--udid', udid])) as Raw[]
    const screen = roots[0]?.frame ?? { x: 0, y: 0, width: 0, height: 0 }
    return { nodes: flatten(roots), screen }
  }
  const pause = (ms: number) => Bun.sleepSync(ms)
  const touch = (x: string, y: string) => run(axe, ['touch', '-x', x, '-y', y, '--down', '--up', '--delay', '0.05', '--udid', udid])
  // Taps the element whose label is the text, else the first that starts with or contains it; waits for it up to 8 s.
  // `@x,y` taps that point, for sheets AXe cannot see; `~up` scrolls the screen up by about half.
  const tap = (text: string) => {
    if (text === '~up') {
      run(axe, ['swipe', '--start-x', '200', '--start-y', '600', '--end-x', '200', '--end-y', '250', '--udid', udid])
      pause(1500)
      return
    }
    if (text.startsWith('@')) {
      const [x, y] = text.slice(1).split(',') as [string, string]
      touch(x, y)
      pause(1500)
      return
    }
    for (let tries = 0; tries < 16; tries++) {
      const { nodes, screen } = tree()
      const front = Math.max(0, ...nodes.map((n) => n.layer))
      const shown = nodes.filter((n) => n.layer === front && contains(screen, n.frame) && n.frame.width > 0)
      const hit = pick(shown, text)
      if (hit) {
        // A touch down and up (`axe tap` misses fo-mobile's native tab bar), in the upper third: fo-mobile's development
        // LogBox toast sits over the bottom row.
        touch(String(Math.round(hit.frame.x + hit.frame.width / 2)), String(Math.round(hit.frame.y + hit.frame.height * 0.3)))
        pause(1500)
        return
      }
      pause(500)
    }
    throw new Error(`no element labeled "${text}"`)
  }
  const relaunch = (bundle: string, appearance: 'light' | 'dark') => {
    // Same text size and appearance on both simulators: the default size, light or dark.
    run('xcrun', ['simctl', 'ui', udid, 'content_size', 'large'])
    run('xcrun', ['simctl', 'ui', udid, 'appearance', appearance])
    spawnSync('xcrun', ['simctl', 'terminate', udid, bundle])
    run('xcrun', ['simctl', 'launch', udid, bundle])
    pause(4000)
  }
  const type = (text: string) => {
    run(axe, ['type', text, '--udid', udid])
    pause(1500)
  }
  const shot = (path: string) => run(axe, ['screenshot', '--udid', udid, '--output', path])
  return { tree, tap, type, relaunch, shot, pause }
}

export type App = { name: 'fo' | 'pb'; udid: string; bundle: string }
export type Shot = { app: App['name']; mode: 'light' | 'dark'; findings: Finding[]; image?: string; error?: string }
export type CaptureResult = { key: string; shots: Shot[] }

type CaptureScreen = { key: string; expect?: string[]; fo?: string[]; pb?: string[] }

// Each screen from a fresh launch in each mode: follow its taps, read the tree, check it, keep a screenshot in `out`.
export const runCapture = (screens: CaptureScreen[], apps: App[], out: string, modes: ('light' | 'dark')[] = ['light', 'dark']): CaptureResult[] =>
  screens
    .filter((s) => s.fo && s.pb)
    .map((screen) => ({
      key: screen.key,
      shots: apps.flatMap((app) =>
        modes.map((mode): Shot => {
          const sim = createSim(app.udid)
          const once = (): Shot => {
            sim.relaunch(app.bundle, mode)
            for (const step of screen[app.name] ?? []) sim.tap(step)
            sim.pause(1500)
            const { nodes, screen: frame } = sim.tree()
            const image = join(out, `${screen.key}-${app.name}-${mode}.png`)
            sim.shot(image)
            return { app: app.name, mode, findings: check(nodes, screen.expect ?? [], frame), image }
          }
          // A busy machine drops a tap or a tree read now and then: one more try from a fresh launch.
          try {
            return once()
          } catch {
            try {
              return once()
            } catch (error) {
              return { app: app.name, mode, findings: [], error: String(error) }
            }
          }
        }),
      ),
    }))
