export type Awaiting = 'approval' | 'choice'

export type ToolState = 'run' | 'ok' | 'err' | 'wait'

export type Attachment = { kind: 'file' | 'document' | 'posting' | 'link'; id: string; title: string }

export type ServerError = { code: string; message: string; details?: unknown }

type Stamp = { seq: number; at: string; turn: string }

type StatusFrame =
  | { type: 'status'; text: string; phase: 'queued'; since: string; ahead: number }
  | { type: 'status'; text: string; phase: 'thinking' | 'working'; since: string }
  | { type: 'status'; text: string; phase: 'waiting'; since: string; for: 'answer' | 'confirm'; cardId: string }

type ProgressFrame =
  | { type: 'token'; text: string }
  | StatusFrame
  | {
      type: 'tool'
      name: string
      state: ToolState
      summary: string
      target?: string
      resultLine?: string
      extra?: string[]
      warning?: string
      result?: Record<string, unknown>
    }
  | { type: 'a2ui'; kind: string; surfaceId: string; messages: unknown[] }
  | { type: 'think'; seconds: number; phase: string }
  | { type: 'file'; name: string; mime: string; fileId: string; documentId: string | null; downloadUrl: string }
  | { type: 'notice'; text: string }
  | { type: 'cancelled'; resumable: boolean }
  | { type: 'done'; operation: unknown; awaiting?: Awaiting; sources?: Attachment[] }

type FailureFrame = { type: 'error'; error: ServerError }

export type StreamEvent = (ProgressFrame & Stamp) | (FailureFrame & Partial<Stamp>)

export type StreamEventType = StreamEvent['type']

export type RunNotice = { kind: 'stopped'; resumable: boolean } | { kind: 'failed'; text: string }

export type ChatItem =
  /** chips: the names of what went with the message, shown as fo-mobile UserBubbleView's chip (local sends only). */
  | { type: 'user'; id: string; text: string; chips?: string[] }
  | { type: 'agentText'; id: string; text: string; sources?: Attachment[]; undo?: string }
  | {
      type: 'tool'
      id: string
      name: string
      action: string
      state: ToolState
      target?: string
      result?: string
      extra?: string[]
      warning?: string
      error?: string
    }
  | { type: 'surface'; id: string; kind: string; messages: unknown[] }
  | { type: 'think'; id: string; seconds: number }
  | { type: 'file'; id: string; name: string; url: string }
  | { type: 'notice'; id: string; notice: RunNotice }
  | { type: 'worked'; id: string; seconds: number }
  | { type: 'error'; id: string; code: string; message: string; details?: unknown }

export type RunStatus = { text: string; ahead: number | null }

export type Run =
  | { phase: 'idle'; interrupted: boolean }
  | { phase: 'running'; startedAt: number; status: RunStatus | null; waitingOn: string | null; after: string | null }
  // awaiting null: a reopened chat whose last turn waits on a card (fo-mobile restoreBotTurns `waiting` with no `awaiting`).
  | { phase: 'awaiting'; awaiting: Awaiting | null; surfaceId: string | null }

export type Link =
  | { phase: 'closed' }
  | { phase: 'reload' }
  // resend: a send not yet answered, which a 401 may send once more after the token is renewed.
  | { phase: 'open'; turn: string | null; seq: number | null; retries: number; resend: boolean }
  | { phase: 'resend' }
  | { phase: 'resume'; turn: string | null; seq: number; retries: number; delayMs: number; refresh: boolean }

export type ChatState = { items: ChatItem[]; run: Run; link: Link }

export type CloseReason = { kind: 'ended' } | { kind: 'idle' } | { kind: 'unauthorized' } | { kind: 'rejected'; error: ServerError }

export type ChatAction =
  | { type: 'send'; id: string; text: string; at: number; chips?: string[] }
  // send: the follow opens for a message posted again (a consent's release), so a 401 before any frame resends it once.
  | { type: 'follow'; turn: string | null; after: number | null; at: number; send?: boolean }
  | { type: 'frame'; event: StreamEvent }
  | { type: 'closed'; reason: CloseReason }
  | { type: 'stopped'; resumable: boolean }
  | { type: 'paused' }
  | { type: 'resent' }
  | { type: 'answer'; surfaceId: string; picked: string[]; at: number }
  | { type: 'answerDone' }
  | { type: 'reopen'; surfaceId: string; error: ServerError }
  // A turn's sources read after its run: push-be's live done frame leaves them out (gateway conversations.ts frameOf).
  | { type: 'sources'; turn: string; sources: Attachment[] }
