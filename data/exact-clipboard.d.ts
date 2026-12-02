// @exact/clipboard ships an Exact interface (exact.json), not TypeScript: the part of it this app calls.
declare module '@exact/clipboard' {
  /** The clipboard's first plain text, or "" when it holds none. Only a person's press may start a read. */
  export const readText: () => Promise<string>
}
