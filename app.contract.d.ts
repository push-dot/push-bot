// @generated from Contract source signatures; do not edit.
// Static types do not replace runtime shape, identity, or grant checks.
//
// What app.ts writes, in brief (the declarations follow): `sources: TypeScriptSources` has one
// function per source, given its arguments as an array (then store, storage, native) and
// answering its shape, or a Promise of it.
//   a2uiPreviewAnswered: (args: [string, string, string[]]) => A2uiPatched
//   a2uiPreviewFrame: (args: []) => A2uiFrame
//   a2uiView: (args: [string, string, string, A2uiEdit[], boolean, boolean, string]) => A2uiView
//   access: (args: []) => Access
//   addLink: (args: [string, string]) => LinkReply
//   agreeTerms: (args: [boolean]) => AgreeReply
//   applications: (args: [number]) => ApplicationsView
//   botChoices: (args: []) => BotChoice[]
//   botNotifications: (args: []) => NotificationsData
//   botProfile: (args: [string]) => ProfileData
//   botSchedules: (args: [string]) => SchedulesData
//   botSearch: (args: [string]) => SearchData
//   bots: (args: []) => BotsData
//   chatAnswer: (args: [string, string, string, string[]]) => ChatView
//   chatAttach: (args: [string, string, string, string, number]) => Uploaded
//   chatBot: (args: [string]) => ChatHeader
//   chatCardEdit: (args: [string, string, A2uiEdit[]]) => ChatView
//   chatChips: (args: [string]) => Chips
//   chatClear: (args: [string]) => ChatView
//   chatConsent: (args: [string, number]) => ConsentState
//   chatFlush: (args: [string]) => ChatView
//   chatGrant: (args: [string]) => Done__shapes
//   chatMarked: (args: [string, string, string, number, number, number]) => MarkedView
//   chatMatches: (args: [string, string]) => Matches
//   chatMention: (args: [string, string, string, string]) => Mentioned
//   chatMentions: (args: [string]) => MentionView
//   chatOlder: (args: [string, number, number, string]) => OlderView
//   chatOpenReview: (args: [string, ReviewLine[]]) => Done__shapes
//   chatQuick: (args: [string, string]) => QuickView
//   chatQuickStart: (args: [string, string, string, string, string, boolean, string, string, string]) => Done__shapes
//   chatReview: (args: [string]) => ReviewPage
//   chatSend: (args: [string, string]) => ChatView
//   chatStaged: (args: [string, number]) => Staged
//   chatStop: (args: [string]) => ChatView
//   chatThread: (args: [string, number]) => ChatView
//   chatUnstage: (args: [string, string]) => Done__shapes
//   createBot: (args: [string, string]) => CreateReply
//   createSchedule: (args: [string, string, string, number, number]) => Reply
//   deleteBot: (args: [string]) => Reply
//   deleteSchedule: (args: [string, string]) => Reply
//   linkDraft: (args: [string, string]) => LinkDraft
//   markBotRead: (args: [string]) => Reply
//   materialDetail: (args: [string, string]) => MaterialDetailView
//   materials: (args: [string, string, number]) => MaterialsView
//   meBilling: (args: []) => MeBilling
//   meClearMemories: (args: []) => Reply__shapes
//   meCreateInvite: (args: []) => MeInviteReply
//   meDeleteAccount: (args: [string]) => Reply__shapes
//   meEditMemory: (args: [string, string]) => Reply__shapes
//   meHome: (args: []) => MeHomeData
//   meInvites: (args: []) => MeInvites
//   meLogout: (args: []) => Reply__shapes
//   meMemories: (args: []) => MeMemories
//   mePlans: (args: []) => MePlans
//   meProfile: (args: []) => MeProfile
//   meRemoveMemory: (args: [string]) => Reply__shapes
//   meSaveCareers: (args: [MeCareerDraft[]]) => Reply__shapes
//   meSaveProfile: (args: [string, string, string, string, string, string]) => Reply__shapes
//   meSendCode: (args: []) => Reply__shapes
//   meSetNotify: (args: [string, boolean]) => Reply__shapes
//   meSetTalk: (args: [string, string]) => Reply__shapes
//   meSettings: (args: []) => MeSettings
//   moreApplications: (args: [number]) => Done__home
//   moreMaterials: (args: [string, string, number]) => MoreDone
//   newSearch: (args: [string]) => NewSearchData
//   openLink: (args: [string]) => Opened
//   patchBot: (args: [string, number, string, string]) => Reply
//   profileChanges: (args: [string[]]) => ChangeView[]
//   readNotification: (args: [string]) => Reply
//   recheck: (args: []) => Done
//   removeMaterial: (args: [string, string, string]) => Reply__home
//   restoreMaterial: (args: [string, string]) => Reply__home
//   revokeSite: (args: [string, string]) => Reply
//   saveFile: (args: [string, string, string, boolean]) => SavedFile
//   sendCode: (args: [string]) => PhoneReply
//   setScheduleEnabled: (args: [string, string, boolean]) => Reply
//   signOut: (args: []) => Done
//   stageAttachment: (args: [string, string, string, string]) => StageReply
//   termsDocument: (args: [string]) => TermsText
//   undoProfileChange: (args: [string]) => ChangeView
//   uploadFile: (args: [string, string, string, string, number]) => Uploaded
//   verifyCode: (args: [string, string]) => PhoneReply
// The shapes. None is exported: name one by its source, `type A2uiPatched = Result<'a2uiPreviewAnswered'>`.
//   Opened = { path: string }
//   Access = { kind: "signedOut" | "waiting" | "admitted"; step: string; inviteFailed: boolean }
//   PhoneReply = { ok: boolean; kind: string; message: string; retryAfterSec: number }
//   AgreeReply = { ok: boolean; message: string }
//   Done = { ok: boolean }
//   TermsRow = { id: number; cells: string[] }
//   TermsBlock = { id: number; text: string; isTable: boolean; header: string[]; rows: TermsRow[] }
//   TermsText = { title: string; effective: string; blocks: TermsBlock[] }
//   BotRowView = { id: string; name: string; push: boolean; mascot: string; unreadDot: boolean; readMascot: string; readA11y: string; line: string; time: string; a11y: string; muted: boolean; revision: number; body: string; foldDark: string; foldLight: string }
//   SearchBotView = { row: BotRowView; line: string }
//   SearchMessageView = { botId: string; messageId: string; name: string; snippet: string; time: string; done: boolean; body: string; foldDark: string; foldLight: string; a11y: string }
//   SearchData = { loaded: boolean; failed: boolean; botTitle: string; messageTitle: string; bots: SearchBotView[]; messages: SearchMessageView[]; empty: boolean }
//   LimitRowView = { plan: string; value: string; current: boolean }
//   ExistingBot = { postingId: string; botId: string }
//   SwatchView = { name: string; body: string; foldDark: string; foldLight: string; a11y: string }
//   BotsData = { loaded: boolean; failed: boolean; hasPush: boolean; push: BotRowView; companies: BotRowView[]; pollMs: number; hasLimit: boolean; limitTitle: string; limitBody: string; limitRows: LimitRowView[]; limitFull: boolean; companyNames: string[]; existing: ExistingBot[]; swatches: SwatchView[] }
//   Reply = { ok: boolean; code: string; title: string; body: string }
//   NotificationRowView = { id: string; group: string; groupStart: boolean; title: string; body: string; time: string; unread: boolean; a11y: string; targetKind: string; targetId: string; path: string; appUrl: string; webUrl: string }
//   NotificationsData = { loaded: boolean; failed: boolean; unread: number; label: string; rows: NotificationRowView[] }
//   ProfileRowView = { id: string; label: string; value: string }
//   ProfileGroupView = { key: string; rows: ProfileRowView[] }
//   SiteView = { id: string; host: string; line: string }
//   ProfileData = { loaded: boolean; failed: boolean; id: string; name: string; sub: string; push: boolean; hasPosting: boolean; postingId: string; appUrl: string; webUrl: string; muted: boolean; revision: number; colorName: string; body: string; foldDark: string; foldLight: string; groups: ProfileGroupView[]; sites: SiteView[]; swatches: SwatchView[]; companies: string[] }
//   ScheduleView = { id: string; prompt: string; timing: string; error: string; enabled: boolean }
//   SchedulesData = { loaded: boolean; failed: boolean; rows: ScheduleView[] }
//   PostingRowView = { postingId: string; company: string; title: string; meta: string; line: string; host: string }
//   NewSearchData = { loaded: boolean; failed: boolean; isLink: boolean; linkStatus: string; link: PostingRowView; rows: PostingRowView[]; empty: boolean }
//   CreateReply = { ok: boolean; code: string; title: string; body: string; botId: string }
//   Part = { text: string; bold: boolean; route: string; mark: number }
//   Line = { parts: Part[] }
//   TableRow = { cells: Line[] }
//   Block = { kind: string; level: number; route: string; lines: Line[]; head: string[]; rows: TableRow[] }
//   SourceLink = { key: string; title: string; path: string }
//   A2uiLayout = { direction: string; justify: string; align: string; gap: number; scroll: boolean }
//   A2uiTextView = { text: string; style: string }
//   A2uiMedia = { url: string; description: string; fit: string; variant: string; poster: string; symbol: string }
//   A2uiEdit = { path: string; kind: string; value: string }
//   A2uiDiffLine = { sign: string; text: string }
//   A2uiEffect = { type: string; documentId: string; postingId: string; text: string; name: string; lines: A2uiDiffLine[] }
//   A2uiPress = { kind: string; optionId: string; optionIds: string[]; edits: A2uiEdit[]; effect: A2uiEffect }
//   A2uiButtonView = { variant: string; label: string; press: A2uiPress }
//   A2uiField = { label: string; value: string; placeholder: string; type: string; multiline: boolean; min: string; max: string; path: string }
//   A2uiCheck = { label: string; value: boolean; path: string }
//   A2uiPickerOption = { label: string; value: string; on: boolean; press: A2uiPress }
//   A2uiPicker = { label: string; multiple: boolean; chips: boolean; options: A2uiPickerOption[] }
//   A2uiSlider = { label: string; min: number; max: number; value: number; step: number; path: string }
//   A2uiOption = { id: string; label: string; desc: string; recommended: boolean; change: boolean; on: boolean; dim: boolean; primary: boolean; press: A2uiPress; changePress: A2uiPress }
//   A2uiQuestion = { id: string; title: string; detail: string; options: A2uiOption[] }
//   A2uiFooterButton = { label: string; enabled: boolean; press: A2uiPress }
//   A2uiChoice = { form: string; open: boolean; live: boolean; questions: A2uiQuestion[]; buttons: A2uiOption[]; secondary: A2uiFooterButton[]; submit: A2uiFooterButton[] }
//   A2uiTodoItem = { text: string; state: string; n: number }
//   A2uiDiffLineView = { sign: string; mark: string; text: string }
//   A2uiDiff = { caption: string; title: string; lines: A2uiDiffLineView[]; review: A2uiPress[] }
//   A2uiPlanRow = { tag: string; tone: string; label: string; note: string }
//   A2uiPlan = { caption: string; title: string; rows: A2uiPlanRow[]; keywords: string[] }
//   A2uiBar = { label: string; percent: number; number: string }
//   A2uiFit = { score: string; sentence: string; summary: string; locked: boolean; bars: A2uiBar[]; rounds: string[]; missing: string; upgrade: A2uiPress }
//   A2uiDocumentAction = { label: string; primary: boolean; press: A2uiPress }
//   A2uiDocument = { status: string; title: string; lines: string[]; name: string; meta: string; open: A2uiPress[]; share: A2uiPress[]; actions: A2uiDocumentAction[] }
//   A2uiJob = { company: string; title: string; meta: string; imageUrl: string; initial: string; bookmarked: boolean; press: A2uiPress }
//   A2uiUnsupported = { component: string; reason: string }
//   A2uiNode = { id: string; type: string; children: string[]; grow: boolean; layout: A2uiLayout[]; text: A2uiTextView[]; media: A2uiMedia[]; tabs: string[]; button: A2uiButtonView[]; field: A2uiField[]; check: A2uiCheck[]; picker: A2uiPicker[]; slider: A2uiSlider[]; choice: A2uiChoice[]; todo: A2uiTodoItem[]; diff: A2uiDiff[]; plan: A2uiPlan[]; fit: A2uiFit[]; document: A2uiDocument[]; job: A2uiJob[]; unsupported: A2uiUnsupported[] }
//   A2uiView = { ok: boolean; reason: string; surfaceId: string; kind: string; root: string; nodes: A2uiNode[] }
//   ChatRow = { id: string; kind: string; text: string; blocks: Block[]; sources: SourceLink[]; surfaceKind: string; url: string; marked: Line; live: boolean; card: A2uiView[]; undo: string }
//   ChatView = { rows: ChatRow[]; running: boolean; status: string; mascot: string; link: string; delayMs: number; refresh: boolean; answerable: string; newestResult: string; version: number; sending: boolean; flushable: boolean; stopError: string; elapsed: number; consent: boolean }
//   OlderView = { rows: ChatRow[]; hasMore: boolean; focusId: string }
//   ChatHeader = { name: string; kind: string; body: string; foldDark: string; foldLight: string; placeholder: string; clearTitle: string; deleteTitle: string; greeting: string }
//   Match = { messageId: string; turnId: string; at: string }
//   Matches = { total: number; items: Match[] }
//   StagedItem = { key: string; title: string }
//   Staged = { items: StagedItem[] }
//   Done__shapes = { ok: boolean }
//   ConsentState = { off: boolean }
//   MarkedView = { rows: ChatRow[] }
//   Chip = { key: string; label: string; icon: string; instant: boolean }
//   Chips = { items: Chip[] }
//   QsItem = { id: string; over: string; title: string; sub: string; meta: string; body: string; badge: string; solid: boolean; mark: string; color: string; seg: number; selected: boolean }
//   QsDoc = { id: string; name: string }
//   QuickView = { loaded: boolean; failed: boolean; key: string; title: string; description: string; layout: string; action: string; multi: boolean; listLabel: string; docLabel: string; custom: string; segments: string[]; empties: string[]; items: QsItem[]; docs: QsDoc[] }
//   MentionItem = { id: string; title: string; sub: string; mark: string; color: string }
//   MentionView = { open: boolean; empty: string; items: MentionItem[] }
//   Mentioned = { draft: string }
//   ReviewLine = { sign: string; text: string }
//   ReviewPart = { text: string; strong: boolean }
//   ReviewRow = { key: string; kind: string; sign: string; parts: ReviewPart[]; text: string; date: string; pull: boolean; label: string }
//   ReviewPage = { title: string; rows: ReviewRow[] }
//   ChangeView = { id: string; state: string; error: string }
//   A2uiFrame = { surfaceId: string; kind: string; messages: string; newestResult: string }
//   SavedFile = { ok: boolean; path: string; name: string; errorTitle: string; errorBody: string }
//   Uploaded = { ok: boolean; id: string; name: string; errorTitle: string; errorBody: string }
//   Reply__home = { ok: boolean; error: string }
//   MoreDone = { ok: boolean }
//   MaterialRow = { key: string; type: string; section: string; count: number; kind: string; id: string; title: string; sub: string; askTitle: string; done: string }
//   MaterialsView = { state: string; title: string; body: string; action: string; actionLabel: string; tab: string; q: string; appUrl: string; webUrl: string; hasMore: boolean; rows: MaterialRow[] }
//   Fact = { label: string; value: string }
//   MaterialDetailView = { found: boolean; kind: string; id: string; title: string; openLabel: string; openUrl: string; openAppUrl: string; facts: Fact[] }
//   LinkReply = { ok: boolean; error: string }
//   LinkDraft = { full: string; kind: string; valid: boolean }
//   BotChoice = { id: string; name: string; kind: string; color: string; body: string; foldDark: string; foldLight: string }
//   StageReply = { ok: boolean; error: string }
//   ApplicationItem = { id: string; postingId: string; initial: string; brand: string; title: string; meta: string; badge: string; solid: boolean; label: string; appUrl: string; webUrl: string }
//   ApplicationsView = { epoch: number; rows: ApplicationItem[]; total: number; hasMore: boolean; jobsAppUrl: string; jobsWebUrl: string }
//   Done__home = { ok: boolean }
//   MeOption = { key: string; label: string }
//   MeHomeData = { name: string; initial: string; role: string; tenure: string; plan: string; usage: string; toneKey: string; accessKey: string; toneOptions: MeOption[]; accessOptions: MeOption[]; memories: string }
//   Reply__shapes = { ok: boolean; error: string }
//   MeBotUsage = { name: string; percent: string }
//   MeBilling = { plan: string; hasUsage: boolean; percent: number; percentText: string; planLine: string; refill: string; bots: MeBotUsage[] }
//   MePlanCard = { key: string; price: string; badge: string; current: boolean; features: string[] }
//   MePlans = { header: string; cards: MePlanCard[] }
//   MeMemory = { id: string; text: string; ago: string }
//   MeMemories = { loaded: boolean; items: MeMemory[] }
//   MeCareer = { role: string; company: string; period: string }
//   MeCareerDraft = { company: string; role: string; start: string; end: string; current: boolean; description: string }
//   MeProfile = { loaded: boolean; name: string; initial: string; photo: boolean; headline: string; tenure: string; tenureYears: string; intro: string; skills: string[]; skillsText: string; careers: MeCareer[]; careerDrafts: MeCareerDraft[] }
//   MeInviteLink = { code: string; url: string; used: boolean }
//   MeInvites = { loaded: boolean; admitted: boolean; left: number; leftText: string; links: MeInviteLink[] }
//   MeInviteReply = { ok: boolean; error: string; url: string }
//   MeNotify = { key: string; label: string; sub: string; on: boolean }
//   MeSettings = { loaded: boolean; notifications: MeNotify[] }
//   A2uiPatched = { messages: string }

