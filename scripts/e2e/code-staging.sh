#!/bin/sh
set -eu
exec bun - <<'JS'
// Drives the real Push Bot web UI against staging. DEV_AUTH_TOKEN is read from the
// environment and seeded into the page's secret store. Never print, write, or
// screenshot that value. Network notes drop Authorization and any copy of the token.
import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const root = process.cwd();
const outDir = process.env.E2E_OUT || "/opt/cursor/artifacts";
const baseUrl = (process.env.E2E_BASE_URL || "http://127.0.0.1:8765").replace(/\/$/, "");
const token = process.env.DEV_AUTH_TOKEN || "";

if (!token) {
  console.error("DEV_AUTH_TOKEN is unset. The workflow checks this before the web build; refusing to open a browser.");
  process.exit(2);
}

const stagingOrigin = "https://push-be-staging.youngjoon568.workers.dev";
for (const path of ["/api/v1/health", "/api/v1/auth/me", "/api/v1/code/sessions", "/api/v1/code/plugins"]) {
  let status = 0;
  try {
    const response = await fetch(stagingOrigin + path, {
      method: "OPTIONS",
      headers: {
        Origin: baseUrl,
        "Access-Control-Request-Method": "GET",
        "Access-Control-Request-Headers": "authorization,content-type",
      },
    });
    status = response.status;
  } catch (error) {
    console.error(`Staging CORS preflight failed: OPTIONS ${path} (${error instanceof Error ? error.message : error}).`);
    console.error("push-be-staging throws Illegal invocation on OPTIONS, so a browser is blocked before the real request. No app proxy was added.");
    process.exit(2);
  }
  console.log(`OPTIONS ${path} -> ${status}`);
  if (status !== 200 && status !== 204) {
    console.error(`Staging CORS preflight failed: OPTIONS ${stagingOrigin}${path} returned ${status}.`);
    console.error("push-be-staging throws Illegal invocation on OPTIONS, so a browser is blocked before the real request. curl without a preflight still works. No app proxy was added.");
    process.exit(2);
  }
}

const require = createRequire(resolve(root, ".exact/checkout/package.json"));
const { chromium } = require("playwright-core");

mkdirSync(outDir, { recursive: true });

const sessionJson = JSON.stringify({
  accessToken: token,
  refreshToken: "e2e-no-refresh",
  accessExpiresAt: Date.now() + 7 * 24 * 60 * 60 * 1000,
});

function redact(value) {
  const text = typeof value === "string" ? value : JSON.stringify(value);
  if (!text) return text;
  return text.split(token).join("[redacted]").replace(/Bearer\s+\S+/gi, "Bearer [redacted]");
}

const shots = [];
const api = [];
const steps = [];
const notes = [];

function step(id, pass, detail) {
  steps.push({ id, pass, detail });
  console.log(`${pass ? "PASS" : "FAIL"} ${id}: ${detail}`);
}

async function shot(page, name) {
  const file = resolve(outDir, name);
  await page.screenshot({ path: file, fullPage: false });
  shots.push(file);
  console.log(`shot ${name}`);
  return file;
}

async function treeHas(page, testId) {
  const tree = await exactAgent(page, { op: "tree" });
  if (tree?.error) return false;
  return (tree.nodes ?? []).some((n) => n.props?.testId === testId && !n.hidden && !n.inactive);
}

async function visible(page, testId) {
  try {
    if (typeof globalThis.exact?.agentSettled === "function" && (await treeHas(page, testId))) return true;
  } catch {
    // Fall back to the DOM when the agent tree is not ready yet.
  }
  const loc = page.getByTestId(testId);
  return (await loc.count()) > 0 && (await loc.first().isVisible().catch(() => false));
}

async function textOf(page, testId) {
  if (!(await visible(page, testId))) return "";
  return (await page.getByTestId(testId).first().innerText()).replace(/\s+/g, " ").trim();
}

function recordApi(entry) {
  api.push(entry);
  const interesting = entry.status >= 400 || /\/code\//.test(entry.path) || /\/billing$/.test(entry.path) || /\/me\/bot-access$/.test(entry.path);
  if (interesting) console.log(`api ${entry.method} ${entry.path} ${entry.status}`);
}

