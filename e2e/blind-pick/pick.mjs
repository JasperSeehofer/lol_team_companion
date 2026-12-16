#!/usr/bin/env node
// M345 — the blind pick's driver: one request in, one blind round out. It runs in CI
// (.github/workflows/blind-pick.yml), after both sides were built, and never on the brain host.
//
//   node e2e/blind-pick/pick.mjs --check <request.json>
//       validate the request and rehearse the round; nothing is built or started
//   node e2e/blind-pick/pick.mjs --refs <request.json>
//       print "<base sha> <head sha>" for the build step
//   node e2e/blind-pick/pick.mjs --paths <request.json>
//       print the round folder, the key and the log, one a line, for the write-back
//   node e2e/blind-pick/pick.mjs --old <dir> --new <dir> <request.json>
//       each dir holds lol_team_companion, seed and site/ of one side (scripts/blind_pick_build.sh)
//
// The request, .planning/missions/M<n>/pick-request-<round>.json:
//   { "v": "pick-request/1", "mission": "M<n>", "round": "r1", "subject": "M<n>-<slug>",
//     "base": "<sha>", "head": "<sha; optional, default the checked-out commit>",
//     "out": "<optional; default .planning/missions/M<n>/publish-round-<round>>",
//     "surfaces": [ { "name": "My games", "route": "/me", "ready": "<css>", "signin": "seed" | "none",
//                     "clicks": [], "masks": [] } ], "note": "<optional, for a second try>" }
//
// It writes the round folder, the sealed key beside it (pick-map-<round>.json) and
// pick-log-<round>.md. No output line and no log line names a letter or sizes a side.
// Exit 0 = written and blind; 1 = a leak or a failure (no round is left behind), also when no pair
// was kept and a screen did not come up on the head side;
// 2 = refused before any capture; 3 = nothing to pick (no folder, no key, no card).
import { execFileSync, spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { closeSync, cpSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, rmSync, rmdirSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { deflateSync } from "node:zlib";
import * as L from "./core.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..", "..");
const json = (f) => JSON.parse(readFileSync(f, "utf8"));
const CFG = json(join(HERE, "blind-pick.config.json"));
const TOKENS = json(join(HERE, "tokens.json")).tokens;
const SEED_ACCOUNT = { email: "seed-alpha-top@example.com", password: "seedpass123" }; // src/bin/seed.rs

class Refusal extends Error {}
const refuse = (why) => {
  throw new Refusal(why);
};
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

// --- the request ------------------------------------------------------------------------------
const REQUEST_KEYS = ["v", "mission", "round", "subject", "base", "head", "out", "surfaces", "note"];
const SURFACE_KEYS = ["name", "route", "ready", "signin", "clicks", "masks"];

/** Where the round, its key and its log go. The key's place is the one the parallax app reads. */
export function pathsOf(req, root = REPO) {
  const folder = join(root, ".planning", "missions", req.mission);
  const out = req.out ? resolve(root, req.out) : join(folder, `publish-round-${req.round}`);
  return { folder, out, map: join(dirname(out), `pick-map-${req.round}.json`), log: join(dirname(out), `pick-log-${req.round}.md`) };
}

function commitOf(root, ref) {
  try {
    return execFileSync("git", ["-C", root, "rev-parse", "--verify", "--quiet", `${ref}^{commit}`], { encoding: "utf8" }).trim();
  } catch {
    return refuse(`no commit ${ref} in this checkout`);
  }
}

/** A name sits beside the letters in pick.html and on the card, so it may hold neither kind of word. */
const nameLeaks = (name) => L.leakHits(`A ${name}`).length > 0 || L.leakHits(`${name} new`).length > 0;

/** The validated request with full shas, or a refusal. */
export function readRequest(file, root = REPO) {
  let r;
  try {
    r = json(file);
  } catch {
    refuse("the request is not readable JSON");
  }
  const text = (v, max = 200) => typeof v === "string" && v.trim() !== "" && v.length <= max;
  const unknown = (o, keys) => Object.keys(o).filter((k) => !keys.includes(k));
  if (r === null || typeof r !== "object" || r.v !== "pick-request/1") refuse('the request is not "pick-request/1"');
  if (unknown(r, REQUEST_KEYS).length) refuse(`unknown key in the request: ${unknown(r, REQUEST_KEYS).join(", ")}`);
  if (!/^M\d+$/.test(r.mission ?? "")) refuse("mission is not M<n>");
  if (!/^[a-z0-9][a-z0-9-]{0,40}$/.test(r.round ?? "")) refuse("round is not a short lower-case name");
  if (!text(r.subject)) refuse("subject is missing");
  if (resolve(file) !== join(pathsOf(r, root).folder, `pick-request-${r.round}.json`)) refuse(`the request must be .planning/missions/${r.mission}/pick-request-${r.round}.json`);
  for (const k of ["base", "head"]) if ((k === "base" || r[k] !== undefined) && !/^[0-9a-f]{7,40}$/.test(r[k] ?? "")) refuse(`${k} is not a commit sha`);
  if (r.out !== undefined && (!text(r.out) || r.out.startsWith("/"))) refuse("out is not a path inside the repository");
  const p = pathsOf(r, root);
  if (!p.out.startsWith(p.folder + sep)) refuse(`out is not a folder inside .planning/missions/${r.mission}/`);
  if (!Array.isArray(r.surfaces) || r.surfaces.length < 1 || r.surfaces.length > CFG.maxSurfaces) refuse(`surfaces: 1 to ${CFG.maxSurfaces} are captured`);
  for (const s of r.surfaces) {
    if (s === null || typeof s !== "object" || !text(s.name, 60)) refuse("a surface has no name");
    if (unknown(s, SURFACE_KEYS).length) refuse(`unknown key in surface ${s.name}: ${unknown(s, SURFACE_KEYS).join(", ")}`);
    if (nameLeaks(s.name)) refuse(`the surface name "${s.name}" holds a side word or a capital letter standing alone`);
    if (!text(s.route) || !/^\/(?![/\\])/.test(s.route)) refuse(`surface ${s.name}: route is not a path on this site`);
    if (!text(s.ready)) refuse(`surface ${s.name}: ready is missing`);
    if (!["seed", "none"].includes(s.signin)) refuse(`surface ${s.name}: signin is "seed" or "none"`);
    for (const k of ["clicks", "masks"]) if (s[k] !== undefined && !(Array.isArray(s[k]) && s[k].every((x) => text(x)))) refuse(`surface ${s.name}: ${k} is not a list of selectors`);
  }
  if (new Set(r.surfaces.map((s) => s.name)).size !== r.surfaces.length) refuse("two surfaces have one name");
  return { ...r, base: commitOf(root, r.base), head: commitOf(root, r.head ?? "HEAD") };
}

// --- the rehearsal ----------------------------------------------------------------------------
/** A 4 x 4 grey PNG: only to give the rehearsal two pictures that differ. */
export function tiny(grey) {
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    let c = ~0;
    for (const b of body) {
      c ^= b;
      for (let i = 0; i < 8; i++) c = (c >>> 1) ^ (c & 1 ? 0xedb88320 : 0);
    }
    const [len, crc] = [Buffer.alloc(4), Buffer.alloc(4)];
    len.writeUInt32BE(data.length);
    crc.writeUInt32BE(~c >>> 0);
    return Buffer.concat([len, body, crc]);
  };
  const rows = Buffer.concat(Array.from({ length: 4 }, () => Buffer.from([0, grey, grey, grey, grey])));
  const head = Buffer.from([0, 0, 0, 4, 0, 0, 0, 4, 8, 0, 0, 0, 0]);
  return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), chunk("IHDR", head), chunk("IDAT", deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
}

