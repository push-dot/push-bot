import { expect, test } from 'bun:test'
import { createAttachmentStage } from './attachments'

test('a staged material waits for its bot, once, and is dropped on clear', () => {
  const stage = createAttachmentStage()
  stage.stage('b1', { kind: 'file', id: 'f1', title: 'a' })
  stage.stage('b1', { kind: 'file', id: 'f1', title: 'a2' })
  stage.stage('b1', { kind: 'link', id: 'l1', title: 'b' })
  expect(stage.peek('b1').map((a) => a.title)).toEqual(['a2', 'b'])
  expect(stage.take('b1')).toHaveLength(2)
  expect(stage.peek('b1')).toEqual([])
  stage.stage('b2', { kind: 'file', id: 'f1', title: 'a' })
  stage.clear()
  expect(stage.peek('b2')).toEqual([])
})
