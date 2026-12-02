import type { Sources, Store } from '../../app.contract.d.ts'
import { createMaterialsApi, type MaterialsApi } from '../../data/api/materials'
import { attachmentStage as stage } from '../../data/attachments'
import { createMaterialsSources } from '../../data/materials-sources'
import { servicesFor } from '../../data/runtime'

const materials = createMaterialsSources(() => new Date())
let current: { services: ReturnType<typeof servicesFor>; api: MaterialsApi } | null = null

const apiOf = (store: Store) => {
  const services = servicesFor(store)
  if (current?.services !== services) {
    current = { services, api: createMaterialsApi(services.api) }
    services.sessions.onSignInOrOut(stage.clear)
  }
  return current.api
}

export const materialsSources = {
  materials: ([tab, q, pages, bot], store) => materials.materials(apiOf(store), tab, q, pages, bot),
  materialDetail: ([kind, id], store) => materials.materialDetail(apiOf(store), kind, id),
  removeMaterial: ([kind, id, title], store) => materials.removeMaterial(apiOf(store), kind, id, title),
  restoreMaterial: ([kind, id], store) => materials.restoreMaterial(apiOf(store), kind, id),
  addLink: ([url, kind], store) => materials.addLink(apiOf(store), url, kind),
  botChoices: (_args, store) => materials.botChoices(apiOf(store)),
  // The chat opens next and reads what is staged for its bot from data/attachments.ts.
  stageAttachment: ([botId, kind, id, title]) => (stage.stage(botId, { kind, id, title }), { ok: true, error: '' }),
} satisfies Partial<Sources>