/** A problem of the leak check without what it quotes: a quote could show the key. */
export const unquoted = (p) => p.replace(/: "[\s\S]*$/, "").replace(/\bp(\d+)-[ab]\.png/g, "a picture of pair $1");

/** Write the whole round in a temp copy with stand-in pictures, the card join included. */
function rehearse(req, p) {
  const root = mkdtempSync(join(tmpdir(), "blind-pick-rehearsal-"));
  try {
    const dir = join(root, "round");
    if (existsSync(p.out)) cpSync(p.out, dir, { recursive: true });
    const pairs = req.surfaces.flatMap((s) => Object.keys(CFG.viewports).map((viewport) => ({ surface: s.name, viewport, atelier: null, newPng: tiny(1), oldPng: tiny(2) })));
    const { map } = L.writeRound({ outDir: dir, mapPath: join(root, "key.json"), round: req.round, mission: req.mission, subject: req.subject, base: req.base, head: req.head, pairs, dropped: [], tokens: TOKENS });
    // No card yet: a stand-in, because some leaks show only after the join.
    const card = join(dir, "entry.json");
    const entry = existsSync(card) ? json(card) : { id: `${req.mission.toLowerCase()}-${req.round}`, title: "Which one?", questions: [], links: [] };
    writeFileSync(card, JSON.stringify(L.mergePickIntoEntry(entry, map), null, 2));
    const problems = L.leakCheck(dir, { map });
    if (problems.length) refuse(`the round would not be blind:\n  ${problems.map(unquoted).join("\n  ")}`);
  } catch (e) {
    refuse(e.message);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

// --- the two sides ----------------------------------------------------------------------------
/** Only an address on this machine, and never the live producer's port. */
export function assertLoopback(url) {
  const u = new URL(url);
  if (u.protocol !== "http:" || !["127.0.0.1", "localhost"].includes(u.hostname) || u.username || u.password) throw new Error(`refusing ${url}: not this machine`);
  L.assertSafePort(u.port);
  return url;
}

/** One side's whole environment: nothing is inherited but PATH, and every path is a temp dir. */
export function sideEnv({ dir, work, port, stub }) {
  L.assertTempHome(work);
  assertLoopback(stub);
  assertLoopback(`http://127.0.0.1:${port}`);
  return {
    PATH: process.env.PATH,
    HOME: join(work, "home"),
    SURREAL_DATA_DIR: join(work, "db"),
    BUG_REPORT_INBOX_PATH: join(work, "inbox", "bug-reports.md"),
    ATTACHMENTS_DIR: join(work, "attachments"),
    LEPTOS_OUTPUT_NAME: "lol_team_companion",
    LEPTOS_SITE_ROOT: join(dir, "site"),
    LEPTOS_SITE_PKG_DIR: "pkg",
    LEPTOS_SITE_ADDR: `127.0.0.1:${port}`,
    LEPTOS_RELOAD_PORT: "3021",
    SESSION_SECRET: randomBytes(32).toString("hex"),
    COOKIE_SECURE: "false",
    RATE_LIMIT_MULTIPLIER: "100",
    RIOT_API_KEY: "RGAPI-ci-dummy",
    RIOT_API_BASE_URL: stub,
  };
}

const freePort = () =>
  new Promise((ok, no) => {
    const s = createServer();
    s.once("error", no);
    s.listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => (port === 7743 ? freePort().then(ok, no) : ok(port)));
    });
  });

