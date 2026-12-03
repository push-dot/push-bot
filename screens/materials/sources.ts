import type { Sources, Store } from '../../app.contract.d.ts'
import { filesSources } from '../../components/files/sources'
import { createDocsApi, type DocsApi } from '../../data/api/docs'
import { createMaterialsApi, type MaterialsApi } from '../../data/api/materials'
import { attachmentStage as stage } from '../../data/attachments'
import { createDocsSources } from '../../data/docs-sources'
import { createMaterialsFeed } from '../../data/materials-feed'
import { createMaterialsSources } from '../../data/materials-sources'
import { servicesFor } from '../../data/runtime'
import { titleInfo } from '../../domain/docs'
import { linkDraft } from '../../domain/materials'

const materials = createMaterialsSources(() => new Date())
const docs = createDocsSources()
let current: { services: ReturnType<typeof servicesFor>; api: MaterialsApi; docs: DocsApi; feed: ReturnType<typeof createMaterialsFeed> } | null = null

const stateOf = (store: Store) => {
  const services = servicesFor(store)
  if (current?.services !== services) {
    const api = createMaterialsApi(services.api)
    const feed = createMaterialsFeed(api, () => new Date())
    current = { services, api, docs: createDocsApi(services.api), feed }
    services.sessions.onSignInOrOut(() => {
      stage.clear()
      feed.clear()
    })
  }
  return current
}

const apiOf = (store: Store) => stateOf(store).api
const docsOf = (store: Store) => stateOf(store).docs
const feedOf = (store: Store) => stateOf(store).feed

// filesSources (saveFile, uploadFile) serves the chat and the me tab too; one feature spreads it, as chat does a2uiSources.
export const materialsSources = {
  ...filesSources,
  materials: ([tab, q, epoch], store) => feedOf(store).load(tab, q, epoch),
  moreMaterials: ([tab, q, epoch], store) => feedOf(store).more(tab, q, epoch),
  materialDetail: ([kind, id], store) => materials.materialDetail(apiOf(store), kind, id),
  removeMaterial: ([kind, id, title], store) => materials.removeMaterial(apiOf(store), kind, id, title),
  restoreMaterial: ([kind, id], store) => materials.restoreMaterial(apiOf(store), kind, id),
  addLink: ([url, kind], store) => materials.addLink(apiOf(store), url, kind),
  linkDraft: ([url, picked]) => linkDraft(url, picked),
  docView: ([kind, id, jobId], store) => docs.docView(docsOf(store), kind, id, jobId),
  docName: ([kind, id], store) => docs.docName(docsOf(store), kind, id),
  docPreview: ([kind, id], store) => docs.docPreview(docsOf(store), kind, id),
  setBaseDoc: ([id], store) => docs.setBaseDoc(docsOf(store), id, feedOf(store).clear),
  titleInfo: ([text]) => titleInfo(text),
  renameDoc: ([kind, id, next], store) => docs.renameDoc(docsOf(store), kind, id, next),
  duplicateDoc: ([id], store) => docs.duplicateDoc(docsOf(store), id),
  convertDoc: ([id], store) => docs.convertDoc(docsOf(store), id),
  botChoices: (_args, store) => materials.botChoices(apiOf(store)),
  // The chat opens next and reads what is staged for its bot from data/attachments.ts.
  stageAttachment: ([botId, kind, id, title]) => {
    stage.stage(botId, { kind, id, title })
    return { ok: true, error: '' }
  },
} satisfies Partial<Sources>
