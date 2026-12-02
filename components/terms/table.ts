// A legal block that starts with "|" is a Markdown table: header row, "---" row, body rows. Exact's Markdown draws none, so the view gets cells.
export type TermsTable = { header: string[]; rows: { id: number; cells: string[] }[] }

const cellsOf = (line: string) =>
  line
    .trim()
    .replace(/^\||\|$/g, '')
    .split(/(?<!\\)\|/)
    .map((cell) => cell.replaceAll('\\|', '|').trim())

export const tableOf = (block: string): TermsTable | null => {
  if (!block.startsWith('|')) return null
  const [head = '', , ...body] = block.split('\n')
  return { header: cellsOf(head), rows: body.map((line, id) => ({ id, cells: cellsOf(line) })) }
}
