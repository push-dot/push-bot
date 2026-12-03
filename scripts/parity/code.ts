// The code half of the parity report: every pair in SCREENS, fo-mobile value against push-bot value.
import { canonFo, canonPb, diff, type Row, splitGaps, TEXT_KEYS } from './compare'
import { type Fo, type FoTarget, foElement, isText, type Val } from './fo'
import { createPb } from './pb'
import type { Screen } from './screens'

export type PairResult = { name: string; fo: string; pb: string; rows: Row[]; unresolved: string[]; error?: string }
// Three counts of value rows, never a ratio: a share reads as coverage, and rows the reader could not resolve would vanish.
export type CodeResult = { key: string; title: string; pairs: PairResult[]; same: number; differ: number; unknown: number }

// Adds a parent's side padding (and gap) to the element, as push-bot writes it on the element itself.
const inset = (own: Record<string, Val>, parent: Record<string, Val>, how: NonNullable<FoTarget['inset']>) => {
  const add = (key: string, by: Val) => {
    if (typeof by !== 'number' || by === 0) return
    const v = own[key] ?? 0
    own[key] = typeof v === 'number' ? v + by : v
  }
  add(`${how.into}Left`, parent.paddingLeft)
  add(`${how.into}Right`, parent.paddingRight)
  if (how.gapAbove) add(`${how.into}Top`, parent.gap)
}

export const runCode = (fo: Fo, root: string, screens: Screen[]): CodeResult[] => {
  const pb = createPb(root)
  return screens.map((screen) => {
    const pairs = screen.pairs.map((pair): PairResult => {
      try {
        const f = foElement(fo, pair.fo)
        const p = pb.element(pair.pb)
        const foValues = canonFo(f.values, pair.props)
        if (pair.fo.inset) inset(foValues, canonFo(foElement(fo, pair.fo.inset.parent).values), pair.fo.inset)
        const pbValues = canonPb(p.values, pair.props)
        // A fo-mobile box without type set is the box around the words; push-bot often puts both on one text line.
        if (foValues.fontSize === undefined) for (const k of TEXT_KEYS) delete pbValues[k]
        splitGaps(foValues, pbValues)
        // Unistyles `variants` set more keys by props the reader does not know.
        const foOpen = Object.keys(f.values).some((k) => k.startsWith('...') || k === 'variants')
        const rows = diff(foValues, pbValues, {
          inherit: isText(f.tag) ? pb.colors['push.t1'] : undefined,
          foOpen,
          lightOnly: pair.light,
          unjudged: pair.unjudged,
        })
        return { name: pair.name, fo: `${f.file}:${f.line}`, pb: `${p.file}:${p.line}`, rows, unresolved: f.unresolved }
      } catch (error) {
        return { name: pair.name, fo: pair.fo.file, pb: pair.pb.file, rows: [], unresolved: [], error: String(error) }
      }
    })
    const rows = pairs.flatMap((p) => p.rows)
    const count = (test: (v: Row['verdict']) => boolean) => rows.filter((r) => test(r.verdict)).length
    return {
      key: screen.key,
      title: screen.title,
      pairs,
      same: count((v) => v === 'same'),
      differ: count((v) => v !== 'same' && v !== 'unknown'),
      // A pair whose element is not found cannot be judged either.
      unknown: count((v) => v === 'unknown') + pairs.filter((p) => p.error).length,
    }
  })
}
