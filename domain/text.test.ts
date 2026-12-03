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

// components/text.contract keepWords copies this rule for words a view writes; screens/chat/attach.test.contract
// expects this same output from it, so the two cannot drift apart unnoticed.
test('a decomposed Hangul name (as iOS Files gives it) is joined letter to letter too', () => {
  expect(keepHangulWords('이력서 ㅋ v2'.normalize('NFD'))).toBe('ᄋ⁠ᅵ⁠ᄅ⁠ᅧ⁠ᆨ⁠ᄉ⁠ᅥ ㅋ v2')
})
