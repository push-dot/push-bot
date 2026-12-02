import { describe, expect, test } from 'bun:test'
import type { QuickStartApi } from './api/quick-start'
import { createQuickStarts, loadMentionGroups } from './quick-start'

const posting = { id: 'p1', company: '토스', title: '백엔드', location: '서울', careerMin: 3, careerMax: 5 }
const NOW = new Date('2026-12-03T00:00:00Z')

const apiWith = (over: Partial<QuickStartApi>): QuickStartApi =>
  ({
    bookmarks: async () => [posting],
    recent: async () => [],
    applications: async () => [],
    offers: async () => [],
    follows: async () => [],
    profile: async () => ({ careers: [], skills: [] }),
    documents: async () => [{ id: 'd1', fileName: '이력서.pdf' }],
    hubDocumentId: async () => 'hub1',
    ...over,
  }) as QuickStartApi

describe('quick starts', () => {
  test('one list failing (the recent postings) leaves it out and keeps the rest', async () => {
    const quick = createQuickStarts(apiWith({ recent: async () => Promise.reject(new Error('down')) }), () => NOW)
    const view = await quick.read('b1', 'fit')
    expect(view.items.map((i) => i.id)).toEqual(['p1'])
    expect(view.segments).toEqual(['북마크 1'])
  })

  test('every list failing fails the read', async () => {
    const down = async () => Promise.reject(new Error('down'))
    const quick = createQuickStarts(apiWith({ bookmarks: down, recent: down }), () => NOW)
    await expect(quick.read('b1', 'fit')).rejects.toThrow('down')
  })

  test('the hub profile resolves to its document id and a picked document to its own', async () => {
    const quick = createQuickStarts(apiWith({}), () => NOW)
    await quick.read('b1', 'boost')
    const posts: { text: string; documentId: string }[] = []
    const args = { ids: 'p1', url: '', chips: '', option: false, task: '', custom: '' }
    await quick.send('b1', 'boost', { ...args, docId: 'hub-profile' }, (text, q) => posts.push({ text, documentId: q.documentId }))
    await quick.send('b1', 'boost', { ...args, docId: 'd1' }, (text, q) => posts.push({ text, documentId: q.documentId }))
    expect(posts).toEqual([
      { text: '토스 백엔드 공고에 맞춰 허브 프로필 점수를 올려 주세요', documentId: 'hub1' },
      { text: '토스 백엔드 공고에 맞춰 이력서 점수를 올려 주세요', documentId: 'd1' },
    ])
  })

  test('a link start reads the hub profile when no document is picked', async () => {
    const quick = createQuickStarts(apiWith({}), () => NOW)
    const posts: { text: string; documentId: string }[] = []
    await quick.send('b1', 'link', { ids: '', url: 'https://toss.im/jobs/1', chips: '', option: false, docId: '', task: '', custom: '' }, (text, q) =>
      posts.push({ text, documentId: q.documentId }),
    )
    expect(posts).toEqual([{ text: 'https://toss.im/jobs/1 공고에 맞춰 허브 프로필을 고쳐 주세요', documentId: 'hub1' }])
  })

  test('a start still goes when the hub profile id cannot be read', async () => {
    const quick = createQuickStarts(apiWith({ hubDocumentId: async () => Promise.reject(new Error('down')) }), () => NOW)
    const posts: string[] = []
    const reply = await quick.send(
      'b1',
      'link',
      { ids: '', url: 'https://toss.im/jobs/1', chips: '', option: false, docId: '', task: '', custom: '' },
      (text) => posts.push(text),
    )
    expect(reply).toEqual({ ok: true })
    expect(posts).toHaveLength(1)
  })

  test('a start with nothing to send posts nothing', async () => {
    const quick = createQuickStarts(apiWith({}), () => NOW)
    const posts: string[] = []
    const reply = await quick.send('b1', 'gap', { ids: '', url: '', chips: '', option: false, docId: '', task: '', custom: '' }, (text) => posts.push(text))
    expect(reply).toEqual({ ok: false })
    expect(posts).toEqual([])
  })
})

describe('@ list', () => {
  const down = async () => {
    throw new Error('down')
  }

  test('a list that fails leaves its group out; all three failing rejects so nothing empty is kept', async () => {
    const groups = await loadMentionGroups(apiWith({ documents: down, links: async () => [] }), NOW.getTime())
    expect(groups.map((g) => g.items.length)).toEqual([1, 0, 0])
    await expect(loadMentionGroups(apiWith({ bookmarks: down, documents: down, links: down }), NOW.getTime())).rejects.toThrow('down')
  })
})