async function waitForAny(page, testIds, timeout) {
  const start = Date.now();
  while (Date.now() - start < timeout) {
    for (const id of testIds) {
      if (await visible(page, id)) return id;
    }
    await page.waitForTimeout(500);
  }
  return "";
}

async function exactAgent(page, request) {
  return page.evaluate(async (req) => {
    if (typeof globalThis.exact?.agentSettled !== "function") {
      return { error: "exact.agentSettled is not on this page (open the web dev loop, not a static export)" };
    }
    return globalThis.exact.agentSettled(req);
  }, request);
}

async function ensureAgent(page) {
  await page.waitForFunction(
    () => typeof globalThis.exact?.agentSettled === "function" && typeof globalThis.exact?.hold === "function",
    null,
    { timeout: 120000 },
  );
}

async function viewId(page, testId) {
  const tree = await exactAgent(page, { op: "tree" });
  if (tree?.error) throw new Error(`tree: ${tree.error}`);
  const nodes = tree.nodes ?? [];
  const matches = nodes.filter((n) => n.props?.testId === testId && !n.hidden && !n.inactive);
  const node = matches[0] ?? nodes.find((n) => n.props?.testId === testId);
  if (!node?.id) throw new Error(`testId ${testId} is not in the wasm tree`);
  return node.id;
}

async function exactTap(page, target) {
  await ensureAgent(page);
  const id = await viewId(page, target);
  const loc = page.locator(`[data-agent-view="${id}"], [data-testid="${target}"]`).first();
  await loc.scrollIntoViewIfNeeded().catch(() => {});
  // `exact.hold` paints a press but does not run Contract `press=` actions; a real click does.
  await loc.click({ timeout: 15000 });
  await exactAgent(page, { op: "clock", settle: true });
}

async function exactType(page, target, text) {
  await ensureAgent(page);
  const id = await viewId(page, target);
  const reply = await exactAgent(page, { op: "type", id, text });
  if (reply?.error) throw new Error(`type ${target}: ${reply.error}`);
  await exactAgent(page, { op: "clock", settle: true });
}

async function fillField(page, testId, text) {
  const loc = page.getByTestId(testId);
  await loc.fill(text);
  await exactAgent(page, { op: "clock", settle: true });
}

async function tapWhenEnabled(page, testId) {
  const loc = page.getByTestId(testId);
  await loc.waitFor({ state: "visible", timeout: 15000 });
  await page.waitForFunction(
    (id) => {
      const el = document.querySelector(`[data-testid="${id}"]`);
      return el && !el.hasAttribute("disabled") && el.getAttribute("data-disabledstyled") !== "true";
    },
    testId,
    { timeout: 15000 },
  );
  await exactTap(page, testId);
}

const browser = await chromium.launch({ headless: true });
const context = await browser.newContext({
  viewport: { width: 390, height: 844 },
  deviceScaleFactor: 2,
  isMobile: true,
  hasTouch: true,
});
const storeDigest = createHash("sha256").update("app.push.bot").digest("hex").slice(0, 12);
const sessionKey = `exact.secret.@${storeDigest}/session`;
await context.addInitScript(
  ({ key, json }) => {
    try {
      localStorage.setItem(key, json);
      // The dev web bundle calls this before store readers install (agent-web storedScript).
      globalThis.__exactSeedStored = (_statePrefix, secretPrefix) => {
        delete globalThis.__exactSeedStored;
        localStorage.setItem(`${secretPrefix}session`, json);
      };
    } catch {
      // A throw here leaves the start screen up; the report records that.
    }
  },
  { key: sessionKey, json: sessionJson },
);

const page = await context.newPage();
page.setDefaultTimeout(15000);
page.on("response", async (response) => {
  const url = response.url();
  if (!url.includes("/api/v1/")) return;
  let path = url;
  try {
    const parsed = new URL(url);
    path = parsed.pathname + parsed.search;
  } catch {
    path = url;
  }
  let body = "";
  try {
    body = await response.text();
  } catch {
    body = "";
  }
  const request = response.request();
  let requestBody = "";
  try {
    requestBody = request.postData() || "";
  } catch {
    requestBody = "";
  }
  recordApi({
    method: request.method(),
    path,
    status: response.status(),
    requestBody: redact(requestBody).slice(0, 2000),
    responseBody: redact(body).slice(0, 4000),
  });
});

