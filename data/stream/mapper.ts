import {
  advance,
  FRESH_BUDGET,
  type NextStep,
  nextStep,
  type ResumeBudget,
  type StreamClosure,
  type StreamCursor,
  type StreamFrame,
  startCursor,
} from '../../domain/stream'
import { type ParseFailure, parseFrame } from './frames'

export type ExactStreamEvent = {
  type: string
  data?: string | ArrayBuffer
  kind?: string
  message?: string
  status?: number
}

export type StreamSnapshot<S> = { state: S; cursor: StreamCursor; next: NextStep | null }

export type StreamMapperOptions<S, F extends StreamFrame> = {
  initial: S
  fold: (state: S, frame: F | ParseFailure) => S
  after?: number | null
  budget?: ResumeBudget
}

const CLOSURE_KINDS: readonly StreamClosure['kind'][] = ['Network', 'Refused', 'Aborted', 'Response']

const closureOf = (event: ExactStreamEvent): StreamClosure => ({
  kind: CLOSURE_KINDS.find((kind) => kind === event.kind) ?? 'Network',
  message: event.message ?? '',
  status: event.status,
})

export const createStreamMapper = <S, F extends StreamFrame>(options: StreamMapperOptions<S, F>) => {
  const budget = options.budget ?? FRESH_BUDGET
  let snapshot: StreamSnapshot<S> = { state: options.initial, cursor: startCursor(options.after ?? null), next: null }

  return (event: ExactStreamEvent): StreamSnapshot<S> => {
    if (snapshot.next !== null || event.type === 'open') return snapshot
    if (event.type === 'error') {
      snapshot = { ...snapshot, next: nextStep(snapshot.cursor, closureOf(event), budget) }
      return snapshot
    }
    const frame = parseFrame<F>(event.data)
    snapshot = { ...snapshot, state: options.fold(snapshot.state, frame), cursor: advance(snapshot.cursor, frame) }
    return snapshot
  }
}
