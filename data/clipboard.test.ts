import { describe, expect, test } from 'bun:test'
import { createCopiedLinks } from './clipboard'

describe('copied links', () => {
  test('the link sheet reads one web address from the clipboard; other sheets never read it', async () => {
    let reads = 0
    const links = createCopiedLinks(async () => {
      reads += 1
      return ' https://toss.im/jobs/1 \n'
    })
    expect(await links.read('b1', 'fit')).toBe('')
    expect(reads).toBe(0)
    expect(await links.read('b1', 'link')).toBe('https://toss.im/jobs/1')
    expect(await links.of('b1')).toBe('https://toss.im/jobs/1')
    expect(await links.of('b2')).toBe('')
  })

  test('text that is not one address, or a refused read, leaves no chip', async () => {
    expect(await createCopiedLinks(async () => '토스 공고 https://toss.im').read('b1', 'link')).toBe('')
    expect(await createCopiedLinks(() => Promise.reject(new Error('NotAllowedError'))).read('b1', 'link')).toBe('')
  })
})
