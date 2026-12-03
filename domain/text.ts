// U+2060 WORD JOINER forbids a line break on both sides (UAX #14 class WJ) and draws nothing.
export const WORD_JOINER = '⁠'

const HANGUL = /[ᄀ-ᇿ㄰-㆏가-힣]/u

// fo-mobile breaks Korean only between words (lineBreakStrategyIOS="hangul-word"); Exact text has no such setting, so
// a word with Hangul in it is joined letter to letter and lines break at its spaces. Latin runs keep their own breaks.
export const keepHangulWords = (text: string) =>
  text.replace(/(\S)(?=(\S))/gu, (_, a: string, b: string) => (HANGUL.test(a) || HANGUL.test(b) ? a + WORD_JOINER : a))