/** Storage capabilities supplied by the host. Import these types; there are
 * no ambient fs/sqlite globals and importing a type conveys no authority. */
export interface Storage {
  readonly fs: FileSystem;
  readonly sqlite: SQLite;
}

export interface FileSystem {
  readonly directories: {
    readonly data: "app:/data";
    readonly cache: "app:/cache";
    readonly temporary: "app:/tmp";
  };
  readFile(path: string): Promise<ArrayBuffer>;
  writeFile(path: string, data: ArrayBuffer | Uint8Array, options?: WriteOptions): Promise<void>;
  /** Atomic replacement visibility; not a power-loss durability guarantee. */
  atomicWriteFile(path: string, data: ArrayBuffer | Uint8Array, options?: WriteOptions): Promise<void>;
  appendFile(path: string, data: ArrayBuffer | Uint8Array, options?: WriteOptions): Promise<void>;
  readdir(path: string): Promise<string[]>;
  mkdir(path: string): Promise<void>;
  rm(path: string): Promise<void>;
  stat(path: string): Promise<FileStat>;
  rename(from: string, to: string): Promise<void>;
  copyFile(from: string, to: string): Promise<void>;
  realpath(path: string): Promise<string>;
  /** Exact patch 24 (exact2 LLP 1133.007 D6a): `stat` of a link itself. */
  lstat(path: string): Promise<FileStat>;
  /** A symbolic link's target. Needs `fs.read`. */
  readlink(path: string): Promise<string>;
  /** Resolves when this user may access the path as `mode` asks (0 exists,
   * 1 execute, 2 write, 4 read), counting ownership, ACLs and mounts. */
  access(path: string, mode: number): Promise<void>;
  /** Its permission bits; on Windows only the read-only bit. Needs `fs.write`. */
  chmod(path: string, mode: number): Promise<void>;
  /** A symbolic link at `path` to `target`, as Node's. Needs `fs.write` on `path`. */
  symlink(target: string, path: string): Promise<void>;
  /** A file's SHA-256, -384 or -512, lowercase hex, read in bounded memory. */
  digest(path: string, algorithm: "SHA-256" | "SHA-384" | "SHA-512"): Promise<string>;
  /** An exclusive advisory lock (POSIX `flock`), made if absent and left on
   * disk, waiting up to `timeout` ms: held until `unlock()`. Needs `fs.write`. */
  flock(path: string, options?: { timeout?: number }): Promise<{ unlock(): Promise<void> }>;
  /** Exact patch 9 (exact2 LLP 1069.002 A1), the app interface: decode the
   * image at `from`, scale it to fit `maxDimension` and encode a JPEG of at
   * most `maxBytes` at `to`, searching quality as Bluesky's composer does,
   * under `quality` when it is given (A1.12); with `quality` alone, one
   * encode at it; or, with `type: "image/png"` (A1.11), a PNG that keeps
   * alpha, shrunk by 0.8 up to four times until it fits. Orientation is
   * applied and no metadata is written. Needs `fs.read` on `from` and
   * `fs.write` on `to`, both `app:/` paths. Rejects with a
   * `TypeError` for a bad option, else with `code` `unsupported` (no codec
   * on this host), `undecodable`, `too-large` (over 64 MiB, 64 Mi pixels,
   * or more decoding memory than the host allows), `unfit` (nothing fits) or
   * `timeout` (20 s), or a filesystem code. With `rotate`, `flip` or `crop`
   * (exact2 LLP 1133.019 D15) the edit is made first, in `transformImage`'s
   * order, and the search runs on the edited picture; a crop that misses it
   * rejects with `code` `outside`. */
  compressImage(from: string, to: string, options: CompressImageOptions): Promise<CompressedImage>;
  /** Exact patch 9a (exact2 LLP 1133.019 D14), the app interface: decode
   * the image at `from` once, turn it upright, then `rotate` it about its
   * centre (degrees clockwise; a free angle takes the bounding box, clear
   * where the type keeps alpha and white otherwise), `flip` it in the
   * turned frame, `crop` it in that frame's pixels, size it as
   * `createImageBitmap` does, and encode it once at `to`. Unlike
   * `compressImage` it keeps what the camera made where the host can: the
   * source's colour space, an HDR gain map (JPEG and HEIC on Apple) and,
   * by `metadata`, its EXIF, TIFF, GPS, IPTC and XMP; the result says what
   * was written. A `to` with no extension gains the type's. Needs `fs.read`
   * on `from` and `fs.write` on `to`, both `app:/` paths. Rejects with a
   * `TypeError` for a bad option, else with `code` `unsupported` (a type
   * this host does not write), `undecodable`, `too-large`, `outside` (the
   * crop misses the picture) or `timeout`, or a filesystem code. */
  transformImage(from: string, to: string, options?: TransformImageOptions): Promise<TransformedImage>;
  /** Exact patch 14 (exact2 LLP 1069.010.000 D1), the app interface: this
   * answer depends on the `doc:/` path, and the host asks it again when the
   * file, a folder's own entries or, with `recursive`, its subtree change on
   * disk, by any process. Call it inside an answer; it carries no value, so
   * the answer reads again. Needs `fs.read` on the path. */
  watch(path: string, options?: WatchOptions): void;
  /** Exact patch 15 (exact2 LLP 1069.010.000 D5), the app interface: the
   * documents the host keeps for this app across launches, most recent
   * first, without reading them. `watch("doc:/")` asks the answer again when
   * the list changes. Needs the `doc.keep` grant; a host that keeps nothing
   * lists nothing. */
  recentDocuments(): Promise<KeptDocument[]>;
  /** Exact patch 15: the app's own removal of a kept document (a "Remove
   * from Recents" item). Rejects with `code` `ENOENT` for a path it does not
   * keep. Needs the `doc.keep` grant. */
  forgetDocument(path: string): Promise<void>;
}

