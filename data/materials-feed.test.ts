import { describe, expect, test } from 'bun:test'
import type { Material, MaterialsPage, MaterialsQuery } from './api/contract/bot-contract'
import type { MaterialsApi } from './api/materials'
import { createMaterialsFeed } from './materials-feed'

const link = (id: string): Material => ({
  kind: 'link',
  id,
  title: id,
  url: `https://${id}.dev`,
  host: `${id}.dev`,
  linkKind: 'other',
  addedAt: '2026-10-03T00:00:00Z',
  lastCheckedAt: null,
  lastCheckOk: null,
})
const docs = (ids: string[], nextCursor: string | null): MaterialsPage => ({
  counts: { doc: 3, bookmark: 0, link: 0 },
  sections: [
    {
      section: 'doc',
      items: ids.map(
        (id) =>
          ({
            ...link(id),
            kind: 'file',
            mimeType: 'x',
            size: 1,
            pageCount: null,
            origin: 'UPLOAD',
            createdBy: null,
            updatedAt: '2026-11-02T00:00:00Z',
          }) as Material,
      ),
      nextCursor,
    },
  ],
})

const setup = (reply: (q: MaterialsQuery) => MaterialsPage | Error) => {
  const queries: MaterialsQuery[] = []
  const api = {
    list: async (q: MaterialsQuery) => {
      queries.push(q)
      const r = reply(q)
      if (r instanceof Error) throw r
      return r
    },
  } as unknown as MaterialsApi
  return { queries, feed: createMaterialsFeed(api, () => new Date(2026, 10, 9)) }
}

const ids = (v: { rows: { type: string; id: string }[] }) => v.rows.filter((r) => r.type === 'material').map((r) => r.id)

describe('materials feed', () => {
  test('more fetches only the next page and appends it', async () => {
    const { feed, queries } = setup((q) => (q.cursor === 'c1' ? docs(['c'], null) : docs(['a', 'b'], 'c1')))
    expect(ids(await feed.load('doc', '', 1))).toEqual(['a', 'b'])
    expect(await feed.more('doc', '', 1)).toEqual({ ok: true })
    expect(ids(await feed.load('doc', '', 1))).toEqual(['a', 'b', 'c'])
    expect(queries.map((q) => q.cursor)).toEqual([undefined, 'c1'])
  })

  test('a failed more keeps the list and reports it, and can be tried again', async () => {
    let fail = true
    const { feed } = setup((q) => (q.cursor === 'c1' ? (fail ? new Error('net') : docs(['c'], null)) : docs(['a'], 'c1')))
    await feed.load('doc', '', 1)
    expect(await feed.more('doc', '', 1)).toEqual({ ok: false })
    expect(ids(await feed.load('doc', '', 1))).toEqual(['a'])
    fail = false
    expect(await feed.more('doc', '', 1)).toEqual({ ok: true })
    expect(ids(await feed.load('doc', '', 1))).toEqual(['a', 'c'])
  })

  test('a new epoch or query starts over; the same ones read the cache', async () => {
    const { feed, queries } = setup(() => docs(['a'], null))
    await feed.load('doc', '', 1)
    await feed.load('doc', '', 1)
    expect(queries).toHaveLength(1)
    await feed.load('doc', '', 2)
    await feed.load('doc', '토스', 2)
    expect(queries.map((q) => q.q)).toEqual([undefined, undefined, '토스'])
  })

  test('a failed load throws so the screen keeps what it shows', async () => {
    const { feed } = setup(() => new Error('net'))
    await expect(feed.load('all', '', 1)).rejects.toThrow('net')
  })

  test('the all tab has no next page; clear drops the list', async () => {
    const { feed, queries } = setup(() => docs(['a'], 'c1'))
    await feed.load('all', '', 1)
    expect(await feed.more('all', '', 1)).toEqual({ ok: true })
    expect(queries).toHaveLength(1)
    feed.clear()
    await feed.load('all', '', 1)
    expect(queries).toHaveLength(2)
  })

  test('the empty bookmark tab opens the posting list', async () => {
    const { feed } = setup(() => ({ counts: { doc: 0, bookmark: 0, link: 0 }, sections: [] }))
    expect(await feed.load('bookmark', '', 1)).toMatchObject({ state: 'empty', actionLabel: '공고 둘러보기', appUrl: 'push://postings' })
  })

  describe('racing reads', () => {
    const gated = () => {
      const gates: Record<string, () => void> = {}
      const api = {
        list: (q: MaterialsQuery) =>
          new Promise<MaterialsPage>((resolve) => {
            gates[`${q.tab}${q.cursor ?? ''}`] = () => resolve(q.cursor ? docs(['next'], null) : docs([`${q.tab}-1`], 'c1'))
          }),
      } as unknown as MaterialsApi
      return { gates, feed: createMaterialsFeed(api, () => new Date(2026, 10, 9)) }
    }
    const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

    test('a slower read of the tab left does not replace the list of the tab shown', async () => {
      const { feed, gates } = gated()
      const first = feed.load('doc', '', 1)
      const second = feed.load('link', '', 1)
      await settle()
      gates.link?.()
      await second
      gates.doc?.()
      await first
      expect(ids(await feed.load('link', '', 1))).toEqual(['link-1'])
    })

    test('a next page that arrives after the list was replaced is dropped', async () => {
      const { feed, gates } = gated()
      const initial = feed.load('doc', '', 1)
      await settle()
      gates.doc?.()
      await initial
      const more = feed.more('doc', '', 1)
      await settle()
      const other = feed.load('link', '', 1)
      await settle()
      gates.link?.()
      await other
      gates.docc1?.()
      await more
      expect(ids(await feed.load('link', '', 1))).toEqual(['link-1'])
    })
  })
})