/** Start a program with its output in a file. `stop` ends it; `done` is its exit code. */
function start(cmd, args, { env, cwd, log }) {
  const fd = openSync(log, "a");
  const child = spawn(cmd, args, { env, cwd, stdio: ["ignore", fd, fd] });
  closeSync(fd);
  const done = new Promise((r) => {
    child.once("error", () => r(-1));
    child.once("exit", (code) => r(code ?? -1));
  });
  const stop = async () => {
    child.kill("SIGTERM");
    if ((await Promise.race([done, wait(20_000).then(() => "late")])) === "late") child.kill("SIGKILL");
    await done;
  };
  return { done, stop };
}

const tail = (f, n = 40) => (existsSync(f) ? readFileSync(f, "utf8").split("\n").slice(-n).join("\n") : "");

async function answers(url, proc, ms) {
  let gone = false;
  proc.done.then(() => (gone = true));
  for (const end = Date.now() + ms; Date.now() < end && !gone; await wait(500)) {
    if (await fetch(url).then((r) => r.ok, () => false)) return true;
  }
  return false;
}

// --- one screenshot ---------------------------------------------------------------------------
async function signIn(page, base) {
  await page.goto(`${base}/auth/login`, { waitUntil: "load" });
  await page.waitForLoadState("networkidle", { timeout: CFG.idleTimeoutMs }).catch(() => {});
  await page.fill("input[name=email]", SEED_ACCOUNT.email);
  await page.fill("input[name=password]", SEED_ACCOUNT.password);
  await page.click("main button[type=submit]");
  await page.waitForURL((u) => new URL(u).pathname === "/", { timeout: CFG.readyTimeoutMs });
  // Home is loaded twice: by the server's redirect and by the hydrated page. Let the second one end.
  await page.waitForTimeout(1500);
  await page.waitForLoadState("networkidle", { timeout: CFG.idleTimeoutMs }).catch(() => {});
}

