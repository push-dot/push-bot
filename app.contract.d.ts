// @generated from Contract source signatures; do not edit.
// Static types do not replace runtime shape, identity, or grant checks.
//
// What app.ts writes, in brief (the declarations follow): `sources: TypeScriptSources` has one
// function per source, given its arguments as an array (then store, storage, native) and
// answering its shape, or a Promise of it.
//   access: (args: []) => Access
//   addLink: (args: [string, string]) => LinkReply
//   applications: (args: [number]) => ApplicationsView
//   botChoices: (args: []) => BotChoice[]
//   botNotifications: (args: []) => NotificationsData
//   botProfile: (args: [string]) => ProfileData
//   botSchedules: (args: [string]) => SchedulesData
//   botSearch: (args: [string]) => SearchData
//   bots: (args: []) => BotsData
//   createBot: (args: [string, string]) => CreateReply
//   createSchedule: (args: [string, string, string, number, number]) => Reply
//   deleteBot: (args: [string]) => Reply
//   deleteSchedule: (args: [string, string]) => Reply
//   linkDraft: (args: [string, string]) => LinkDraft
//   markBotRead: (args: [string]) => Reply
//   materialDetail: (args: [string, string]) => MaterialDetailView
//   materials: (args: [string, string, number]) => MaterialsView
//   moreApplications: (args: [number]) => Done
//   moreMaterials: (args: [string, string, number]) => MoreDone
//   newSearch: (args: [string]) => NewSearchData
//   patchBot: (args: [string, number, string, string]) => Reply
//   readNotification: (args: [string]) => Reply
//   removeMaterial: (args: [string, string, string]) => Reply__home
//   restoreMaterial: (args: [string, string]) => Reply__home
//   revokeSite: (args: [string, string]) => Reply
//   setScheduleEnabled: (args: [string, string, boolean]) => Reply
//   stageAttachment: (args: [string, string, string, string]) => StageReply
// The shapes. None is exported: name one by its source, `type Access = Result<'access'>`.
//   Access = { kind: "signedOut" | "waiting" | "admitted" }
//   BotRowView = { id: string; name: string; push: boolean; mascot: string; unreadDot: boolean; line: string; time: string; a11y: string; muted: boolean; revision: number; body: string; foldDark: string; foldLight: string }
//   SearchBotView = { row: BotRowView; line: string }
//   SearchMessageView = { botId: string; messageId: string; name: string; snippet: string; time: string; done: boolean; body: string; foldDark: string; foldLight: string; a11y: string }
//   SearchData = { loaded: boolean; failed: boolean; botTitle: string; messageTitle: string; bots: SearchBotView[]; messages: SearchMessageView[]; empty: boolean }
//   LimitRowView = { plan: string; value: string; current: boolean }
//   ExistingBot = { postingId: string; botId: string }
//   SwatchView = { name: string; body: string; foldDark: string; foldLight: string; a11y: string }
//   BotsData = { loaded: boolean; failed: boolean; hasPush: boolean; push: BotRowView; companies: BotRowView[]; pollMs: number; hasLimit: boolean; limitTitle: string; limitBody: string; limitRows: LimitRowView[]; limitFull: boolean; companyNames: string[]; existing: ExistingBot[]; swatches: SwatchView[] }
//   Reply = { ok: boolean; code: string; title: string; body: string }
//   NotificationRowView = { id: string; group: string; groupStart: boolean; title: string; body: string; time: string; unread: boolean; a11y: string; targetKind: string; targetId: string; appUrl: string; webUrl: string }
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
//   Done = { ok: boolean }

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
type T1 = "signedOut" | "waiting" | "admitted";
type T2 = { "kind": T1; };
type T3 = boolean;
type T4 = number;
type T5 = { "id": T0; "name": T0; "push": T3; "mascot": T0; "unreadDot": T3; "line": T0; "time": T0; "a11y": T0; "muted": T3; "revision": T4; "body": T0; "foldDark": T0; "foldLight": T0; };
type T6 = { "row": T5; "line": T0; };
type T7 = { "botId": T0; "messageId": T0; "name": T0; "snippet": T0; "time": T0; "done": T3; "body": T0; "foldDark": T0; "foldLight": T0; "a11y": T0; };
type T8 = T6[];
type T9 = T7[];
type T10 = { "loaded": T3; "failed": T3; "botTitle": T0; "messageTitle": T0; "bots": T8; "messages": T9; "empty": T3; };
type T11 = { "prefersReducedMotion": T3; };
type T12 = { "plan": T0; "value": T0; "current": T3; };
type T13 = { "postingId": T0; "botId": T0; };
type T14 = { "name": T0; "body": T0; "foldDark": T0; "foldLight": T0; "a11y": T0; };
type T15 = T5[];
type T16 = T12[];
type T17 = T0[];
type T18 = T13[];
type T19 = T14[];
type T20 = { "loaded": T3; "failed": T3; "hasPush": T3; "push": T5; "companies": T15; "pollMs": T4; "hasLimit": T3; "limitTitle": T0; "limitBody": T0; "limitRows": T16; "limitFull": T3; "companyNames": T17; "existing": T18; "swatches": T19; };
type T21 = { "ok": T3; "code": T0; "title": T0; "body": T0; };
type T22 = { "id": T0; "group": T0; "groupStart": T3; "title": T0; "body": T0; "time": T0; "unread": T3; "a11y": T0; "targetKind": T0; "targetId": T0; "appUrl": T0; "webUrl": T0; };
type T23 = T22[];
type T24 = { "loaded": T3; "failed": T3; "unread": T4; "label": T0; "rows": T23; };
type T25 = { "id": T0; "label": T0; "value": T0; };
type T26 = T25[];
type T27 = { "key": T0; "rows": T26; };
type T28 = { "id": T0; "host": T0; "line": T0; };
type T29 = T27[];
type T30 = T28[];
type T31 = { "loaded": T3; "failed": T3; "id": T0; "name": T0; "sub": T0; "push": T3; "hasPosting": T3; "postingId": T0; "appUrl": T0; "webUrl": T0; "muted": T3; "revision": T4; "colorName": T0; "body": T0; "foldDark": T0; "foldLight": T0; "groups": T29; "sites": T30; "swatches": T19; "companies": T17; };
type T32 = { "id": T0; "prompt": T0; "timing": T0; "error": T0; "enabled": T3; };
type T33 = T32[];
type T34 = { "loaded": T3; "failed": T3; "rows": T33; };
type T35 = { "postingId": T0; "company": T0; "title": T0; "meta": T0; "line": T0; "host": T0; };
type T36 = T35[];
type T37 = { "loaded": T3; "failed": T3; "isLink": T3; "linkStatus": T0; "link": T35; "rows": T36; "empty": T3; };
type T38 = { "ok": T3; "code": T0; "title": T0; "body": T0; "botId": T0; };
type T39 = { "ok": T3; "error": T0; };
type T40 = { "ok": T3; };
type T41 = { "key": T0; "type": T0; "section": T0; "count": T4; "kind": T0; "id": T0; "title": T0; "sub": T0; "askTitle": T0; "done": T0; };
type T42 = T41[];
type T43 = { "state": T0; "title": T0; "body": T0; "action": T0; "actionLabel": T0; "tab": T0; "q": T0; "appUrl": T0; "webUrl": T0; "hasMore": T3; "rows": T42; };
type T44 = { "label": T0; "value": T0; };
type T45 = T44[];
type T46 = { "found": T3; "kind": T0; "id": T0; "title": T0; "openLabel": T0; "openUrl": T0; "openAppUrl": T0; "facts": T45; };
type T47 = { "ok": T3; "error": T0; };
type T48 = { "full": T0; "kind": T0; "valid": T3; };
type T49 = { "id": T0; "name": T0; "kind": T0; "color": T0; "body": T0; "foldDark": T0; "foldLight": T0; };
type T50 = { "ok": T3; "error": T0; };
type T51 = { "id": T0; "postingId": T0; "initial": T0; "brand": T0; "title": T0; "meta": T0; "badge": T0; "solid": T3; "label": T0; "appUrl": T0; "webUrl": T0; };
type T52 = T51[];
type T53 = { "epoch": T4; "rows": T52; "total": T4; "hasMore": T3; "jobsAppUrl": T0; "jobsWebUrl": T0; };
type T54 = { "ok": T3; };
type T55 = { "botId": T0; "kind": T0; "id": T0; "section": T0; };
type T56 = { "id": T4; "name": T0; "url": T0; "tab": T0; "params": T55; "fragment": T0; };
type T57 = T56[];
type T58 = { "name": T0; "stack": T57; };
type T59 = T58[];
type T60 = { "tab": T0; "tabs": T59; "next": T4; };
type T61 = T49[];
type T62 = T21 | null;
type T63 = T38 | null;
type T64 = T40 | null;
type T65 = T39 | null;
type T66 = T47 | null;
type T67 = T50 | null;
type T68 = T54 | null;
type T69 = T14 | null;
export type AccessKind = "signedOut" | "waiting" | "admitted";

