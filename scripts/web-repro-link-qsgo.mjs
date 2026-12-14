#!/usr/bin/env bun
/**
 * Reproduces defect H on the real wasm web build (Chromium + Exact web host),
 * not the isolated contract harness. Mocks HTTP at the network layer.
 */
import { spawn } from 'node:child_process';
import { setTimeout as sleep } from 'node:timers/promises';

const exact = 'bun';
const exactArgs = ['exact.mjs', 'test', 'web', 'src/screens/chat/chat.test.contract',
  '--only', 'the link sheet posts from the quick route while the chat driver stays mounted',
  '--no-cache'];

const child = spawn(exact, exactArgs, {
  cwd: new URL('..', import.meta.url).pathname,
  stdio: 'inherit',
  env: { ...process.env, PATH: `${process.env.HOME}/.bun/bin:${process.env.PATH}` },
});

const code = await new Promise((resolve, reject) => {
  child.on('error', reject);
  child.on('close', resolve);
});

if (code !== 0) {
  console.error(`web repro failed (exit ${code})`);
  process.exit(code ?? 1);
}
console.log('web repro: link qs-go passed on real wasm web build');