/** Open a page; a navigation still under way from the page before may interrupt the first try. */
async function open(page, url) {
  for (let i = 0; ; i++) {
    try {
      return await page.goto(url, { waitUntil: "load" });
    } catch (e) {
      if (i === 2 || !/interrupted by another navigation|ERR_ABORTED/.test(e.message)) throw e;
      await page.waitForTimeout(2000);
    }
  }
}

async function captureOnce(browser, base, surface, vp, now, allowed, outside) {
  const ctx = await browser.newContext(L.contextOptions(vp, CFG));
  try {
    await ctx.route(
      (url) => /^https?:$/.test(url.protocol) && !allowed.includes(url.origin),
      (route) => {
        outside.push(new URL(route.request().url()).hostname);
        return route.abort();
      },
    );
    const page = await ctx.newPage();
    page.on("websocket", (ws) => {
      const h = new URL(ws.url()).hostname;
      if (!["127.0.0.1", "localhost"].includes(h)) outside.push(h);
    });
    await page.clock.setFixedTime(new Date(now));
    if (surface.signin === "seed") {
      try {
        await signIn(page, base);
      } catch {
        return { ok: false, why: "sign-in failed" };
      }
    }
    const res = await open(page, base + surface.route);
    if (!res?.ok()) return { ok: false, why: `the page answered ${res?.status() ?? "nothing"}` };
    try {
      await page.waitForSelector(surface.ready, { state: "visible", timeout: CFG.readyTimeoutMs });
    } catch {
      return { ok: false, why: "ready selector not found" };
    }
    // The debug WASM bundle is large: the page is hydrated some time after the network is quiet.
    await page.waitForLoadState("networkidle", { timeout: CFG.idleTimeoutMs }).catch(() => {});
    await page.waitForTimeout(CFG.settleMs);
    for (const sel of surface.clicks ?? []) {
      try {
        await page.click(sel, { timeout: 5000 });
      } catch {
        return { ok: false, why: `click ${sel} failed` };
      }
      await page.waitForTimeout(500);
    }
    await page.evaluate(() => document.fonts.ready.then(() => true));
    const mask = [...CFG.masks, ...(surface.masks ?? [])].map((s) => page.locator(s));
    const shoot = async () => L.stripPng(await page.screenshot({ fullPage: false, animations: "disabled", caret: "hide", mask, maskColor: CFG.maskColor }));
    // Two equal pictures in a row: a late picture or line has arrived.
    let png = await shoot();
    for (let i = 0; i < 8; i++) {
      await page.waitForTimeout(500);
      const next = await shoot();
      const same = next.equals(png);
      png = next;
      if (same) return { ok: true, png };
    }
    return { ok: false, why: "the screen never came to rest" };
  } catch (e) {
    return { ok: false, why: `the capture failed (${String(e.message).split("\n")[0].slice(0, 120)})` };
  } finally {
    await ctx.close();
  }
}

/** One retry, as the e2e job gives its specs. */
async function capture(...a) {
  const first = await captureOnce(...a);
  return first.ok ? first : captureOnce(...a);
}

