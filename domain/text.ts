// U+2060 WORD JOINER forbids a line break on both sides (UAX #14 class WJ) and draws nothing.
export const WORD_JOINER = '⁠'

const HANGUL = /[ᄀ-ᇿ㄰-㆏가-힣]/u

// Two letters side by side, neither a space nor a joiner already there, so text joined once is left as it is.
const NEIGHBOURS = /([^\s⁠])(?=([^\s⁠]))/gu

// What carries on the letter before it, so no joiner goes in between: a decomposed syllable's vowel and final (both
// conjoining jamo blocks), a combining accent, a zero width joiner. The data module runs on Hermes, which has no
// Intl.Segmenter, so the grapheme boundary is this rule; domain/text.test.ts checks it against Intl.Segmenter.
const CONTINUES = /^(?:[\u1160-\u11FF]|[\uD7B0-\uD7FF]|[\u0300-\u036F]|\u200D)$/u
const breaksBefore = (a: string, b: string) => !CONTINUES.test(b) && a !== '\u200D'

// fo-mobile breaks Korean only between words (lineBreakStrategyIOS="hangul-word"); Exact text has no such setting, so
// a word with Hangul in it is joined letter to letter and lines break at its spaces. Latin runs keep their own breaks.
export const keepHangulWords = (text: string) =>
  text.replace(NEIGHBOURS, (_, a: string, b: string) => ((HANGUL.test(a) || HANGUL.test(b)) && breaksBefore(a, b) ? a + WORD_JOINER : a))

/**
 * keepHangulWords over runs drawn side by side (bold, a link, a find hit): the joiners are placed on the whole line,
 * so a word split across two runs stays whole too; a joiner between two runs starts the second (fo-mobile keepPartsWhole).
 */
export const keepPartsWhole = (parts: readonly string[]) => {
  const whole = keepHangulWords(parts.join(''))
  let at = 0
  return parts.map((part) => {
    let out = ''
    for (let seen = 0; seen < part.length; ) {
      if (whole[at] === WORD_JOINER && part[seen] !== WORD_JOINER) out += whole[at++]
      else {
        out += whole[at++]
        seen++
      }
    }
    return out
  })
}
