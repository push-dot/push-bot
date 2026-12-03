import { expect, test } from 'bun:test'
import { keepHangulWords, keepPartsWhole, WORD_JOINER } from './text'

test('a Korean word breaks only at its spaces', () => {
  expect(keepHangulWords('이용 절차를 정합니다.')).toBe(['이', '용 절', '차', '를 정', '합', '니', '다', '.'].join(WORD_JOINER))
})

test('Latin runs and spaces stay as they were', () => {
  expect(keepHangulWords('see https://push.app/x now')).toBe('see https://push.app/x now')
  expect(keepHangulWords('Push서비스')).toBe(['Push', '서', '비', '스'].join(WORD_JOINER))
})

test('text joined once is left as it is', () => {
  const once = keepHangulWords('공고 읽는 중')
  expect(keepHangulWords(once)).toBe(once)
})

test('runs side by side are joined across their edges, and dropping the joiners gives the text back', () => {
  const J = WORD_JOINER
  const parts = keepPartsWhole(['토스', '가 ', '맞', '아요'])
  expect(parts).toEqual([`토${J}스`, `${J}가 `, '맞', `${J}아${J}요`])
  expect(parts.join('')).toBe(keepHangulWords('토스가 맞아요'))
  expect(parts.join('').replaceAll(WORD_JOINER, '')).toBe('토스가 맞아요')
})

const graphemes = (text: string) => [...new Intl.Segmenter('ko', { granularity: 'grapheme' }).segment(text)].map((g) => g.segment)

// A joiner inside a letter splits it: a decomposed syllable (as iOS Files names a file) would draw as loose jamo.
test('joiners go only between letters: every letter of a decomposed name, an accent or an emoji stays whole', () => {
  for (const text of ['이력서 ㅋ v2'.normalize('NFD'), '가\u0301나', '👩\u200D💻개발']) {
    const joined = keepHangulWords(text)
    expect(graphemes(joined).filter((g) => g !== WORD_JOINER)).toEqual(graphemes(text))
    expect(joined.replaceAll(WORD_JOINER, '')).toBe(text)
  }
})

// components/text.contract keepWords copies this rule for words a view writes; screens/chat/attach.test.contract
// expects this same output from it, so the two cannot drift apart unnoticed.
test('a decomposed Hangul name is joined syllable to syllable, as composed text is', () => {
  const name = '이력서 ㅋ v2'.normalize('NFD')
  expect(keepHangulWords(name)).toBe(keepHangulWords('이력서 ㅋ v2').normalize('NFD'))
  expect(keepHangulWords(name)).toBe('이⁠력⁠서 ㅋ v2')
})