/** Sources called by compiled mutation sends. */
export type MutationSource = "addLink" | "createBot" | "createSchedule" | "deleteBot" | "deleteSchedule" | "markBotRead" | "moreApplications" | "moreMaterials" | "patchBot" | "readNotification" | "removeMaterial" | "restoreMaterial" | "revokeSite" | "setScheduleEnabled" | "stageAttachment";

export interface SourceMap {
  "access": { args: []; result: T2 };
  "addLink": { args: [T0, T0]; result: T47 };
  "applications": { args: [T4]; result: T53 };
  "botChoices": { args: []; result: T61 };
  "botNotifications": { args: []; result: T24 };
  "botProfile": { args: [T0]; result: T31 };
  "botSchedules": { args: [T0]; result: T34 };
  "botSearch": { args: [T0]; result: T10 };
  "bots": { args: []; result: T20 };
  "createBot": { args: [T0, T0]; result: T38 };
  "createSchedule": { args: [T0, T0, T0, T4, T4]; result: T21 };
  "deleteBot": { args: [T0]; result: T21 };
  "deleteSchedule": { args: [T0, T0]; result: T21 };
  "linkDraft": { args: [T0, T0]; result: T48 };
  "markBotRead": { args: [T0]; result: T21 };
  "materialDetail": { args: [T0, T0]; result: T46 };
  "materials": { args: [T0, T0, T4]; result: T43 };
  "moreApplications": { args: [T4]; result: T54 };
  "moreMaterials": { args: [T0, T0, T4]; result: T40 };
  "newSearch": { args: [T0]; result: T37 };
  "patchBot": { args: [T0, T4, T0, T0]; result: T21 };
  "readNotification": { args: [T0]; result: T21 };
  "removeMaterial": { args: [T0, T0, T0]; result: T39 };
  "restoreMaterial": { args: [T0, T0]; result: T39 };
  "revokeSite": { args: [T0, T0]; result: T21 };
  "setScheduleEnabled": { args: [T0, T0, T3]; result: T21 };
  "stageAttachment": { args: [T0, T0, T0, T0]; result: T50 };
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