export interface KeptDocument {
  /** Its `doc:/<n>/<name>`, valid in every launch while it is kept. */
  readonly path: string;
  /** Its name when chosen. */
  readonly name: string;
  readonly kind: "file" | "directory";
  /** What the choice granted: `read`, or `readwrite`. */
  readonly mode: "read" | "readwrite";
  /** When it was last chosen or opened, in milliseconds since 1970. */
  readonly opened: number;
}

export interface WatchOptions {
  /** The whole subtree, not only a folder's own entries. */
  readonly recursive?: boolean;
}

export interface WriteOptions {
  /** Exact patch 14 (exact2 LLP 1069.010.000 D2a): on a `doc:/` path, the
   * stat last read. The write is refused with `code` `ECHANGED`, writing
   * nothing, when the file's `modifiedMs` or `size` is no longer this. */
  readonly expect?: Pick<FileStat, "modifiedMs" | "size">;
}

/** A byte target, a quality or both (exact2 LLP 1069.002 A1.12). */
export type CompressImageOptions = CompressImageLimits &
  ({ readonly maxBytes: number } | { readonly quality: number });

export interface CompressImageLimits {
  /** An integer from 1 to 8192: the longer side's limit, in pixels. */
  readonly maxDimension: number;
  /** An integer from 1 to 67108864: the encoded file's limit. */
  readonly maxBytes?: number;
  /** From 0 to 1: the JPEG quality tried first at each size and never
   * exceeded; without `maxBytes`, the one encode's. A PNG ignores it. */
  readonly quality?: number;
  /** What to write; `"image/jpeg"` when absent. */
  readonly type?: "image/jpeg" | "image/png";
  /** Exact patch 9a (exact2 LLP 1133.019 D15): `transformImage`'s edit. */
  readonly rotate?: number;
  readonly flip?: "horizontal" | "vertical";
  readonly crop?: ImageCrop;
}

/** A rectangle in the turned picture's pixels, as a `DOMRect` names one.
 * It is clipped to the picture and its edges rounded. */
