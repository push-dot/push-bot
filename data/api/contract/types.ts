// Copied from push-fe packages/api-client/src/types.ts at 25be7cf4c02f0460e55d1a59f096ae257eed4d25 (only LinkKind, AiOptions, AccessMode, ChatIntent, ToolTier, ToolRunState, StreamEvent).
// Do not edit. Run `bun scripts/sync-contract.ts --write` to copy again.
import type { A2uiFrame } from './a2ui'

export type LinkKind = 'job' | 'github' | 'portfolio' | 'blog' | 'other'

export type AiOptions = {
  provider: 'OPENAI' | 'OPENROUTER' | 'CLAUDE' | 'GEMINI' | 'GROK'
  model: string
  effort: 'LOW' | 'MEDIUM' | 'HIGH' | 'MAX'
}

export type AccessMode = 'ALWAYS_ASK' | 'AUTO' | 'BYPASS'

export type ChatIntent =
  | 'posting'
  | 'review'
  | 'interview'
  | 'general'
  | 'match_posting'
  | 'fit'
  | 'gaps'
  | 'experience'
  | 'boost'
  | 'find_postings'
  | 'deadline_postings'
  | 'applications'
  | 'calendar'
  | 'hub_profile'
  | 'offer_reply'
  | 'coffee_chat'
  | 'career_post'

export type ToolTier = 'READ' | 'EXTERNAL_READ' | 'SAFE_WRITE' | 'RISKY_WRITE'

export type ToolRunState = 'run' | 'ok' | 'err' | 'wait'

export type StreamEvent = (
  | { type: 'token'; text: string }
  | { type: 'status'; text: string }
  | { type: 'done'; operation: unknown; awaiting?: 'approval' | 'choice' }
  | { type: 'error'; error: { code: string; message: string; details?: unknown } }
  | { type: 'cancelled' }
  | {
      type: 'tool'
      name: string
      state: ToolRunState
      summary: string
      tier?: ToolTier
      result?: Record<string, unknown>
      target?: string
      resultLine?: string
      extra?: string[]
      warning?: string
    }
  | A2uiFrame
  | { type: 'think'; seconds: number; phase: string }
  | { type: 'file'; name: string; mime: string; fileId: string; documentId: string | null; downloadUrl: string }
) & { seq?: number }
