// push-fe packages/shared/src/hangul-search.ts (02ec06ac), which fo-mobile's @mention list searches with:
// whole, prefix and contained text, then 초성 (ㅋㅋㅇ finds 카카오), then jamo (칵 finds 카카오), then a query typed on the
// English layout (zkzkdh finds 카카오). Results keep their order within a rank.
import { convertQwertyToHangul, disassemble, getChoseong } from 'es-hangul'

export type Match = { rank: number }

const CHOSEONG_ONLY = /^[ㄱ-ㅎ]+$/
const normalize = (value: string) => value.toLowerCase().replace(/\s+/g, '')

const startsBy = (text: string, needle: string, project: (value: string) => string) => {
  const chars = Array.from(text)
  for (let start = 0; start < chars.length; start += 1) {
    if (chars[start] === ' ') continue
    let acc = ''
    for (let end = start; end < chars.length; end += 1) {
      acc += project(chars[end] ?? '')
      if (acc.startsWith(needle)) return true
      if (!needle.startsWith(acc)) break
    }
  }
  return false
}

export const matchHangul = (text: string, rawQuery: string): Match | null => {
  const query = normalize(rawQuery)
  if (!query) return null
  if (normalize(text) === query) return { rank: 0 }
  const at = text.toLowerCase().indexOf(rawQuery.trim().toLowerCase())
  if (at === 0) return { rank: 1 }
  if (at > 0) return { rank: 2 }
  if (CHOSEONG_ONLY.test(query) && startsBy(text, query, getChoseong)) return { rank: 3 }
  if (startsBy(text, disassemble(query), disassemble)) return { rank: 4 }
  if (/^[a-z]+$/.test(query)) {
    const converted = convertQwertyToHangul(query)
    if (converted && converted !== query && matchHangul(text, converted)) return { rank: 5 }
  }
  return null
}

/** The items any of whose fields match, best rank first. An empty query keeps every item. */
export const searchHangul = <T>(items: T[], query: string, fields: (item: T) => string[]): T[] => {
  if (!query.trim()) return items
  return items
    .flatMap((item, index) => {
      const ranks = fields(item).flatMap((f) => matchHangul(f, query)?.rank ?? [])
      return ranks.length ? [{ item, rank: Math.min(...ranks), index }] : []
    })
    .sort((a, b) => a.rank - b.rank || a.index - b.index)
    .map(({ item }) => item)
}
