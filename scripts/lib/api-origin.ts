// data/runtime.ts reads PUSH_BOT_API_ORIGIN with no default, so Exact refuses to build without one. A development
// build run through scripts/exact.ts gets staging; a release build must name its server.
import { PUSH_BE_ORIGINS } from '../../domain/constants'

const NAME = 'PUSH_BOT_API_ORIGIN'
export const STAGING_ORIGIN = PUSH_BE_ORIGINS.staging

// Exact's verbs and flags that build or publish with production trust (docs/reference.md, "Every production Apple build").
const RELEASE_VERBS = ['deploy', 'push', 'release']
const RELEASE_FLAGS = ['--release', '--archive', '--distribution', '--bundle']

export const isReleaseBuild = (args: string[]) => RELEASE_VERBS.includes(args[0] ?? '') || args.some((a) => RELEASE_FLAGS.includes(a))

const namedIn = (envFile: string) => new RegExp(`^\\s*${NAME}\\s*=\\s*\\S`, 'm').test(envFile)

/** The environment exact.mjs runs with: unchanged when the server is named (environment, .env.local or .env), else staging. */
export const originEnv = (args: string[], env: NodeJS.ProcessEnv, envFiles: string[]): NodeJS.ProcessEnv => {
  if (env[NAME] || envFiles.some(namedIn)) return env
  if (isReleaseBuild(args)) throw new Error(`${NAME} is not set: a release build names its server (README.md, PUSH_BOT_API_ORIGIN).`)
  return { ...env, [NAME]: STAGING_ORIGIN }
}