/** Start both sides, photograph every surface at every size, stop everything. */
async function captureBoth({ req, dirs, print }) {
  const built = (d) => !!d && ["lol_team_companion", "seed", "site"].every((n) => existsSync(join(d, n)));
  if (!built(dirs.new)) throw new Error("the head side was not built");
  const work = mkdtempSync(join(tmpdir(), "blind-pick-"));
  const running = [];
  const sides = {};
  const outside = [];
  let browser;
  try {
    const [stubPort, ...ports] = [await freePort(), await freePort(), await freePort()];
    const stub = `http://127.0.0.1:${stubPort}`;
    const names = ["old", "new"].filter((n) => built(dirs[n]));
    if (names.length < 2) print("base side: not built; its pairs are dropped");
    for (const [i, name] of names.entries()) {
      const w = join(work, name);
      for (const d of ["home", "inbox", "attachments"]) mkdirSync(join(w, d), { recursive: true });
      const dir = resolve(dirs[name]);
      sides[name] = { dir, w, log: join(w, "server.log"), base: `http://127.0.0.1:${ports[i]}`, env: sideEnv({ dir, work: w, port: ports[i], stub }) };
    }
    // Seeded before the stub runs, so the seed accounts stay unlinked and no sync starts on a visit;
    // both at once, because the seed data's times are relative to now.
    await Promise.all(
      Object.entries(sides).map(async ([name, s]) => {
        const code = await start(join(s.dir, "seed"), [], { env: s.env, cwd: s.w, log: join(s.w, "seed.log") }).done;
        if (code !== 0) s.failed = `the seed tool ended with ${code}`;
        if (s.failed) print(`${name === "old" ? "base" : "head"} side: ${s.failed}`);
      }),
    );
    const stubProc = start(process.execPath, [join(REPO, "e2e", "riot-stub.mjs"), String(stubPort)], { env: { PATH: process.env.PATH }, cwd: work, log: join(work, "stub.log") });
    running.push(stubProc);
    if (!(await answers(`${stub}/__stub/health`, stubProc, 20_000))) throw new Error("the Riot stub did not start");
    for (const [name, s] of Object.entries(sides)) {
      if (s.failed) continue;
      const proc = start(join(s.dir, "lol_team_companion"), [], { env: s.env, cwd: s.w, log: s.log });
      running.push(proc);
      if (await answers(`${s.base}/healthz`, proc, CFG.serverTimeoutMs)) continue;
      s.failed = "its server did not start";
      console.error(`[blind-pick] ${name === "old" ? "base" : "head"} side: ${s.failed}\n${tail(s.log)}`);
      print(`${name === "old" ? "base" : "head"} side: ${s.failed}`);
    }
    if (sides.new.failed) throw new Error("the head side does not run");
    if (sides.old?.failed) delete sides.old;

    const { chromium } = await import("@playwright/test");
    browser = await chromium.launch();
    const allowed = Object.values(sides).map((s) => s.base);
    const now = Date.now();
    const kept = [];
    const dropped = [];
    for (const s of req.surfaces) {
      for (const viewport of Object.keys(CFG.viewports)) {
        const shot = (side) => capture(browser, side.base, s, viewport, now, allowed, outside);
        const o = sides.old ? await shot(sides.old) : { ok: false, why: "not running" };
        const n = await shot(sides.new);
        const diff = o.ok && n.ok ? await L.diffFraction(browser, o.png, n.png) : null;
        const c = L.classifyPair({ oldOk: o.ok, newOk: n.ok, diffFrac: diff, threshold: CFG.diffThreshold, oldFailed: !sides.old });
        if (c.keep) kept.push({ surface: s.name, viewport, newPng: n.png, oldPng: o.png, diff });
        else dropped.push({ surface: s.name, viewport, why: c.why, diff, detail: [o.ok ? null : `base: ${o.why}`, n.ok ? null : `head: ${n.why}`].filter(Boolean).join("; ") });
      }
    }
    return { kept, dropped, outside: [...new Set(outside)] };
  } finally {
    await browser?.close().catch(() => {});
    for (const p of running.reverse()) await p.stop().catch(() => {});
    rmSync(work, { recursive: true, force: true, maxRetries: 5 });
    print(`disk: ${L.bytesOf(work)} bytes left behind`);
  }
}

// --- the round --------------------------------------------------------------------------------
const percent = (d) => (d === null || d === undefined ? "not compared" : `${(d * 100).toFixed(3)} % of pixels differ`);

/**
 * The whole run. `capture` is stood in for by the self-test.
 * @returns the exit code (see the header)
 */
