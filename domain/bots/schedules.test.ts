import { describe, expect, test } from 'bun:test'
import { DomainError, failureFrom } from '../errors'
import { hourLabel, scheduleBody, scheduleErrorLine, scheduleRow, scheduleSaveError, scheduleTiming } from './schedules'

describe('schedules', () => {
  test('timing reads in Korean', () => {
    expect(hourLabel(0)).toBe('오전 12시')
    expect(hourLabel(15)).toBe('오후 3시')
    expect(scheduleTiming({ cadence: 'DAILY', hour: 9, weekday: null })).toBe('매일 오전 9시')
    expect(scheduleTiming({ cadence: 'WEEKDAYS', hour: 18, weekday: null })).toBe('평일 오후 6시')
    expect(scheduleTiming({ cadence: 'WEEKLY', hour: 9, weekday: 1 })).toBe('매주 월요일 오전 9시')
  })
  test('last run errors say why', () => {
    expect(scheduleErrorLine(null)).toBe('')
    expect(scheduleErrorLine('BOT_BUSY')).toBe('Bot이 다른 일을 하고 있어서 이번에는 건너뛰었어요')
    expect(scheduleErrorLine('X')).toBe('지난번에 실행하지 못했어요')
    expect(
      scheduleRow({
        id: '1',
        botId: 'b',
        prompt: '새 공고',
        cadence: 'DAILY',
        hour: 9,
        weekday: null,
        enabled: true,
        nextRunAt: '',
        lastRunAt: null,
        lastError: 'BOT_BUSY',
      }).error,
    ).not.toBe('')
  })
  test('a draft needs text within the limit and sends a weekday only for weekly', () => {
    expect(scheduleBody({ prompt: '  ', cadence: 'DAILY', hour: 9, weekday: 1 })).toBeNull()
    expect(scheduleBody({ prompt: 'a'.repeat(501), cadence: 'DAILY', hour: 9, weekday: 1 })).toBeNull()
    expect(scheduleBody({ prompt: ' 새 공고 ', cadence: 'DAILY', hour: 9, weekday: 1 })).toEqual({ prompt: '새 공고', cadence: 'DAILY', hour: 9 })
    expect(scheduleBody({ prompt: 'x', cadence: 'WEEKLY', hour: 9, weekday: 3 })).toEqual({ prompt: 'x', cadence: 'WEEKLY', hour: 9, weekday: 3 })
  })
  test('save errors use the server limit, else a default', () => {
    const fail = (code: string, details?: unknown) => new DomainError(failureFrom(403, { error: { code, message: 'm', details } }))
    expect(scheduleSaveError(fail('SCHEDULE_LIMIT', { limit: 3 }))).toBe('예약은 3개까지 만들 수 있어요')
    expect(scheduleSaveError(fail('SCHEDULE_LIMIT'))).toBe('예약은 5개까지 만들 수 있어요')
    expect(scheduleSaveError(fail('CONSENT_REQUIRED'))).toBe('Bot을 쓰려면 동의가 필요해요')
    expect(scheduleSaveError(new Error('x'))).toBe('예약하지 못했어요. 잠시 뒤에 다시 해 주세요.')
  })
})