export interface ImageCrop {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface TransformImageOptions {
  /** Degrees clockwise, as CSS's `rotate` turns. */
  readonly rotate?: number;
  /** In the turned frame: `horizontal` mirrors what the person sees. */
  readonly flip?: "horizontal" | "vertical";
  readonly crop?: ImageCrop;
  /** `createImageBitmap`'s: one keeps the aspect, both set the size,
   * neither keeps the crop's. Integers from 1 to 16384. */
  readonly resizeWidth?: number;
  readonly resizeHeight?: number;
  /** `"high"` when absent. */
  readonly resizeQuality?: "pixelated" | "low" | "medium" | "high";
  /** The source's type when the host writes it, else `"image/jpeg"`. A
   * type the host does not write rejects with `code` `unsupported`. */
  readonly type?: string;
  /** From 0 to 1, for a lossy type; 0.9 when absent. */
  readonly quality?: number;
  /** What of the source's metadata to write: all of it, with the
   * orientation reset and the size rewritten (`"keep"`, when absent); the
   * capture's standard tags and the IPTC rights fields, with no GPS, maker
   * note or XMP (`"no-location"`); or none. */
  readonly metadata?: "keep" | "no-location" | "none";
}

export interface TransformedImage {
  /** `to`, with the type's extension where it had none. */
  readonly path: string;
  readonly type: string;
  readonly size: number;
  readonly width: number;
  readonly height: number;
  /** What was written, which a host that cannot keep something says. */
  readonly colorSpace: "srgb" | "display-p3" | "other";
  readonly hdr: boolean;
  readonly metadata: "keep" | "no-location" | "none";
}

export interface CompressedImage {
  readonly path: string;
  readonly type: "image/jpeg" | "image/png";
  readonly size: number;
  readonly width: number;
  readonly height: number;
}

export interface FileStat {
  readonly size: number;
  readonly isFile: boolean;
  readonly isDirectory: boolean;
  readonly modifiedMs: number;
  /** Exact patch 24: its permission bits, natively (the web's records have none). */
  readonly mode?: number;
  /** Exact patch 24: an `lstat` that met a symbolic link. */
  readonly isSymbolicLink?: boolean;
}

/** SQLite INTEGER results are bigint, including small integers. Number
 * inputs must be finite; integral numbers must be safely representable. */
export type SQLValue = null | bigint | number | string | Uint8Array;
export interface SQLRows {
  columns: string[];
  rows: SQLValue[][];
}
export interface SQLExecution {
  changes: number;
  lastInsertRowid: bigint;
}
export interface SQLCommand {
  sql: string;
  params?: SQLValue[];
}
export interface SQLTransactionOptions {
  foreignKeys?: "check";
}
export interface SQLite {
  open(path: string): Promise<Database>;
}
export interface Database {
  execute(sql: string, params?: SQLValue[]): Promise<SQLExecution>;
  /** Read-only queries; one SQL statement per call. */
  query(sql: string, params?: SQLValue[]): Promise<SQLRows>;
  prepare(sql: string): Promise<Statement>;
  /** One atomic batch, rolled back on failure; no callback transaction.
   * `foreignKeys: "check"` is for a migration that rebuilds a table other
   * rows reference: foreign keys are not enforced while the batch runs and
   * are checked once, before it commits. */
  transaction(commands: SQLCommand[], options?: SQLTransactionOptions): Promise<SQLExecution[]>;
  /** Idempotent; invalidates this database's prepared statements. */
  close(): Promise<void>;
}
export interface Statement {
  execute(params?: SQLValue[]): Promise<SQLExecution>;
  query(params?: SQLValue[]): Promise<SQLRows>;
  close(): Promise<void>;
}

type T0 = string;
type T1 = { "path": T0; };
type T2 = "signedOut" | "waiting" | "admitted";
type T3 = boolean;
type T4 = { "kind": T2; "step": T0; "inviteFailed": T3; };
type T5 = number;
type T6 = { "ok": T3; "kind": T0; "message": T0; "retryAfterSec": T5; };
type T7 = { "ok": T3; "message": T0; };
type T8 = { "ok": T3; };
type T9 = T0[];
type T10 = { "id": T5; "cells": T9; };
type T11 = T10[];
type T12 = { "id": T5; "text": T0; "isTable": T3; "header": T9; "rows": T11; };
type T13 = T12[];
type T14 = { "title": T0; "effective": T0; "blocks": T13; };
type T15 = { "id": T0; "name": T0; "push": T3; "mascot": T0; "unreadDot": T3; "readMascot": T0; "readA11y": T0; "line": T0; "time": T0; "a11y": T0; "muted": T3; "revision": T5; "body": T0; "foldDark": T0; "foldLight": T0; };
type T16 = { "row": T15; "line": T0; };
type T17 = { "botId": T0; "messageId": T0; "name": T0; "snippet": T0; "time": T0; "done": T3; "body": T0; "foldDark": T0; "foldLight": T0; "a11y": T0; };
type T18 = T16[];
type T19 = T17[];
type T20 = { "loaded": T3; "failed": T3; "botTitle": T0; "messageTitle": T0; "bots": T18; "messages": T19; "empty": T3; };
type T21 = { "prefersReducedMotion": T3; };
type T22 = { "prefersReducedMotion": T3; };
type T23 = { "plan": T0; "value": T0; "current": T3; };
type T24 = { "postingId": T0; "botId": T0; };
type T25 = { "name": T0; "body": T0; "foldDark": T0; "foldLight": T0; "a11y": T0; };
type T26 = T15[];
type T27 = T23[];
type T28 = T24[];
type T29 = T25[];
type T30 = { "loaded": T3; "failed": T3; "hasPush": T3; "push": T15; "companies": T26; "pollMs": T5; "hasLimit": T3; "limitTitle": T0; "limitBody": T0; "limitRows": T27; "limitFull": T3; "companyNames": T9; "existing": T28; "swatches": T29; };
type T31 = { "ok": T3; "code": T0; "title": T0; "body": T0; };
type T32 = { "id": T0; "group": T0; "groupStart": T3; "title": T0; "body": T0; "time": T0; "unread": T3; "a11y": T0; "targetKind": T0; "targetId": T0; "path": T0; "appUrl": T0; "webUrl": T0; };
type T33 = T32[];
type T34 = { "loaded": T3; "failed": T3; "unread": T5; "label": T0; "rows": T33; };
type T35 = { "id": T0; "label": T0; "value": T0; };
type T36 = T35[];
type T37 = { "key": T0; "rows": T36; };
type T38 = { "id": T0; "host": T0; "line": T0; };
type T39 = T37[];
type T40 = T38[];
type T41 = { "loaded": T3; "failed": T3; "id": T0; "name": T0; "sub": T0; "push": T3; "hasPosting": T3; "postingId": T0; "appUrl": T0; "webUrl": T0; "muted": T3; "revision": T5; "colorName": T0; "body": T0; "foldDark": T0; "foldLight": T0; "groups": T39; "sites": T40; "swatches": T29; "companies": T9; };
type T42 = { "id": T0; "prompt": T0; "timing": T0; "error": T0; "enabled": T3; };
type T43 = T42[];
type T44 = { "loaded": T3; "failed": T3; "rows": T43; };
type T45 = { "postingId": T0; "company": T0; "title": T0; "meta": T0; "line": T0; "host": T0; };
type T46 = T45[];
type T47 = { "loaded": T3; "failed": T3; "isLink": T3; "linkStatus": T0; "link": T45; "rows": T46; "empty": T3; };
type T48 = { "ok": T3; "code": T0; "title": T0; "body": T0; "botId": T0; };
type T49 = { "text": T0; "bold": T3; "route": T0; "mark": T5; };
type T50 = T49[];
type T51 = { "parts": T50; };
type T52 = T51[];
type T53 = { "cells": T52; };
type T54 = T53[];
type T55 = { "kind": T0; "level": T5; "route": T0; "lines": T52; "head": T9; "rows": T54; };
type T56 = { "key": T0; "title": T0; "path": T0; };
type T57 = T55[];
type T58 = T56[];
type T59 = { "direction": T0; "justify": T0; "align": T0; "gap": T5; "scroll": T3; };
type T60 = T59[];
type T61 = { "text": T0; "style": T0; };
type T62 = T61[];
type T63 = { "url": T0; "description": T0; "fit": T0; "variant": T0; "poster": T0; "symbol": T0; };
type T64 = T63[];
type T65 = { "path": T0; "kind": T0; "value": T0; };
type T66 = T65[];
type T67 = { "sign": T0; "text": T0; };
type T68 = T67[];
type T69 = { "type": T0; "documentId": T0; "postingId": T0; "text": T0; "name": T0; "lines": T68; };
type T70 = { "kind": T0; "optionId": T0; "optionIds": T9; "edits": T66; "effect": T69; };
type T71 = { "variant": T0; "label": T0; "press": T70; };
type T72 = T71[];
type T73 = { "label": T0; "value": T0; "placeholder": T0; "type": T0; "multiline": T3; "min": T0; "max": T0; "path": T0; };
type T74 = T73[];
type T75 = { "label": T0; "value": T3; "path": T0; };
type T76 = T75[];
type T77 = { "label": T0; "value": T0; "on": T3; "press": T70; };
type T78 = T77[];
type T79 = { "label": T0; "multiple": T3; "chips": T3; "options": T78; };
type T80 = T79[];
type T81 = { "label": T0; "min": T5; "max": T5; "value": T5; "step": T5; "path": T0; };
type T82 = T81[];
type T83 = { "id": T0; "label": T0; "desc": T0; "recommended": T3; "change": T3; "on": T3; "dim": T3; "primary": T3; "press": T70; "changePress": T70; };
type T84 = T83[];
type T85 = { "id": T0; "title": T0; "detail": T0; "options": T84; };
type T86 = T85[];
type T87 = { "label": T0; "enabled": T3; "press": T70; };
type T88 = T87[];
type T89 = { "form": T0; "open": T3; "live": T3; "questions": T86; "buttons": T84; "secondary": T88; "submit": T88; };
type T90 = T89[];
type T91 = { "text": T0; "state": T0; "n": T5; };
type T92 = T91[];
type T93 = { "sign": T0; "mark": T0; "text": T0; };
type T94 = T93[];
type T95 = T70[];
type T96 = { "caption": T0; "title": T0; "lines": T94; "review": T95; };
type T97 = T96[];
type T98 = { "tag": T0; "tone": T0; "label": T0; "note": T0; };
type T99 = T98[];
type T100 = { "caption": T0; "title": T0; "rows": T99; "keywords": T9; };
type T101 = T100[];
type T102 = { "label": T0; "percent": T5; "number": T0; };
type T103 = T102[];
type T104 = { "score": T0; "sentence": T0; "summary": T0; "locked": T3; "bars": T103; "rounds": T9; "missing": T0; "upgrade": T70; };
type T105 = T104[];
type T106 = { "label": T0; "primary": T3; "press": T70; };
type T107 = T106[];
type T108 = { "status": T0; "title": T0; "lines": T9; "name": T0; "meta": T0; "open": T95; "share": T95; "actions": T107; };
type T109 = T108[];
type T110 = { "company": T0; "title": T0; "meta": T0; "imageUrl": T0; "initial": T0; "bookmarked": T3; "press": T70; };
type T111 = T110[];
type T112 = { "component": T0; "reason": T0; };
type T113 = T112[];
type T114 = { "id": T0; "type": T0; "children": T9; "grow": T3; "layout": T60; "text": T62; "media": T64; "tabs": T9; "button": T72; "field": T74; "check": T76; "picker": T80; "slider": T82; "choice": T90; "todo": T92; "diff": T97; "plan": T101; "fit": T105; "document": T109; "job": T111; "unsupported": T113; };
type T115 = T114[];
type T116 = { "ok": T3; "reason": T0; "surfaceId": T0; "kind": T0; "root": T0; "nodes": T115; };
type T117 = T116[];
type T118 = { "id": T0; "kind": T0; "text": T0; "blocks": T57; "sources": T58; "surfaceKind": T0; "url": T0; "marked": T51; "live": T3; "card": T117; "undo": T0; };
type T119 = T118[];
type T120 = { "rows": T119; "running": T3; "status": T0; "mascot": T0; "link": T0; "delayMs": T5; "refresh": T3; "answerable": T0; "newestResult": T0; "version": T5; "sending": T3; "flushable": T3; "stopError": T0; "elapsed": T5; "consent": T3; };
type T121 = { "rows": T119; "hasMore": T3; "focusId": T0; };
type T122 = { "name": T0; "kind": T0; "body": T0; "foldDark": T0; "foldLight": T0; "placeholder": T0; "clearTitle": T0; "deleteTitle": T0; "greeting": T0; };
type T123 = { "messageId": T0; "turnId": T0; "at": T0; };
type T124 = T123[];
type T125 = { "total": T5; "items": T124; };
type T126 = { "key": T0; "title": T0; };
type T127 = T126[];
type T128 = { "items": T127; };
type T129 = { "ok": T3; };
type T130 = { "off": T3; };
type T131 = { "rows": T119; };
type T132 = { "key": T0; "label": T0; "icon": T0; "instant": T3; };
type T133 = T132[];
type T134 = { "items": T133; };
type T135 = { "id": T0; "over": T0; "title": T0; "sub": T0; "meta": T0; "body": T0; "badge": T0; "solid": T3; "mark": T0; "color": T0; "seg": T5; "selected": T3; };
type T136 = { "id": T0; "name": T0; };
type T137 = T135[];
type T138 = T136[];
type T139 = { "loaded": T3; "failed": T3; "key": T0; "title": T0; "description": T0; "layout": T0; "action": T0; "multi": T3; "listLabel": T0; "docLabel": T0; "custom": T0; "segments": T9; "empties": T9; "items": T137; "docs": T138; };
type T140 = { "id": T0; "title": T0; "sub": T0; "mark": T0; "color": T0; };
type T141 = T140[];
type T142 = { "open": T3; "empty": T0; "items": T141; };
type T143 = { "draft": T0; };
type T144 = { "sign": T0; "text": T0; };
type T145 = { "text": T0; "strong": T3; };
type T146 = T145[];
type T147 = { "key": T0; "kind": T0; "sign": T0; "parts": T146; "text": T0; "date": T0; "pull": T3; "label": T0; };
type T148 = T147[];
type T149 = { "title": T0; "rows": T148; };
type T150 = { "id": T0; "state": T0; "error": T0; };
type T151 = { "surfaceId": T0; "kind": T0; "messages": T0; "newestResult": T0; };
type T152 = { "prefersReducedMotion": T3; };
type T153 = { "ok": T3; "path": T0; "name": T0; "errorTitle": T0; "errorBody": T0; };
type T154 = { "ok": T3; "id": T0; "name": T0; "errorTitle": T0; "errorBody": T0; };
type T155 = { "ok": T3; "error": T0; };
type T156 = { "ok": T3; };
type T157 = { "key": T0; "type": T0; "section": T0; "count": T5; "kind": T0; "id": T0; "title": T0; "sub": T0; "askTitle": T0; "done": T0; };
type T158 = T157[];
type T159 = { "state": T0; "title": T0; "body": T0; "action": T0; "actionLabel": T0; "tab": T0; "q": T0; "appUrl": T0; "webUrl": T0; "hasMore": T3; "rows": T158; };
type T160 = { "label": T0; "value": T0; };
type T161 = T160[];
type T162 = { "found": T3; "kind": T0; "id": T0; "title": T0; "openLabel": T0; "openUrl": T0; "openAppUrl": T0; "facts": T161; };
type T163 = { "ok": T3; "error": T0; };
type T164 = { "full": T0; "kind": T0; "valid": T3; };
type T165 = { "id": T0; "name": T0; "kind": T0; "color": T0; "body": T0; "foldDark": T0; "foldLight": T0; };
type T166 = { "ok": T3; "error": T0; };
type T167 = { "id": T0; "postingId": T0; "initial": T0; "brand": T0; "title": T0; "meta": T0; "badge": T0; "solid": T3; "label": T0; "appUrl": T0; "webUrl": T0; };
type T168 = T167[];
type T169 = { "epoch": T5; "rows": T168; "total": T5; "hasMore": T3; "jobsAppUrl": T0; "jobsWebUrl": T0; };
type T170 = { "ok": T3; };
type T171 = { "key": T0; "label": T0; };
type T172 = T171[];
type T173 = { "name": T0; "initial": T0; "role": T0; "tenure": T0; "plan": T0; "usage": T0; "toneKey": T0; "accessKey": T0; "toneOptions": T172; "accessOptions": T172; "memories": T0; };
type T174 = { "ok": T3; "error": T0; };
type T175 = { "name": T0; "percent": T0; };
type T176 = T175[];
type T177 = { "plan": T0; "hasUsage": T3; "percent": T5; "percentText": T0; "planLine": T0; "refill": T0; "bots": T176; };
type T178 = { "key": T0; "price": T0; "badge": T0; "current": T3; "features": T9; };
type T179 = T178[];
type T180 = { "header": T0; "cards": T179; };
type T181 = { "id": T0; "text": T0; "ago": T0; };
type T182 = T181[];
type T183 = { "loaded": T3; "items": T182; };
type T184 = { "role": T0; "company": T0; "period": T0; };
type T185 = { "company": T0; "role": T0; "start": T0; "end": T0; "current": T3; "description": T0; };
type T186 = T184[];
type T187 = T185[];
type T188 = { "loaded": T3; "name": T0; "initial": T0; "photo": T3; "headline": T0; "tenure": T0; "tenureYears": T0; "intro": T0; "skills": T9; "skillsText": T0; "careers": T186; "careerDrafts": T187; };
type T189 = { "code": T0; "url": T0; "used": T3; };
type T190 = T189[];
type T191 = { "loaded": T3; "admitted": T3; "left": T5; "leftText": T0; "links": T190; };
type T192 = { "ok": T3; "error": T0; "url": T0; };
type T193 = { "key": T0; "label": T0; "sub": T0; "on": T3; };
type T194 = T193[];
type T195 = { "loaded": T3; "notifications": T194; };
type T196 = { "messages": T0; };
type T197 = { "botId": T0; "qs": T0; "kind": T0; "id": T0; "section": T0; "code": T0; };
type T198 = { "id": T5; "name": T0; "url": T0; "tab": T0; "params": T197; "fragment": T0; };
type T199 = T198[];
type T200 = { "name": T0; "stack": T199; };
type T201 = T200[];
type T202 = { "tab": T0; "tabs": T201; "next": T5; };
type T203 = T150[];
type T204 = T165[];
type T205 = T144[];
type T206 = T1 | null;
type T207 = T120 | null;
type T208 = T31 | null;
type T209 = T129 | null;
type T210 = T143 | null;
type T211 = T154 | null;
type T212 = T153 | null;
type T213 = T150 | null;
type T214 = T48 | null;
type T215 = T156 | null;
type T216 = T155 | null;
type T217 = T163 | null;
type T218 = T166 | null;
type T219 = T170 | null;
type T220 = T174 | null;
type T221 = T192 | null;
type T222 = T8 | null;
type T223 = T6 | null;
type T224 = T7 | null;
type T225 = T0 | null;
type T226 = { "scrollLeft": T5; "scrollTop": T5; "scrollWidth": T5; "scrollHeight": T5; "clientWidth": T5; "clientHeight": T5; "firstVisibleKey": T225; "firstVisibleOffset": T5; "scrollZoom": T5; };
type T227 = T5 | null;
type T228 = { "path": T0; "name": T0; "type": T0; "size": T5; "width": T227; "height": T227; "duration": T227; };
type T229 = T228[];
type T230 = T25 | null;
export type AccessKind = "signedOut" | "waiting" | "admitted";

/** Sources called by compiled mutation sends. */
export type MutationSource = "addLink" | "agreeTerms" | "chatAnswer" | "chatAttach" | "chatCardEdit" | "chatClear" | "chatFlush" | "chatGrant" | "chatMention" | "chatOpenReview" | "chatQuickStart" | "chatSend" | "chatStop" | "chatUnstage" | "createBot" | "createSchedule" | "deleteBot" | "deleteSchedule" | "markBotRead" | "meClearMemories" | "meCreateInvite" | "meDeleteAccount" | "meEditMemory" | "meLogout" | "meRemoveMemory" | "meSaveCareers" | "meSaveProfile" | "meSendCode" | "meSetNotify" | "meSetTalk" | "moreApplications" | "moreMaterials" | "openLink" | "patchBot" | "readNotification" | "recheck" | "removeMaterial" | "restoreMaterial" | "revokeSite" | "saveFile" | "sendCode" | "setScheduleEnabled" | "signOut" | "stageAttachment" | "undoProfileChange" | "uploadFile" | "verifyCode";

export interface SourceMap {
  "a2uiPreviewAnswered": { args: [T0, T0, T9]; result: T196 };
  "a2uiPreviewFrame": { args: []; result: T151 };
  "a2uiView": { args: [T0, T0, T0, T66, T3, T3, T0]; result: T116 };
  "access": { args: []; result: T4 };
  "addLink": { args: [T0, T0]; result: T163 };
  "agreeTerms": { args: [T3]; result: T7 };
  "applications": { args: [T5]; result: T169 };
  "botChoices": { args: []; result: T204 };
  "botNotifications": { args: []; result: T34 };
  "botProfile": { args: [T0]; result: T41 };
  "botSchedules": { args: [T0]; result: T44 };
  "botSearch": { args: [T0]; result: T20 };
  "bots": { args: []; result: T30 };
  "chatAnswer": { args: [T0, T0, T0, T9]; result: T120 };
  "chatAttach": { args: [T0, T0, T0, T0, T5]; result: T154 };
  "chatBot": { args: [T0]; result: T122 };
  "chatCardEdit": { args: [T0, T0, T66]; result: T120 };
  "chatChips": { args: [T0]; result: T134 };
  "chatClear": { args: [T0]; result: T120 };
  "chatConsent": { args: [T0, T5]; result: T130 };
  "chatFlush": { args: [T0]; result: T120 };
  "chatGrant": { args: [T0]; result: T129 };
  "chatMarked": { args: [T0, T0, T0, T5, T5, T5]; result: T131 };
  "chatMatches": { args: [T0, T0]; result: T125 };
  "chatMention": { args: [T0, T0, T0, T0]; result: T143 };
  "chatMentions": { args: [T0]; result: T142 };
  "chatOlder": { args: [T0, T5, T5, T0]; result: T121 };
  "chatOpenReview": { args: [T0, T205]; result: T129 };
  "chatQuick": { args: [T0, T0]; result: T139 };
  "chatQuickStart": { args: [T0, T0, T0, T0, T0, T3, T0, T0, T0]; result: T129 };
  "chatReview": { args: [T0]; result: T149 };
  "chatSend": { args: [T0, T0]; result: T120 };
  "chatStaged": { args: [T0, T5]; result: T128 };
  "chatStop": { args: [T0]; result: T120 };
  "chatThread": { args: [T0, T5]; result: T120 };
  "chatUnstage": { args: [T0, T0]; result: T129 };
  "createBot": { args: [T0, T0]; result: T48 };
  "createSchedule": { args: [T0, T0, T0, T5, T5]; result: T31 };
  "deleteBot": { args: [T0]; result: T31 };
  "deleteSchedule": { args: [T0, T0]; result: T31 };
  "linkDraft": { args: [T0, T0]; result: T164 };
  "markBotRead": { args: [T0]; result: T31 };
  "materialDetail": { args: [T0, T0]; result: T162 };
  "materials": { args: [T0, T0, T5]; result: T159 };
  "meBilling": { args: []; result: T177 };
  "meClearMemories": { args: []; result: T174 };
  "meCreateInvite": { args: []; result: T192 };
  "meDeleteAccount": { args: [T0]; result: T174 };
  "meEditMemory": { args: [T0, T0]; result: T174 };
  "meHome": { args: []; result: T173 };
  "meInvites": { args: []; result: T191 };
  "meLogout": { args: []; result: T174 };
  "meMemories": { args: []; result: T183 };
  "mePlans": { args: []; result: T180 };
  "meProfile": { args: []; result: T188 };
  "meRemoveMemory": { args: [T0]; result: T174 };
  "meSaveCareers": { args: [T187]; result: T174 };
  "meSaveProfile": { args: [T0, T0, T0, T0, T0, T0]; result: T174 };
  "meSendCode": { args: []; result: T174 };
  "meSetNotify": { args: [T0, T3]; result: T174 };
  "meSetTalk": { args: [T0, T0]; result: T174 };
  "meSettings": { args: []; result: T195 };
  "moreApplications": { args: [T5]; result: T170 };
  "moreMaterials": { args: [T0, T0, T5]; result: T156 };
  "newSearch": { args: [T0]; result: T47 };
  "openLink": { args: [T0]; result: T1 };
  "patchBot": { args: [T0, T5, T0, T0]; result: T31 };
  "profileChanges": { args: [T9]; result: T203 };
  "readNotification": { args: [T0]; result: T31 };
  "recheck": { args: []; result: T8 };
  "removeMaterial": { args: [T0, T0, T0]; result: T155 };
  "restoreMaterial": { args: [T0, T0]; result: T155 };
  "revokeSite": { args: [T0, T0]; result: T31 };
  "saveFile": { args: [T0, T0, T0, T3]; result: T153 };
  "sendCode": { args: [T0]; result: T6 };
  "setScheduleEnabled": { args: [T0, T0, T3]; result: T31 };
  "signOut": { args: []; result: T8 };
  "stageAttachment": { args: [T0, T0, T0, T0]; result: T166 };
  "termsDocument": { args: [T0]; result: T14 };
  "undoProfileChange": { args: [T0]; result: T150 };
  "uploadFile": { args: [T0, T0, T0, T0, T5]; result: T154 };
  "verifyCode": { args: [T0, T0]; result: T6 };
}

export type Source = keyof SourceMap;
export type Args<S extends Source> = SourceMap[S]['args'];
/** A generated backend operation's arguments (distinct from this app's source tuple). */
export type ArgsOf<O> = O extends { readonly __args?: infer A } ? A : never;
/** A source's answer. A shape has no exported name: name one by its source,
* `type Recipe = Result<'recipe'>` (a list's element: `Result<'recipes'>[number]`). */
export type Result<S extends Source> = SourceMap[S]['result'];
export interface Store {
/** The value kept under `name`; throws `InvalidAccessError` for a locked presence secret, read with `unlock` (LLP 1133.010). */
get(name: string): string | null;
/** Throws `NotSupportedError` when the name would be kept locked and this device keeps no locked secret. */
set(name: string, value: string): void;
forget(name: string): void;
/** A value is kept under `name`, locked or not. */
has(name: string): boolean;
/** `name` is kept under its presence policy, or awaits the move to it. */
locked(name: string): boolean;
/** The value: after the person's check when `name` is locked, at once when not; `null` when nothing is kept. Rejects with `code` `USER_CANCEL`, `AUTHENTICATION_FAILED`, `LOCKOUT`, `NOT_AVAILABLE`, `PERMISSION_DENIED` or `NotSupportedError`. */
unlock(name: string, options?: { reason?: string }): Promise<string | null>;
/** Lock an `optional` presence name for good; rejects `NotSupportedError` where no locked secret can be kept. */
protect(name: string): Promise<void>;
/** After the person's check, unlock an `optional` presence name for good. */
unprotect(name: string, options?: { reason?: string }): Promise<void>;
/** Keep a P-256 pair under the `secret.keep <name>` grant (LLP 1069.005 D1b). */
keepKey(name: string, pair: CryptoKeyPair): Promise<void>;
/** The pair kept under `name`, its private key non-extractable. */
key(name: string): Promise<CryptoKeyPair | null>;
}
declare global {
/** The runtime host, read inside an answer; also `web` in a web worker. No grant. Answers that read it are not baked. */
function exactHost(): 'web' | 'native';
/** An opaque identity for the current OS process (natively) or browser document load (on the web), read inside an answer. Constant across in-place runtime replacements, reloads, and OOM retirements; fresh after a relaunch. No grant. Answers that read it are not baked. */
function exactProcess(): { readonly id: string };
/** Sign in through the system browser (LLP 1069.006): the callback URL, or a rejection whose `status` is 499 cancelled, 403, 409, 428, 501 or 502. `message` is the sentence a loopback callback's page shows in place of "You can close this tab." (LLP 1133.005 D9). */
function openAuthSession(url: string, options: { callback: string; state: string; /** An RP-initiated logout return has neither code nor error and may omit state. */ logout?: boolean; ephemeral?: boolean; message?: string }): Promise<string>;
/** This carrier's auth callback, known before PAR (LLP 1069.006 D2). */
function authCallback(): string;
/** Acknowledge a durable inbox share (LLP 1133.024 D3) once its data has been durably saved or dismissed: retires the share on disk and lets the next queued share deliver. Rejects with `TypeError` (400), `NotFoundError` (404), `InvalidStateError` (409), `NotSupportedError` (501), or `OperationError` (502), each carrying `.status`. */
function acknowledgeShare(id: string): Promise<void>;
/** The kept bitmap of the one mounted 2D canvas of `surface`, what its host has drawn, written as an sRGB image at device pixels to the `app:/` file `path` under `fs.write` (LLP 1056 D9). `type` and `quality` are `toBlob`'s: a straight-alpha PNG by default, `image/jpeg` on every host (over opaque black, `quality` 0 to 1, 0.92 by default), another type where the host's system encoder writes it, else a PNG; `type` in the answer is the one written. Rejects with a DOMException: `NotFoundError` (none mounted), `InvalidStateError` (several, or its size refused), `IndexSizeError` (no bitmap), `QuotaExceededError` (over 8192² px), `NotSupportedError` (`display-p3` or `float16`, or a host that cannot), `NotAllowedError` (the path), `EncodingError`. */
function captureCanvas(surface: string, path: string, type?: string, quality?: number): Promise<{ readonly path: string; readonly width: number; readonly height: number; readonly scale: number; readonly type: string }>;
}
export interface NativeModule { readonly available: boolean; call(request: Record<string, unknown>): Record<string, unknown>; later(request: Record<string, unknown>): Promise<Record<string, unknown>>; watch(topic: string): void }
/** A resource-owned WebSocket, for TypeScript on the web JS target and native hosts (LLP 1016.000 D7). Methods are synchronous-mutation-only; refresh or disposal invalidates it. */
export interface StreamSocket { readonly readyState: number; readonly bufferedAmount: number; send(data: string | ArrayBuffer | ArrayBufferView): void; close(code?: number, reason?: string): void }
/** A local listener's connection (LLP 1133.005 D1): `send` writes a line and a `\n` (a line with a `\n` throws `SyntaxError`); `end()` closes it once what was sent is written. `readyState` is 1 while open, 3 after its `end`. The same rules as `StreamSocket`'s, by connection: its listener's mapper sends on the connection it is handed. */
export interface ListenConnection { readonly readyState: number; send(line: string): void; end(): void }
/** A local listener's event: `listening` (`address`, `port`: 0 for `unix:`), then each `connection`, `message` (one line, without its terminator) and `end` (`reason` `peer`, `app`, `timeout` or `overflow`), by connection `id`; `error` ends it (`kind` `Refused`, `AddressInUse`, `Unsupported` or `Network`). */
export type ListenEvent = { readonly type: "listening"; readonly address: string; readonly port: number } | { readonly type: "connection"; readonly id: number } | { readonly type: "message"; readonly id: number; readonly data: string } | { readonly type: "end"; readonly id: number; readonly reason: "peer" | "app" | "timeout" | "overflow" } | { readonly type: "error"; readonly kind: string; readonly message: string };
declare global {
/** A local listener (LLP 1133.005), a resource's answer as `fetch(url, {exactStream})` is: listening while the resource holds it, on `unix:<absolute path>` under a `net.listen` grant. Defined on desktop hosts only: test `"exactListen" in globalThis`. A mutation that calls it throws `InvalidStateError`. */
function exactListen<T>(address: string, options: { exactStream: (event: ListenEvent, connection?: ListenConnection) => T; /** Newest wins: take the address over from a live listener. */ takeover?: boolean; /** ms, 1 to 600000: a connection whose first line has not arrived ends `timeout`. */ firstLineTimeout?: number; /** 1 to 1048576, 65536 by default. */ maxLineBytes?: number; /** 1 to 64, 16 by default. */ maxConnections?: number }): Promise<T>;
}
export interface StreamEvent { readonly type: string; readonly data: string | ArrayBuffer; readonly lastEventId: string; readonly coalesced: number; readonly protocol?: string; readonly kind?: string; readonly message?: string; readonly status?: number; /** Immutable response headers on an HTTP stream's `open` event (`exactStreamOpen: true`) and on terminal `kind: "Response"` error events (LLP 1016.000 D12). */ readonly headers?: Headers; readonly code?: number; readonly reason?: string; readonly wasClean?: boolean; /** An upload's `progress`: the body's bytes sent so far, of `total`. */ readonly loaded?: number; readonly total?: number; readonly lengthComputable?: boolean }
declare global {
interface RequestInit { /** Checked on every host; the request is made as written. No host holds its reply yet. */ exactPrefetch?: boolean; /** Take this preload when method and URL agree; a name matching ^[a-z][a-z0-9-]*$. Accepted and ignored on the web. */ exactPreload?: string; exactProtocols?: string[]; cache?: "default" | "no-store" | "reload" | "no-cache" | "force-cache" | "only-if-cached"; exactStream?: (event: StreamEvent, socket?: StreamSocket) => unknown; /** With `exactStream` on an HTTP(S) event or byte stream (not a WebSocket, upload or long poll): deliver one standalone `open` event with `status` and immutable `headers` when the 2xx response opens, before any event or byte chunk (LLP 1016.000 D12). Does not reset `exactIdleTimeout`. */ exactStreamOpen?: boolean; exactIndependentHttp?: { maxResponseBytes: number }; /** A deadline for the whole exchange, 1 to 3600000 ms: the request is cancelled and the fetch rejects with a FetchError whose `kind` is "Timeout". Not with `exactStream`, but for an upload (`exactUploadProgress`). */ exactTimeout?: number; /** With `exactStream` on a WebSocket, event or byte stream (not an upload or a long poll): the stream ends when nothing has arrived for this long, 1 to 3600000 ms of real time, a socket's opening and each message counting, or any bytes of an HTTP stream's body; the mapper gets one `error` event whose `kind` is "Timeout". Reopening is the app's: refresh the resource. */ exactIdleTimeout?: number; /** The body is this app file (`app:/…`), streamed from disk by the host when it sends the request, under `fs.read`, with no size bound (on the web a file the app wrote is read whole, at most 64 MiB); its bytes never enter JavaScript. Not with `body`, nor on a GET or HEAD; no Content-Type is added. */ exactBodyFrom?: string; /** A 2xx reply's body is written to this app file (`app:/…`) by the host as it arrives, under `fs.write`, at most `exactIndependentHttp.maxResponseBytes` or 1 GiB; its bytes never enter JavaScript. The file appears whole or not at all, and the response's `exactBodyTo` names the bytes written. A reply that is not 2xx leaves the file untouched and is read as usual. Not with `exactStream`, nor on a HEAD. */ exactBodyTo?: string; /** The server may hold the reply until something changes (a long poll): no clock waits on it (a jump, `clock settle`, `clock data`), and each reply that leaves it out names it. Its answer must be safe to supersede. Not with `exactStream`. */ exactHeld?: boolean; /** With `exactStream`, an upload: as its body (`body` or `exactBodyFrom`) goes out the mapper gets `progress` events (`loaded` of `total` bytes sent), then `load` with the reply's `status` and `data`, whatever the status, which ends it. It is in flight until that reply, for `pending` and every clock. Not on a GET or HEAD, a WebSocket or a long poll; it follows its redirects. */ exactUploadProgress?: boolean; /** With `exactStream`, a long poll: the host asks again and again, one GET at a time, each JSON reply an event whose `lastEventId` is its cursor (the reply's field `from`, `a` or `a.b`), asked with next in the query parameter `cursor`; a heartbeat (204, 304, an empty body, or by default the same cursor) is asked again with no event; the network, 408, 429, 502, 503 or 504 after `Retry-After` or a backoff of 1 s doubling to 30 s. */ exactLongPoll?: { cursor: string; from: string; sameCursor?: "heartbeat" | "event" } }
/** `{path, bytes}` when `exactBodyTo` wrote the body to its file (its `text()` and `arrayBuffer()` are then empty); absent or `null` otherwise. */
interface Response { readonly exactBodyTo?: { readonly path: string; readonly bytes: number } | null }
/** An answer that keeps coming: `exactStream` maps each event, and the end, to the answer. */
function fetch<T>(input: string | URL, init: RequestInit & { exactStream: (event: StreamEvent, socket?: StreamSocket) => T }): Promise<T>;
}
export type Sources = { [S in Source]: (args: Args<S>, store: Store, storage: Storage, native?: NativeModule | null) => Result<S> | Promise<Result<S>> };
export type Answer = <S extends Source>(source: S, args: Args<S>, store: Store, storage: Storage, native?: NativeModule | null) => Result<S> | Promise<Result<S>>;
/** A send shown over a resource it `refreshes`, in send order: `reply` once its reply has landed. `answered`: it landed and this answer was asked after it, so the answer should include it; call `keep()` to go on showing it when the answer does not include it yet. */
export type Write = { [S in Source]: { readonly id: number; readonly mutation: string; readonly source: S; readonly args: Args<S>; readonly reply?: Result<S>; readonly answered: boolean; keep(): void } }[Source];
/** What a resource shows while writes affect it: its answer with them laid over it. Synchronous, with no effects; `undefined` shows the answer and stops showing every answered write. */
export type Overlay = <S extends Source>(source: S, args: Args<S>, answer: Result<S>, writes: readonly Write[]) => Result<S> | undefined;

/** Sources this build delegates to TypeScript (LLP 1027 D8). */
export type TypeScriptSource = Source;
export type TypeScriptSources = Pick<Sources, TypeScriptSource>;
export type TypeScriptAnswer = <S extends TypeScriptSource>(source: S, args: Args<S>, store: Store, storage: Storage, native?: NativeModule | null) => Result<S> | Promise<Result<S>>;
/** A colour token of the app's design, by its name (LLP 1121 D12). */
export type ColorToken = "AccentColor" | "push.bg" | "push.bg2" | "push.card" | "push.fill" | "push.fill2" | "push.line" | "push.t1" | "push.t2" | "push.t3" | "push.t4" | "push.ac" | "push.acSoft" | "push.acText" | "push.green" | "push.greenSoft" | "push.red" | "push.redSoft" | "push.orange" | "push.orangeSoft" | "push.scrim" | "push.glass" | "push.sheet" | "push.acPress" | "push.redFill" | "push.orangeFill" | "push.paper" | "push.deco" | "push.headerGlass" | "push.bookmarkGlass" | "push.ctl" | "push.toastBg" | "push.toastText" | "push.onFill" | "push.notifStage" | "push.notifOffer" | "push.notifComment" | "push.notifDeadline" | "push.notifAi" | "push.verified" | "push.verifiedSoft" | "push.iosSystemFill" | "push.iosSheetFill" | "push.bubbleFill" | "push.bubbleChipFill" | "push.iosSeparator" | "push.iosMaterial" | "push.iosSheetButtonFill" | "push.scrimPill" | "push.tile.navy" | "push.tile.indigo" | "push.tile.indigoDeep" | "push.tile.blue" | "push.tile.blueDeep" | "push.tile.sky" | "push.tile.cyan" | "push.tile.green" | "push.tile.greenDeep" | "push.tile.amber" | "push.tile.orange" | "push.tile.violet" | "push.tile.grape" | "push.tile.pink" | "push.tile.rose" | "push.tile.slate" | "push.tile.github" | "push.glow.ac" | "push.glow.orange" | "push.glow.green" | "push.photo.ink" | "push.photo.button" | "push.photo.shade" | "push.toast.androidAction" | "push.shadow.pop.c0" | "push.shadow.glass.c0" | "push.shadow.glass.c1" | "push.shadow.glass.c2" | "push.shadow.toast.c0" | "push.shadow.toast.c1";
/** A length token of the app's design, by its name (LLP 1121 D12). */
export type LengthToken = "push.sp1" | "push.sp2" | "push.sp3" | "push.sp4" | "push.sp5" | "push.sp6";
/** A `box-shadow` token of the app's design, by its name (LLP 1121 D12). */
export type BoxShadowToken = "push.shadow.pop" | "push.shadow.glass" | "push.shadow.icon" | "push.shadow.panel" | "push.shadow.popWebLight" | "push.shadow.popWebDark" | "push.shadow.toast" | "push.shadow.paperRing" | "push.shadow.paperLifted" | "push.shadow.cssSegment" | "push.shadow.cssIosPanel" | "push.shadow.cssToast" | "push.shadow.cssBanner" | "push.shadow.cssToneToast";
/** An image, by the URL or asset an `image` node's `src` takes (LLP 1056 D9). */
export type ImageHandle = string;
/** The 2D context a surface draws with (LLP 1056 §3, stages 1 and 2). */
export type Ctx2D = Pick<OffscreenCanvasRenderingContext2D,
  | 'save' | 'restore' | 'reset'
  | 'translate' | 'rotate' | 'scale' | 'transform' | 'setTransform' | 'resetTransform' | 'getTransform'
  | 'beginPath' | 'moveTo' | 'lineTo' | 'quadraticCurveTo' | 'bezierCurveTo' | 'arc' | 'arcTo' | 'ellipse' | 'rect' | 'roundRect' | 'closePath'
  | 'fill' | 'stroke' | 'clip' | 'fillRect' | 'strokeRect' | 'clearRect'
  | 'lineWidth' | 'lineCap' | 'lineJoin' | 'miterLimit' | 'setLineDash' | 'getLineDash' | 'lineDashOffset'
  | 'fillStyle' | 'strokeStyle' | 'createLinearGradient' | 'createRadialGradient' | 'createConicGradient'
  | 'globalAlpha' | 'globalCompositeOperation'
  | 'shadowColor' | 'shadowBlur' | 'shadowOffsetX' | 'shadowOffsetY'
  | 'imageSmoothingEnabled' | 'imageSmoothingQuality'
  | 'font' | 'textAlign' | 'textBaseline' | 'direction' | 'letterSpacing' | 'wordSpacing'
  | 'fontKerning' | 'fontStretch' | 'fontVariantCaps' | 'textRendering'
  | 'fillText' | 'strokeText' | 'measureText'
  | 'createImageData' | 'putImageData'> & {
  drawImage(image: ImageHandle, dx: number, dy: number): void;
  drawImage(image: ImageHandle, dx: number, dy: number, dw: number, dh: number): void;
  drawImage(image: ImageHandle, sx: number, sy: number, sw: number, sh: number, dx: number, dy: number, dw: number, dh: number): void;
  createPattern(image: ImageHandle, repetition: string | null): CanvasPattern | null;
};
/** What one draw is told (LLP 1056 D4–D6). */
export interface Frame {
  readonly time: number;
  readonly mounted: number;
  readonly cause: 'mount' | 'args' | 'size' | 'frame' | 'image' | 'font' | 'style';
  readonly causes: readonly string[];
  readonly width: number;
  readonly height: number;
  readonly pixelWidth: number;
  readonly pixelHeight: number;
  readonly scale: number;
}
export interface SurfaceMap {
}
export type Surface = keyof SurfaceMap;
export type DrawCall = [Surface] extends [never] ? [surface: string, args: unknown, ctx: Ctx2D, frame: Frame]
  : { [S in Surface]: [surface: S, args: SurfaceMap[S], ctx: Ctx2D, frame: Frame] }[Surface];
/** A module's `draw`: `if (surface === "board")` narrows `args` when all four parameters are named; true asks
 * for another frame. */
export type Draw = (...call: DrawCall) => boolean;

export type LanguageModelToolSchemas = [];
type SchemaInput<S, D = S extends { $defs: infer Defs } ? Defs : {}> =
    S extends { $ref: `#/$defs/${infer N}` } ? N extends keyof D ? SchemaInput<D[N], D> : any
  : S extends { enum: readonly (infer E)[] } ? E
  : S extends { type: 'string' } ? string
  : S extends { type: 'number' | 'integer' } ? number
  : S extends { type: 'boolean' } ? boolean
  : S extends { type: 'array'; items: infer I } ? SchemaInput<I, D>[]
  : S extends { type: 'array' } ? unknown[]
  : S extends { type: 'object'; properties: infer P }
    ? { [K in keyof P as K extends SchemaRequired<S> ? K : never]: SchemaInput<P[K], D> }
      & { [K in keyof P as K extends SchemaRequired<S> ? never : K]?: SchemaInput<P[K], D> }
  : S extends { type: 'object' } ? Record<string, unknown>
  : any;
type SchemaRequired<S> = S extends { required: readonly (infer K)[] } ? K : never;
type ToolHandler<T> = T extends { inputSchema: infer S } ? (args: SchemaInput<S>, store: Store, storage: Storage) => unknown : never;
type EveryHandler<H> = (H extends unknown ? (handler: H) => void : never) extends (handler: infer I) => void ? I : never;
/** Handlers receive the model's input object, then the data module's store and storage. */
export type LanguageModelToolHandlers<T extends readonly { name: string; inputSchema: unknown }[]> = {
  [N in T[number]['name']]: EveryHandler<ToolHandler<Extract<T[number], { name: N }>>>;
};
/** The handlers named by literal language-model tools in Contract. */
export type LanguageModelTools = LanguageModelToolHandlers<LanguageModelToolSchemas>;