export async function run({ request, root = REPO, dirs = {}, print = console.log, checkOnly = false }, { capture: take = captureBoth } = {}) {
  const lines = [];
  const say = (l) => {
    lines.push(l);
    print(l);
  };
  let req;
  let p;
  try {
    req = readRequest(request, root);
    p = pathsOf(req, root);
    if (existsSync(p.map)) refuse("a sealed key is already beside the round folder; a second run would draw new letters");
    rehearse(req, p);
    if (checkOnly) {
      print("the request is good and the rehearsed round is blind");
      return 0;
    }
    const free = L.freeBytes(tmpdir());
    say(`disk: ${(free / 1e9).toFixed(1)} GB free at start (floor ${(CFG.minFreeBytes / 1e9).toFixed(1)} GB)`);
    if (free < CFG.minFreeBytes) refuse("under the disk floor");
  } catch (e) {
    if (!(e instanceof Refusal)) throw e;
    print(`refused: ${e.message}`);
    return 2;
  }

  const card = join(p.out, "entry.json");
  const cardText = existsSync(card) ? readFileSync(card, "utf8") : null;
  const hadFolder = existsSync(p.out);
  const log = (result) => {
    const rel = relative(root, p.out);
    writeFileSync(
      p.log,
      [`# Blind pick log: ${req.mission} ${req.round}`, "", `- base: ${req.base}`, `- head: ${req.head}`, `- folder: ${rel}`, ...lines.map((l) => `- ${l[0].toUpperCase()}${l.slice(1)}`), "", `Result: ${result}`, ""].join("\n"),
    );
  };
  /** Nothing half-made stays: this repository is public. */
  const undo = () => {
    if (existsSync(p.out)) for (const n of readdirSync(p.out)) if (/^p\d+-[ab]\.png$/.test(n) || n === "pick.html") rmSync(join(p.out, n));
    if (cardText !== null) writeFileSync(card, cardText);
    else if (!hadFolder && existsSync(p.out) && readdirSync(p.out).length === 0) rmdirSync(p.out);
    rmSync(p.map, { force: true });
  };

  mkdirSync(dirname(p.out), { recursive: true });
  try {
    const { kept, dropped, outside } = await take({ req, dirs, print: say });
    for (const k of kept) say(`pair kept: ${k.viewport} · ${k.surface} (${percent(k.diff)})`);
    for (const d of dropped) say(`pair dropped: ${d.viewport} · ${d.surface}: ${d.why} (${percent(d.diff)}${d.detail ? `; ${d.detail}` : ""})`);
    say(`browser requests to another machine: ${outside.length ? outside.join(", ") : "none"}`);
    if (outside.length) throw new Error("the browser asked another machine for something");
    if (!kept.length) {
      // Only a comparison, or a base that has no such screen, may say there is nothing to pick.
      if (dropped.some((d) => ["could not render new", "could not render either side"].includes(d.why))) throw new Error("no pair was kept, and a screen did not come up on the head side");
      const why = `nothing to pick: ${[...new Set(dropped.map((d) => d.why))].join("; ")}`;
      print(why);
      log(`${why}. No folder, no key and no card were written.`);
      return 3;
    }
    const { files } = L.writeRound({
      outDir: p.out,
      mapPath: p.map,
      round: req.round,
      mission: req.mission,
      subject: req.subject,
      base: req.base,
      head: req.head,
      pairs: kept.map((k) => ({ surface: k.surface, viewport: k.viewport, atelier: null, newPng: k.newPng, oldPng: k.oldPng })),
      dropped: dropped.map(({ surface, viewport, why }) => ({ surface, viewport, why })),
      tokens: TOKENS,
    });
    say(`round folder: ${files.length - 1} pictures and pick.html; the sealed key is beside it`);
    const map = json(p.map);
    const blind = (what) => {
      const problems = L.leakCheck(p.out, { map });
      say(`leak check${what}: ${problems.length ? "FAIL" : "PASS"}`);
      if (problems.length) throw new Error(`the round is not blind:\n  ${problems.map(unquoted).join("\n  ")}`);
    };
    blind("");
    if (cardText !== null) {
      writeFileSync(card, JSON.stringify(L.mergePickIntoEntry(JSON.parse(cardText), map), null, 2) + "\n");
      say("card: the pick block is joined into entry.json");
      blind(" after the join");
    }
    log(`${kept.length} pair${kept.length === 1 ? "" : "s"} to pick, blind.`);
    return 0;
  } catch (e) {
    undo();
    say(`failed: ${e.message.split("\n")[0]}`);
    print(e.message);
    log("failed. No folder, no key and no card were written.");
    return 1;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const argv = process.argv.slice(2);
  const take = (k) => {
    const i = argv.indexOf(k);
    return i < 0 ? undefined : argv.splice(i, 2)[1];
  };
  const flag = (k) => {
    const i = argv.indexOf(k);
    return i >= 0 && argv.splice(i, 1).length === 1;
  };
  const dirs = { old: take("--old"), new: take("--new") };
  const [checkOnly, refs, paths] = [flag("--check"), flag("--refs"), flag("--paths")];
  if (argv.length !== 1 || argv[0].startsWith("-")) {
    console.error(`usage: ${basename(process.argv[1])} [--check | --refs | --paths | --old <dir> --new <dir>] <request.json>`);
    process.exit(2);
  }
  const request = resolve(argv[0]);
  if (refs || paths) {
    const r = readRequest(request);
    const p = pathsOf(r);
    console.log(refs ? `${r.base} ${r.head}` : [p.out, p.map, p.log].map((f) => relative(REPO, f)).join("\n"));
    process.exit(0);
  }
  process.exit(await run({ request, dirs, checkOnly }));
}
