import { HTTP_NO_CONTENT, HTTP_UNAUTHORIZED, RESUME_DELAYS_MS, TERMINAL_STREAM_EVENTS } from './constants'

export type TerminalEvent = (typeof TERMINAL_STREAM_EVENTS)[number]

export type StreamFrame = { type: string; seq?: number }

export type StreamClosure = {
  kind: 'Network' | 'Refused' | 'Aborted' | 'Response'
  message: string
  status?: number
}

export type StreamCursor = { lastSeq: number | null; terminal: TerminalEvent | null }

export type ResumeBudget = { resumes: number; refreshed: boolean }

export type NextStep =
  | { kind: 'finished'; reason: 'terminal' | 'idle' | 'aborted' }
  | { kind: 'resume'; after: number | null; delayMs: number }
  | { kind: 'refreshThenResume'; after: number | null }
  | { kind: 'failed'; closure: StreamClosure }

export const FRESH_BUDGET: ResumeBudget = { resumes: 0, refreshed: false }

export const startCursor = (after: number | null = null): StreamCursor => ({ lastSeq: after, terminal: null })

const isTerminal = (type: string): type is TerminalEvent => (TERMINAL_STREAM_EVENTS as readonly string[]).includes(type)

export const advance = (cursor: StreamCursor, frame: StreamFrame): StreamCursor => ({
  lastSeq: frame.seq ?? cursor.lastSeq,
  terminal: isTerminal(frame.type) ? frame.type : cursor.terminal,
})

const resumeOrFail = (cursor: StreamCursor, closure: StreamClosure, budget: ResumeBudget): NextStep => {
  const delayMs = RESUME_DELAYS_MS[budget.resumes]
  return delayMs === undefined ? { kind: 'failed', closure } : { kind: 'resume', after: cursor.lastSeq, delayMs }
}

const isServerError = (status: number | undefined) => status !== undefined && status >= 500

export const nextStep = (cursor: StreamCursor, closure: StreamClosure, budget: ResumeBudget): NextStep => {
  if (cursor.terminal !== null) return { kind: 'finished', reason: 'terminal' }
  if (closure.kind === 'Aborted') return { kind: 'finished', reason: 'aborted' }
  if (closure.kind === 'Refused') return { kind: 'failed', closure }
  if (closure.kind === 'Network') return resumeOrFail(cursor, closure, budget)
  if (closure.status === HTTP_NO_CONTENT) return { kind: 'finished', reason: 'idle' }
  if (closure.status === HTTP_UNAUTHORIZED) {
    return budget.refreshed ? { kind: 'failed', closure } : { kind: 'refreshThenResume', after: cursor.lastSeq }
  }
  return isServerError(closure.status) ? resumeOrFail(cursor, closure, budget) : { kind: 'failed', closure }
}

export const spend = (budget: ResumeBudget, step: NextStep): ResumeBudget => {
  if (step.kind === 'resume') return { ...budget, resumes: budget.resumes + 1 }
  if (step.kind === 'refreshThenResume') return { ...budget, refreshed: true }
  return budget
}
