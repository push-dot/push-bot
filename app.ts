import type { Answer } from './app.contract.d.ts';
import { readText } from '@exact/clipboard';

/** Build-time env graph only; the Rust data crate owns runtime origin. */
const pushBotApiOrigin = import.meta.env.PUSH_BOT_API_ORIGIN ?? '';
const pushBotEasProjectId = import.meta.env.PUSH_BOT_EAS_PROJECT_ID ?? '';
const apnsSandbox = import.meta.env.APNS_SANDBOX ?? '';
void (pushBotApiOrigin || pushBotEasProjectId || apnsSandbox);

export const appId = 'app.push.bot';

/** Web JS reads clipboard here; Rust keeps chat state via chatReadClipboard's pasted arg. */
export const grants = 'clipboard.read\nfs.read app:/data/list-cache\nfs.write app:/data/list-cache\nfs.read app:/data/diagnostics\nfs.write app:/data/diagnostics\nfs.read app:/data/crash\nfs.write app:/data/crash';

async function chatClipboardText(): Promise<string> {
  try {
    return await readText();
  } catch {
    return '';
  }
}

export const answer: Answer = (source, _args, _store, _storage, _native) => {
  if (source === 'chatClipboardText') {
    return chatClipboardText();
  }
  throw new Error(`TypeScript source not implemented: ${source}`);
};