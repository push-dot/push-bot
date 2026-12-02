// tsc over app.ts and screens/*/sources.ts needs app.contract.d.ts, which is generated and not tracked.
import { existsSync } from 'node:fs'

const GENERATED = 'app.contract.d.ts'

if (!existsSync(GENERATED)) {
  console.error(
    `${GENERATED} is missing. It is generated, not committed: run \`bun run types\` (needs \`bun scripts/exact-checkout.ts install\` first), or use \`bun run check\`, which does it for you.`,
  )
  process.exit(1)
}

process.exit(Bun.spawnSync(['tsc', '-p', 'tsconfig.json'], { stdio: ['inherit', 'inherit', 'inherit'] }).exitCode)