try {
  // ?agent=1 turns on Exact agent mode so globalThis.exact.agentSettled exists (clock.js).
  await page.goto(`${baseUrl}/?agent=1`, { waitUntil: "domcontentloaded", timeout: 20000 });
  // The baked first pixel can show the signed-out gate before the dev loop reloads with
  // the seeded session. Do not treat title-signed-out as "landed" or the run fails in ~1s.
  const admittedIds = ["bots-list", "title-code", "code-pro-gate", "code-empty", "new-code-session"];
  let landed = "";
  const bootUntil = Date.now() + 120000;
  let poked = false;
  while (!landed && Date.now() < bootUntil) {
    landed = await waitForAny(page, admittedIds, 3000);
    if (!landed && !poked) {
      poked = true;
      await page.mouse.click(195, 420).catch(() => {});
    }
  }
  await shot(page, "e2e-01-open.png");
  if (!landed) {
    const signedOutStill = await visible(page, "title-signed-out");
    step(
      "1-entry",
      false,
      signedOutStill
        ? "still on the sign-in gate after 120s (seeded session never admitted; check DEV_AUTH_TOKEN and localStorage key)"
        : "no admitted screen within 120s (bots-list, title-code, code-pro-gate, code-empty, new-code-session)",
    );
    throw new Error("stop: first screen timed out");
  }

  const signedOut = await visible(page, "title-signed-out");
  const onBots = await visible(page, "bots-list");
  const onCode =
    (await visible(page, "title-code")) ||
    (await visible(page, "code-pro-gate")) ||
    (await visible(page, "code-empty")) ||
    (await visible(page, "new-code-session"));
  if (signedOut || (!onBots && !onCode)) {
    const secretMeta = await page.locator('meta[name="exact-state"]').getAttribute("data-secret").catch(() => "");
    notes.push(`signed-out or unknown first screen (landed=${landed || "none"}, secret-prefix=${secretMeta || "none"}, seeded-key=${sessionKey})`);
    step("1-entry", false, "the seeded session did not admit the dev user; the start screen is still showing");
    throw new Error("stop: not signed in");
  }

  if (!onBots && onCode) {
    notes.push("the app opened already on Code, so the Bot home was not the first screen");
  }
  if (onBots) {
    const homeText = await page.locator("body").innerText();
    const flowHit = /(?:^|\n)\s*Flow\s*(?:\n|$)|플로우/.test(homeText);
    notes.push(flowHit ? "the Bot home text includes Flow" : "the Bot home has no Flow label");
    step("1-bot-home", true, "admitted user is on the Bot (chat) home");
    await shot(page, "e2e-02-bot-home.png");
    const tabCode = page.getByTestId("tab-code");
    if (!(await tabCode.isVisible())) {
      step("1-to-code", false, "the Code tab is not visible from the Bot home");
      throw new Error("stop: no code tab");
    }
    await exactTap(page, "tab-code");
  }

  const codeScreenIds = [
    "title-code",
    "connect-code",
    "code-pro-gate",
    "code-empty",
    "new-code-session",
    "code-sessions",
    "code-sessions-loading",
    "code-sessions-error",
  ];
  const codeReady = await waitForAny(page, codeScreenIds, 45000);
  await shot(page, "e2e-03-code.png");
  if (!codeReady) {
    try {
      const tree = await exactAgent(page, { op: "tree" });
      const codeIds = (tree.nodes ?? [])
        .map((n) => n.props?.testId)
        .filter((id) => typeof id === "string" && (id.includes("code") || id === "connect-code" || id === "title-code"));
      notes.push(`code-related testIds in the wasm tree: ${codeIds.join(", ") || "none"}`);
    } catch {
      notes.push("could not read the wasm tree after failing to reach Code");
    }
    step("1-to-code", false, "tapping through did not show the Code screen");
    throw new Error("stop: code screen missing");
  }
  const flowOnCode = /(?:^|\n)\s*Flow\s*(?:\n|$)|플로우/.test(await page.locator("body").innerText());
  notes.push(flowOnCode ? "Code screen text includes Flow" : "no Flow step between Bot and Code; Code is a tab");
  step("1-to-code", true, "reached Code by tapping the Code tab from the Bot home");

  if (await visible(page, "code-pro-gate")) {
    const title = await textOf(page, "code-pro-gate-title");
    step("plan", false, `Code is blocked by the plan gate (${title || "Pro gate"})`);
    await shot(page, "e2e-04-pro-gate.png");
    throw new Error("stop: FREE plan gate");
  }
  step("plan", true, "Code is open with no Pro gate");

  if (!(await visible(page, "new-code-session"))) {
    step("2-new-session", false, "the 새 세션 button is not on the Code home");
    throw new Error("stop: no new session button");
  }
  await exactTap(page, "new-code-session");
  const opened = await waitForAny(page, ["title-code-session", "code-session-new", "composer", "code-session-loading"], 15000);
  await shot(page, "e2e-04-new-session.png");
  const sessionNote = await textOf(page, "code-session-note");
  const sessionTitle = await textOf(page, "title-code-session");
  if (opened && (sessionTitle || sessionNote || (await visible(page, "code-session-new")) || (await visible(page, "composer")))) {
    step("2-new-session", true, `opened 새 세션 (${sessionTitle || "untitled"}: ${sessionNote || "no note"})`);
  } else {
    step("2-new-session", false, "tapping 새 세션 did not open a session screen");
  }

  const composer = await visible(page, "composer");
  const anyField = await page.locator("textarea, input").count();
  if (!composer) {
    await shot(page, "e2e-05-no-composer.png");
    step("3-send", false, `no message field on the session screen (${sessionNote || "empty"}; inputs=${anyField})`);
    step("4-cancel", false, "there is no stream to cancel; the session screen has no composer");
  } else {
    await fillField(page, "composer", "한 줄로만 답해 줘: 안녕");
    await shot(page, "e2e-05-composed.png");
    await tapWhenEnabled(page, "composer-send");
    const samples = [];
    const streamUntil = Date.now() + 8000;
    let earlyShot = false;
    while (Date.now() < streamUntil) {
      await page.waitForTimeout(400);
      const bubble = await page.locator("body").innerText();
      samples.push(bubble.length);
      if (!earlyShot && samples.length === 2) {
        earlyShot = true;
        await shot(page, "e2e-06-stream-early.png");
      }
    }
    await shot(page, "e2e-08-stream-settled.png");
    const grew = samples.some((n, i) => i > 0 && n > samples[i - 1] + 2);
    const jumps = samples.filter((n, i) => i > 0 && n > samples[i - 1]).length;
    const incremental = grew && jumps >= 2;
    step("3-send", incremental, incremental ? `text grew within 8s (${samples.join(",")})` : `text did not grow within 8s (${samples.join(",")})`);

    await fillField(page, "composer", "1부터 80까지 한 줄에 하나씩 적어 줘");
    await tapWhenEnabled(page, "composer-send");
    const stopSeen = await waitForAny(page, ["composer-stop"], 15000);
    await shot(page, "e2e-09-before-cancel.png");
    const before = (await page.locator("body").innerText()).length;
    if (stopSeen) {
      await exactTap(page, "composer-stop");
      await page.waitForTimeout(500);
      const mid = (await page.locator("body").innerText()).length;
      await page.waitForTimeout(1500);
      const after = (await page.locator("body").innerText()).length;
      await shot(page, "e2e-10-cancelled.png");
      const stopped = Math.abs(after - mid) < 30;
      step("4-cancel", stopped, `lengths before=${before} mid=${mid} after=${after}`);
    } else {
      await shot(page, "e2e-10-no-stop.png");
      step("4-cancel", false, "composer-stop did not appear within 15s");
    }
  }

  // Return to the Code home the way the screen allows, then open 연결.
  if (!(await visible(page, "connect-code"))) {
    const back = page.locator('[aria-label="뒤로"], [aria-label="닫기"], #close').first();
    if (await back.isVisible().catch(() => false)) {
      await back.click().catch(async () => exactTap(page, "code-session-back"));
      notes.push("left the session with the visible back/close control");
    } else if (await visible(page, "tab-code")) {
      await exactTap(page, "tab-code");
      notes.push("left the session with the Code tab");
    } else {
      await page.goBack().catch(() => {});
      notes.push("no in-app back control on the session screen; tried history back");
    }
    await page.waitForTimeout(800);
  }
  await shot(page, "e2e-11-back-to-code.png");

  if (!(await visible(page, "connect-code"))) {
    step("5-connect", false, "could not return to the Code home to open 연결");
  } else {
    await exactTap(page, "connect-code");
    const plugins = await waitForAny(page, ["code-plugins-list", "code-plugins-empty", "code-plugins-error", "code-plugins-loading"], 15000);
    if (plugins === "code-plugins-loading") {
      await waitForAny(page, ["code-plugins-list", "code-plugins-empty", "code-plugins-error"], 15000);
    }
    await shot(page, "e2e-12-connect-modal.png");
    if (await visible(page, "code-plugins-error")) {
      step("5-connect", false, `plugin list failed: ${await textOf(page, "code-plugins-error")}`);
    } else if (await visible(page, "code-plugins-empty")) {
      step("5-install", false, "plugin list is empty");
      step("5-enable", false, "no plugin to turn on");
      step("5-disable", false, "no plugin to turn off");
    } else if (!(await visible(page, "code-plugins-list"))) {
      step("5-connect", false, "the 연결 modal did not show a plugin list");
    } else {
      step("5-connect", true, "연결 opened the plugin list");
      const buttons = await page.locator("[data-testid$='-install'], [data-testid$='-enable'], [data-testid$='-disable']").evaluateAll((els) =>
        els.map((el) => el.getAttribute("data-testid")).filter(Boolean),
      );
      notes.push(`plugin actions: ${buttons.join(", ") || "none"}`);
      const installId = buttons.find((id) => id.endsWith("-install"));
      if (!installId) {
        step("5-install", false, "every plugin is already installed; nothing to install");
      } else {
        await exactTap(page, installId);
        await page.waitForTimeout(1200);
        await shot(page, "e2e-13-installed.png");
        const writeError = await textOf(page, "code-plugins-write-error");
        step("5-install", !writeError, writeError ? `install error: ${writeError}` : `tapped ${installId}`);
      }
      const enableId = (await page.locator("[data-testid$='-enable']").evaluateAll((els) => els.map((el) => el.getAttribute("data-testid")).filter(Boolean)))[0];
      if (!enableId) {
        step("5-enable", false, "no 켜기 button after install");
      } else {
        await exactTap(page, enableId);
        await page.waitForTimeout(1200);
        await shot(page, "e2e-14-enabled.png");
        const writeError = await textOf(page, "code-plugins-write-error");
        step("5-enable", !writeError, writeError ? `enable error: ${writeError}` : `tapped ${enableId}`);
      }
      const disableId = (await page.locator("[data-testid$='-disable']").evaluateAll((els) => els.map((el) => el.getAttribute("data-testid")).filter(Boolean)))[0];
      if (!disableId) {
        step("5-disable", false, "no 끄기 button");
      } else {
        await exactTap(page, disableId);
        await page.waitForTimeout(1200);
        await shot(page, "e2e-15-disabled.png");
        const writeError = await textOf(page, "code-plugins-write-error");
        step("5-disable", !writeError, writeError ? `disable error: ${writeError}` : `tapped ${disableId}`);
      }
    }
  }
} catch (error) {
  const message = redact(error instanceof Error ? error.message : String(error));
  if (!message.startsWith("stop:")) notes.push(`stopped: ${message}`);
  try {
    await shot(page, "e2e-99-stopped.png");
  } catch {
    notes.push("could not take the stop screenshot");
  }
} finally {
  const report = {
    baseUrl,
    origin: "https://push-be-staging.youngjoon568.workers.dev",
    steps,
    notes,
    shots,
    api: api.filter((entry) => entry.status >= 400 || /\/code\//.test(entry.path) || /\/billing$/.test(entry.path) || /bot-access/.test(entry.path) || /auth\/refresh/.test(entry.path)),
  };
  writeFileSync(resolve(outDir, "e2e-report.json"), JSON.stringify(report, null, 2));
  await browser.close();
}

const failed = steps.some((item) => !item.pass) || notes.some((line) => line.startsWith("stopped:"));
process.exit(failed ? 1 : 0);
JS
