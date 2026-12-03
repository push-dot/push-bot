import type { Overlay, Result, Write } from '../../app.contract.d.ts'
import { TONES } from '../../domain/me'
import { LANGS, READ_FILES_COPY, toneRowLabel } from '../../domain/settings-copy'

type Settings = Result<'meSettings'>

const refused = (reply: unknown) => typeof reply === 'object' && reply !== null && 'ok' in reply && reply.ok === false

// What one settings write shows before its reply, as fo-mobile's useSettingsQuery `onMutate` does.
const applied = (shown: Settings, write: Write): Settings => {
  if (write.source === 'meSetReference') return { ...shown, reference: write.args[0] }
  if (write.source === 'meSetMarketing') return { ...shown, marketing: write.args[0] }
  if (write.source === 'meSetTalk') {
    const [key, value] = write.args
    const locale = LANGS.find((l) => l.key === value)
    const tone = TONES.find((t) => t.key === value)
    if (key === 'locale' && locale) return { ...shown, localeKey: locale.key, localeLabel: locale.label }
    if (key === 'defaultTone' && tone) return { ...shown, toneKey: tone.key, toneLabel: toneRowLabel(tone.label) }
    return shown
  }
  if (write.source !== 'meSetNotify') return shown
  const [key, on] = write.args
  if (key === 'profilePublic') return { ...shown, profilePublic: on }
  if (key === READ_FILES_COPY.key) return { ...shown, readFiles: on }
  return { ...shown, notifications: shown.notifications.map((n) => (n.key === key ? { ...n, on } : n)) }
}

/**
 * The 설정 switches and pickers show their new value at once. A refused write (`ok: false`) stops showing, so the row goes
 * back to the server's value that the refresh after the write reads, as fo-mobile's `onError` puts the old settings back.
 */
export const meOverlay: Overlay = (source, _args, answer, writes) => {
  if (source !== 'meSettings') return undefined
  return writes.filter((w) => !refused(w.reply)).reduce(applied, answer as Settings) as never
}
