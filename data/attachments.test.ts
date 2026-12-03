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

test('a picked file replaces the staged materials, and a material put after it drops the file', () => {
  const stage = createAttachmentStage()
  const file = { path: 'app:/tmp/picked/1.pdf', name: 'a.pdf', type: 'application/pdf', size: 3 }
  stage.stage('b1', { kind: 'link', id: 'l1', title: 'b' })
  stage.stage('b1', { kind: 'picked', id: file.path, title: 'a.pdf', file })
  expect(stage.peek('b1').map((a) => a.kind)).toEqual(['picked'])
  stage.stage('b1', { kind: 'posting', id: 'p1', title: 'c' })
  expect(stage.peek('b1').map((a) => a.kind)).toEqual(['posting'])
})

test('the stage keeps the newest 10 materials, as push-be refuses a message with more', () => {
  const stage = createAttachmentStage()
  for (let i = 1; i <= 11; i++) stage.stage('b1', { kind: 'link', id: `l${i}`, title: `${i}` })
  expect(stage.peek('b1').map((a) => a.id)).toEqual(['l2', 'l3', 'l4', 'l5', 'l6', 'l7', 'l8', 'l9', 'l10', 'l11'])
})
