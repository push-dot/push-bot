import { existsSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { delimiter, dirname, join, resolve } from 'node:path'

// Exact's web and iOS builds need the toolchain its rust-toolchain.toml picks, which only rustup's cargo proxy honours.
// A Homebrew (or distro) stable cargo ahead of it on PATH fails with "the `-Z` flag is only accepted on the nightly channel".
export const RUSTUP_HINT =
  'No rustup found. Exact builds with the toolchain its rust-toolchain.toml pins, which only rustup\'s cargo selects (a Homebrew cargo fails with "the `-Z` flag is only accepted on the nightly channel"). Install rustup (https://rustup.rs), or set CARGO_HOME to its directory.'

const which = (name: string, path: string) =>
  path
    .split(delimiter)
    .map((dir) => join(dir, name))
    .find((file) => file && existsSync(file))

// rustup installs `cargo` as a link to its own binary; Homebrew's rust puts a different cargo beside a rustup of its own.
const isProxy = (dir: string) => {
  try {
    const [cargo, rustup] = [statSync(join(dir, 'cargo')), statSync(join(dir, 'rustup'))]
    return cargo.ino === rustup.ino && cargo.dev === rustup.dev
  } catch {
    return false
  }
}

/** The directory holding rustup's `cargo` and `rustup` proxies: CARGO_HOME/bin first, then wherever `rustup` is on PATH. */
export const rustupBin = (env: NodeJS.ProcessEnv = process.env, exists: (file: string) => boolean = existsSync, proxy: (dir: string) => boolean = isProxy) => {
  const home = env.CARGO_HOME || resolve(env.HOME || env.USERPROFILE || homedir(), '.cargo')
  const onPath = which('rustup', env.PATH ?? '')
  const dirs = [join(home, 'bin'), ...(onPath ? [dirname(onPath)] : [])]
  return dirs.find((dir) => exists(join(dir, 'rustup')) && exists(join(dir, 'cargo')) && proxy(dir))
}

/** `env` with rustup's proxies first on PATH, so every cargo Exact starts is rustup's. Throws RUSTUP_HINT when there is none. */
export const rustupEnv = (
  env: NodeJS.ProcessEnv = process.env,
  exists: (file: string) => boolean = existsSync,
  proxy: (dir: string) => boolean = isProxy,
): NodeJS.ProcessEnv => {
  const dir = rustupBin(env, exists, proxy)
  if (!dir) throw new Error(RUSTUP_HINT)
  return { ...env, PATH: [dir, ...(env.PATH ?? '').split(delimiter).filter((entry) => entry && entry !== dir)].join(delimiter) }
}
