// Wire types of the endpoints the bot screens read beyond bot-contract.ts. Trimmed from push-fe packages/api-client/src/types.ts.
export type PageInfo = { nextCursor: string | null; hasMore: boolean; total?: number }
export type DataEnvelope<T> = { data: T }
export type ListEnvelope<T> = { data: T[]; page: PageInfo }

export type PostingWire = {
  id: string
  company: string
  title: string
  deadline: string | null
  careerMin: number
  careerMax: number | null
}

export type NotificationType = 'DEADLINE' | 'OFFER' | 'COMMENT' | 'AI_DONE' | 'APPLICATION_STAGE'
export type AppNotification = {
  id: string
  type: NotificationType
  title: string
  body: string
  target: { kind: 'posting' | 'offer' | 'post' | 'conversation' | 'calendar' | 'activity' | 'bot'; id: string; messageId?: string }
  readAt: string | null
  createdAt: string
}
