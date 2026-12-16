#!/usr/bin/env node
// M345 — the blind pick's self-test. No build, no browser, no npm package: Node built-ins only.
//
//   node e2e/blind-pick/selftest.mjs [--parallax <clone>]
//
// What it proves:
//   - the copied core is parallax's library at the pinned commit, but for the two named
//     deviations, and behaves the same on the same input (the card join, pick.html, the round
//     folder and its key, the leak check with planted tells);
//   - the frozen tokens and the copied settings are parallax's;
//   - the driver refuses what it must, writes nothing when there is nothing to pick, and
//     puts the key where the parallax app looks for it;
//   - the finish step.
// The parity half reads parallax with `git archive` into a temp dir. Without a clone it is
// skipped and said so; the hashes in core.mjs's header are checked either way.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import * as L from "./core.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const COMMIT = "57d1717a";
const argv = process.argv.slice(2);
// beside this repository, whether this is the clone itself or a worktree in <repo>-wt/
const beside = [join(HERE, "../../../parallax"), join(HERE, "../../../../parallax")];
const PARALLAX = argv.includes("--parallax") ? argv[argv.indexOf("--parallax") + 1] : (beside.find((d) => existsSync(d)) ?? beside[0]);
const T = mkdtempSync(join(tmpdir(), "m345-selftest-"));
const sha = (b) => createHash("sha256").update(b).digest("hex");
const json = (f) => JSON.parse(readFileSync(f, "utf8"));
const read = (f) => readFileSync(f, "utf8");

let passed = 0;
const failed = [];
async function check(name, fn) {
  try {
    await fn();
    passed++;
    console.log(`ok    ${name}`);
  } catch (e) {
    failed.push(name);
    console.log(`FAIL  ${name}\n      ${String(e.stack ?? e).split("\n").slice(0, 8).join("\n      ")}`);
  }
}

/** The first module of the tool that is missing makes its checks fail, not the whole run. */
async function load(file) {
  try {
    return await import(pathToFileURL(join(HERE, file)).href);
  } catch (e) {
    return new Proxy({}, { get: (_, k) => (k === "then" ? undefined : () => { throw new Error(`${file}: ${e.message}`); }) });
  }
}
const D = await load("pick.mjs");
const F = await load("finish.mjs");
const TOKENS = json(join(HERE, "tokens.json")).tokens;
const CFG = json(join(HERE, "blind-pick.config.json"));

// --- the core's own header --------------------------------------------------------------------
const coreText = read(join(HERE, "core.mjs"));
const UNDO = [
  ["export function pickHtml(pairs, tokens) {", "export function pickHtml(pairs, tokens = houseTokens()) {"],
  ["  writeFileSync(html, pickHtml(visible, o.tokens));", "  writeFileSync(html, pickHtml(visible));"],
];
const blocks = [...coreText.matchAll(/^\/\/ >>> block (\d+) L(\d+)-(\d+)\n([\s\S]*?)^\/\/ <<< block \1$/gm)].map((m) => ({ n: m[1], from: +m[2], to: +m[3], text: m[4] }));
const original = (text) => UNDO.reduce((t, [ours, theirs]) => t.replace(ours, () => theirs), text);

await check("core: five blocks, each equal to its recorded hash once the two named lines are undone", () => {
  assert.equal(blocks.length, 5);
  for (const b of blocks) {
    const want = new RegExp(`block ${b.n}  L${b.from}-${b.to}  sha256 ([0-9a-f]{64})`).exec(coreText)?.[1];
    assert.ok(want, `block ${b.n} has no recorded hash`);
    assert.equal(sha(original(b.text)), want, `block ${b.n}`);
  }
  for (const [ours] of UNDO) assert.equal(coreText.split(ours).length, 2, `not exactly once: ${ours}`);
});
await check("core: between the blocks there are only comments and imports", () => {
  const rest = coreText.replace(/^\/\/ >>> block (\d+)[\s\S]*?^\/\/ <<< block \1$/gm, "").split("\n");
  for (const l of rest) assert.match(l, /^$|^\/\/|^import \{[^}]+\} from "node:[a-z_]+";$/);
});

// --- parity with parallax ---------------------------------------------------------------------
const { tiny } = D;
const PNG = (n) => tiny(n);
/** The same round written by one copy of the library, with fixed letters and time. */
function round(lib, dir, { name = "Match Day", seq = [0, 1], mtime = new Date(1_700_000_000_000) } = {}) {
  let i = 0;
  const out = join(dir, "publish-round-r1");
  const pairs = ["phone", "desk"].map((viewport, k) => ({ surface: name, viewport, atelier: null, newPng: PNG(10 + k), oldPng: PNG(20 + k) }));
  const r = lib.writeRound({ outDir: out, mapPath: join(dir, "pick-map-r1.json"), round: "r1", mission: "M9", subject: "M9-x", base: "a".repeat(40), head: "b".repeat(40), pairs, dropped: [], rng: () => seq[i++], mtime, tokens: TOKENS });
  return { out, map: r.map, key: join(dir, "pick-map-r1.json") };
}
const snapshot = (dir) => readdirSync(dir).sort().map((n) => [n, sha(readFileSync(join(dir, n))), statSync(join(dir, n)).mtimeMs]);
const CARD = { id: "m9-r1", title: "Match Day: which one?", date: "2026-12-16", mission: "M9-x", status: "open", summary: "Two pictures of one screen.", questions: [], suggested: [], links: [] };

const haveParallax = spawnSync("git", ["-C", PARALLAX, "cat-file", "-e", `${COMMIT}^{commit}`]).status === 0;
if (!haveParallax) console.log(`skip  parity: no parallax clone with ${COMMIT} at hand (--parallax <clone>)`);
else {
  const ref = join(T, "parallax-ref");
  mkdirSync(ref);
  execFileSync("bash", ["-c", 'set -o pipefail; git -C "$1" archive "$2" -- app/test/lib app/test/blind-pair.config.json app/m181/candidates/synthesis/tokens.css app/src/role-tokens.css src/blind-pick.ts | tar -x -C "$3"', "_", PARALLAX, COMMIT, ref]);
  const srcFile = join(ref, "app/test/lib/blind-pair-lib.mjs");
  const P = await import(pathToFileURL(srcFile).href);
  const two = (name) => ["theirs", "ours"].map((s) => { const d = join(T, `${name}-${s}`); mkdirSync(d); return d; });

  await check("parity: every block is the source's own lines at the pinned commit", () => {
    const lines = read(srcFile).split("\n");
    for (const b of blocks) assert.equal(original(b.text), lines.slice(b.from - 1, b.to).join("\n") + "\n", `block ${b.n}`);
  });
  await check("parity: tokens.json is houseTokens()", () => assert.deepEqual(TOKENS, P.houseTokens()));
  await check("parity: the copied settings are parallax's", () => {
    const theirs = json(join(ref, "app/test/blind-pair.config.json"));
    for (const k of ["viewports", "theme", "maxSurfaces", "diffThreshold", "maskColor"]) assert.deepEqual(CFG[k], theirs[k], k);
  });
  await check("parity: letters and keep or drop", () => {
    for (const seq of [[0, 1, 1], [1, 0, 0]]) {
      const rng = () => { let i = 0; return () => seq[i++]; };
      assert.deepEqual(L.assignLetters(3, rng()), P.assignLetters(3, rng()));
    }
    for (const oldOk of [true, false]) for (const newOk of [true, false]) for (const diffFrac of [null, 0, 0.0009, 0.001, 1]) for (const oldFailed of [true, false]) {
      const o = { oldOk, newOk, diffFrac, threshold: CFG.diffThreshold, oldFailed };
      assert.deepEqual(L.classifyPair(o), P.classifyPair(o));
    }
  });
  await check("parity: PNG hygiene", () => {
    const withText = textChunk(PNG(3));
    assert.deepEqual(L.pngChunks(withText), P.pngChunks(withText));
    assert.ok(L.stripPng(withText).equals(P.stripPng(withText)));
    assert.ok(!L.pngChunks(L.stripPng(withText)).some((c) => c.type === "tEXt"));
  });
  await check("parity: pick.html", () => {
    const pairs = [{ k: 1, surface: "My games & <more>", viewport: "phone", width: 780, height: 1688 }];
    assert.equal(L.pickHtml(pairs, TOKENS), P.pickHtml(pairs));
    assert.equal(L.pickHtml(pairs, TOKENS), P.pickHtml(pairs, TOKENS));
  });
  await check("parity: the round folder and its key, both orders", () => {
    for (const seq of [[0, 1], [1, 0]]) {
      const [a, b] = two(`round-${seq.join("")}`);
      const [x, y] = [round(P, a, { seq }), round(L, b, { seq })];
      assert.deepEqual(snapshot(y.out), snapshot(x.out));
      assert.equal(read(y.key), read(x.key));
    }
  });
  await check("parity: the card join", () => {
    const { map } = round(L, two("join")[1]);
    const cards = [
      CARD,
      { ...CARD, questions: [{ text: "One more thing?", kind: "free", chips: [{ label: "Yes", consequence: "x" }] }, "A plain question"], suggested: [], kind: ["ruling"], yes: [], links: [{ label: "x (context)", href: "/app/previews/m9-r1/x.html" }, { label: "y", href: "/app/previews/m9-r1/pick.html" }] },
    ];
    for (const c of cards) assert.equal(JSON.stringify(L.mergePickIntoEntry(c, map)), JSON.stringify(P.mergePickIntoEntry(c, map)));
    for (const c of [{ ...CARD, kind: ["merge"] }, { ...CARD, questions: [{ text: "Land?", kind: "merge" }] }, { ...CARD, pick: {} }]) {
      let want;
      assert.throws(() => P.mergePickIntoEntry(c, map), (e) => ((want = e.message), true));
      assert.throws(() => L.mergePickIntoEntry(c, map), { message: want });
    }
  });
  await check("parity: the leak check, clean and with every planted tell", () => {
    const plants = {
      clean: () => {},
      "a letter beside a side word": (o) => writeFileSync(join(o.out, "note.md"), "A is the newer one"),
      "the key inside the folder": (o) => cpSync(o.key, join(o.out, "pick-map-r1.json")),
      "a value of the key": (o) => writeFileSync(join(o.out, "x.json"), JSON.stringify({ a: o.map.pairs[0].a })),
      "a text chunk in a picture": (o) => writeFileSync(join(o.out, "p1-a.png"), textChunk(readFileSync(join(o.out, "p1-a.png")))),
      "two times": (o) => utimesSync(join(o.out, "p1-b.png"), new Date(1e12), new Date(1e12)),
      "a lone capital in a screen's name, after the join": (o) => writeFileSync(join(o.out, "entry.json"), JSON.stringify(L.mergePickIntoEntry({ ...CARD, title: "A new page" }, o.map), null, 2)),
      "a missing picture": (o) => rmSync(join(o.out, "p2-a.png")),
      "a picture named by side": (o) => cpSync(join(o.out, "p1-a.png"), join(o.out, "p1-new.png")),
      "alt text that is no letter": (o) => writeFileSync(join(o.out, "pick.html"), read(join(o.out, "pick.html")).replace('alt="A"', 'alt="today"')),
    };
    for (const [name, plant] of Object.entries(plants)) {
      const o = round(L, two(`leak-${sha(name).slice(0, 8)}`)[1]);
      plant(o);
      for (const opt of [{ map: o.map }, {}]) assert.deepEqual(L.leakCheck(o.out, opt), P.leakCheck(o.out, opt), name);
      const n = L.leakCheck(o.out, { map: o.map }).length;
      assert.equal(n === 0, name === "clean", `${name}: ${n} problem(s)`);
    }
  });
  await check("the key's path is the one the parallax app reads", () => {
    const ts = read(join(ref, "src/blind-pick.ts"));
    assert.ok(ts.includes('path.join(".planning", "missions", missionNo, `pick-map-${round}.json`)'), "the app's rule changed");
    for (const [mission, r] of [["M345", "r1"], ["M7", "r12"]]) {
      const p = D.pathsOf({ mission, round: r }, "/repo");
      assert.equal(p.map, join("/repo", ".planning", "missions", mission, `pick-map-${r}.json`));
      assert.equal(p.out, join("/repo", ".planning", "missions", mission, `publish-round-${r}`));
    }
  });
}

/** A PNG with a text chunk after its header. */
function textChunk(buf) {
  const c = L.pngChunks(buf);
  const at = c[0].end;
  const data = Buffer.from("Comment\0new side");
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  return Buffer.concat([buf.subarray(0, at), len, Buffer.from("tEXt"), data, Buffer.alloc(4), buf.subarray(at)]);
}

await check("letters: both orders occur over 40 seeded runs, and the same seed gives the same letters", () => {
  const seeded = (s) => () => (s = (s * 1103515245 + 12345) & 0x7fffffff, (s >> 16) & 1);
  const draws = Array.from({ length: 40 }, (_, s) => L.assignLetters(1, seeded(s + 1))[0]);
  assert.deepEqual([...new Set(draws)].sort(), ["new", "old"]);
  assert.deepEqual(L.assignLetters(8, seeded(5)), L.assignLetters(8, seeded(5)));
});

// --- the driver, with the capture stood in for ------------------------------------------------
const REQ = { v: "pick-request/1", mission: "M9", round: "r1", subject: "M9-x", surfaces: [{ name: "Match Day", route: "/", ready: "main", signin: "seed" }] };
let nRepo = 0;
/** A small repository with two commits and one request file. */
function repo(req = {}, entry) {
  const root = join(T, `repo-${++nRepo}`);
  const dir = join(root, ".planning/missions/M9");
  mkdirSync(dir, { recursive: true });
  const git = (...a) => execFileSync("git", ["-C", root, "-c", "user.name=t", "-c", "user.email=t@t.invalid", ...a], { encoding: "utf8" }).trim();
  git("init", "-q");
  git("commit", "-q", "--allow-empty", "-m", "one");
  const base = git("rev-parse", "HEAD");
  git("commit", "-q", "--allow-empty", "-m", "two");
  const head = git("rev-parse", "HEAD");
  const r = { ...REQ, base, head, ...req };
  const file = join(dir, `pick-request-${r.round}.json`);
  writeFileSync(file, JSON.stringify(r));
  if (entry) {
    mkdirSync(join(dir, "publish-round-r1"));
    writeFileSync(join(dir, "publish-round-r1/entry.json"), JSON.stringify(entry));
  }
  return { root, dir, file, base, head };
}
const kept = (viewport, n) => ({ surface: "Match Day", viewport, newPng: PNG(n), oldPng: PNG(n + 1), diff: 0.25 });
const bothKept = async () => ({ kept: [kept("phone", 1), kept("desk", 5)], dropped: [], outside: [] });
const noneKept = async () => ({ kept: [], dropped: ["phone", "desk"].map((viewport) => ({ surface: "Match Day", viewport, why: "no visible change", diff: 0 })), outside: [] });
const run = async (r, capture, extra = {}) => {
  const lines = [];
  const code = await D.run({ request: r.file, root: r.root, print: (l) => lines.push(l), ...extra }, { capture });
  return { code, text: lines.join("\n") };
};
const never = async () => { throw new Error("captured although it should have refused"); };

await check("driver: a round is written, blind, with the key beside it and a log that names no letter", async () => {
  const r = repo({}, CARD);
  const { code, text } = await run(r, bothKept);
  assert.equal(code, 0, text);
  const out = join(r.dir, "publish-round-r1");
  assert.deepEqual(readdirSync(out).sort(), ["entry.json", "p1-a.png", "p1-b.png", "p2-a.png", "p2-b.png", "pick.html"]);
  assert.ok(existsSync(join(r.dir, "pick-map-r1.json")));
  const e = json(join(out, "entry.json"));
  assert.equal(e.pick.pairs.length, 2);
  assert.equal(e.pick.base, r.base);
  assert.equal(e.links[0].href, "/app/previews/m9-r1/pick.html");
  const log = read(join(r.dir, "pick-log-r1.md"));
  assert.match(log, /Leak check: PASS/);
  for (const t of [log, text]) {
    assert.doesNotMatch(t, /(?<![\w])[AB](?![\w])|\bp\d+-[ab]\b|['"][abAB]['"]/, "a letter is named");
    assert.deepEqual(L.leakHits(t), []);
  }
});
await check("driver: without a card yet, the folder holds the pictures and pick.html only", async () => {
  const r = repo();
  assert.equal((await run(r, bothKept)).code, 0);
  assert.deepEqual(readdirSync(join(r.dir, "publish-round-r1")).sort(), ["p1-a.png", "p1-b.png", "p2-a.png", "p2-b.png", "pick.html"]);
});
await check("driver: nothing to pick writes no folder, no key and no card, and exits 3", async () => {
  const r = repo();
  const { code, text } = await run(r, noneKept);
  assert.equal(code, 3);
  assert.match(text, /nothing to pick: /);
  assert.match(text, /no visible change/);
  assert.deepEqual(readdirSync(r.dir).sort(), ["pick-log-r1.md", "pick-request-r1.json"]);
  const withCard = repo({}, CARD);
  assert.equal((await run(withCard, noneKept)).code, 3);
  assert.deepEqual(json(join(withCard.dir, "publish-round-r1/entry.json")), CARD);
});
await check("driver: a key already beside the folder refuses before any capture", async () => {
  const r = repo();
  writeFileSync(join(r.dir, "pick-map-r1.json"), "{}");
  const { code, text } = await run(r, never);
  assert.equal(code, 2);
  assert.match(text, /already/);
  assert.ok(!existsSync(join(r.dir, "publish-round-r1")));
});
await check("driver: a request to another host fails the run and leaves no round", async () => {
  const r = repo({}, CARD);
  const { code } = await run(r, async () => ({ ...(await bothKept()), outside: ["cdn.example.com"] }));
  assert.equal(code, 1);
  assert.deepEqual(readdirSync(join(r.dir, "publish-round-r1")), ["entry.json"]);
  assert.ok(!existsSync(join(r.dir, "pick-map-r1.json")));
  assert.deepEqual(json(join(r.dir, "publish-round-r1/entry.json")), CARD);
});
await check("driver: a head that could not be built fails the run, a base that could not drops its pairs", async () => {
  const r = repo();
  const err = Object.assign(new Error("the head side was not built"), {});
  assert.equal((await run(r, async () => { throw err; })).code, 1);
  const dropped = { kept: [], dropped: [{ surface: "Match Day", viewport: "phone", why: L.classifyPair({ oldFailed: true }).why, diff: null }], outside: [] };
  const got = await run(r, async () => dropped);
  assert.equal(got.code, 3);
  assert.match(got.text, /could not render old/);
});
await check("driver: a screen the head cannot show is a failure, never a quiet \"nothing to pick\"", async () => {
  for (const o of [{ oldOk: false, newOk: false }, { oldOk: true, newOk: false }]) {
    const why = L.classifyPair({ ...o, diffFrac: null, threshold: CFG.diffThreshold }).why;
    const r = repo({}, CARD);
    const got = await run(r, async () => ({ ...(await noneKept()), dropped: [...(await noneKept()).dropped, { surface: "Profile", viewport: "phone", why, diff: null, detail: "head: sign-in failed" }] }));
    assert.equal(got.code, 1, why);
    const log = read(join(r.dir, "pick-log-r1.md"));
    assert.match(log, /Result: failed/);
    assert.match(log, /sign-in failed/);
  }
});
await check("driver: malformed requests are refused", async () => {
  const s = REQ.surfaces[0];
  const bad = {
    "another version": ["pick-request/1", { v: "pick-request/2" }],
    "a mission that is not the folder's": ["the request must be", { mission: "M8" }],
    "a ref that is no sha": ["base is not a commit sha", { base: "main; rm -rf /" }],
    "a sha that is not here": ["no commit", { base: "c".repeat(40) }],
    "an out folder outside the mission": ["out is not a folder inside", { out: ".planning/missions/M9/../M8/x" }],
    "an absolute out folder": ["out is not a path inside", { out: "/tmp/x" }],
    "the mission folder itself as out": ["out is not a folder inside", { out: ".planning/missions/M9" }],
    "no surface": ["1 to 2 are captured", { surfaces: [] }],
    "three surfaces": ["1 to 2 are captured", { surfaces: [s, { ...s, name: "Two" }, { ...s, name: "Three" }] }],
    "two surfaces of one name": ["one name", { surfaces: [s, s] }],
    "a full address as route": ["route is not a path", { surfaces: [{ ...s, route: "https://example.com/" }] }],
    "a route to another host": ["route is not a path", { surfaces: [{ ...s, route: "//example.com/" }] }],
    "a route that a browser reads as another host": ["route is not a path", { surfaces: [{ ...s, route: "/\\example.com" }] }],
    "an unknown sign-in": ["signin is", { surfaces: [{ ...s, signin: "admin" }] }],
    "an unknown key": ["unknown key", { surfaces: [{ ...s, theme: "light" }] }],
    "a side word in a name": ["side word", { surfaces: [{ ...s, name: "New home" }] }],
    "a lone capital in a name": ["side word", { surfaces: [{ ...s, name: "Plan B" }] }],
  };
  for (const [name, [why, patch]] of Object.entries(bad)) {
    const r = repo(patch);
    const { code, text } = await run(r, never);
    assert.equal(code, 2, name);
    assert.ok(text.startsWith("refused: ") && text.includes(why), `${name}: ${text}`);
    assert.ok(!existsSync(join(r.dir, "publish-round-r1")), name);
  }
});
await check("driver: the rehearsal refuses a card whose words leak, before any capture", async () => {
  const r = repo({}, { ...CARD, title: "A new Match Day" });
  const { code, text } = await run(r, never);
  assert.equal(code, 2, text);
  assert.deepEqual(readdirSync(join(r.dir, "publish-round-r1")), ["entry.json"]);
});
await check("driver: a card with a merge question is refused before any capture", async () => {
  const r = repo({}, { ...CARD, questions: [{ text: "Land?", kind: "merge" }], kind: ["merge"] });
  assert.equal((await run(r, never)).code, 2);
});
await check("guards: port 7743, a data dir outside the temp dir, an address off this machine", () => {
  assert.throws(() => L.assertSafePort(7743), /7743/);
  assert.throws(() => D.assertLoopback("http://127.0.0.1:7743"), /7743/);
  for (const u of ["http://192.0.2.7:3020", "https://app.team-companion.eu", "http://localhost.example.com:1", "http://0.0.0.0:3020", "http://127.0.0.1@example.com/"]) assert.throws(() => D.assertLoopback(u), /not this machine/, u);
  assert.equal(D.assertLoopback("http://127.0.0.1:3020"), "http://127.0.0.1:3020");
  for (const d of [join(HERE, "data"), "/", tmpdir()]) assert.throws(() => D.sideEnv({ dir: T, work: d, port: 3020, stub: "http://127.0.0.1:3999" }), /not a temp dir/, d);
  const env = D.sideEnv({ dir: T, work: join(T, "work"), port: 3020, stub: "http://127.0.0.1:3999" });
  assert.ok(env.SURREAL_DATA_DIR.startsWith(T));
  assert.equal(env.GITHUB_TOKEN, undefined);
  assert.throws(() => D.sideEnv({ dir: T, work: join(T, "work"), port: 7743, stub: "http://127.0.0.1:3999" }), /7743/);
  assert.throws(() => D.sideEnv({ dir: T, work: join(T, "work"), port: 3020, stub: "https://euw1.api.riotgames.com" }), /not this machine/);
});

// --- the finish step ----------------------------------------------------------------------------
const fin = (dir, o = {}) => {
  const lines = [];
  const code = F.finish(dir, { print: (l) => lines.push(l), ...o });
  return { code, text: lines.join("\n") };
};
/** A round as it looks after a checkout: every file with a time of its own. */
async function pulled(entry) {
  const r = repo();
  assert.equal((await run(r, bothKept)).code, 0);
  const out = join(r.dir, "publish-round-r1");
  readdirSync(out).forEach((n, i) => utimesSync(join(out, n), new Date(1e12 + i * 9000), new Date(1e12 + i * 9000)));
  if (entry) writeFileSync(join(out, "entry.json"), JSON.stringify(entry));
  return { ...r, out };
}
await check("finish: one time on every picture and pick.html, the card joined, PASS", async () => {
  const r = await pulled(CARD);
  const { code, text } = fin(r.out);
  assert.equal(code, 0, text);
  assert.match(text, /leak check: PASS/);
  assert.doesNotMatch(text, /(?<![\w])[AB](?![\w])|\bp\d+-[ab]\b/);
  const times = readdirSync(r.out).filter((n) => /png$|pick\.html$/.test(n)).map((n) => statSync(join(r.out, n)).mtimeMs);
  assert.equal(new Set(times).size, 1);
  assert.equal(json(join(r.out, "entry.json")).pick.round, "r1");
  const again = read(join(r.out, "entry.json"));
  assert.equal(fin(r.out).code, 0);
  assert.equal(read(join(r.out, "entry.json")), again, "a second run changes the card");
});
await check("finish: without a key beside the folder it refuses", async () => {
  const r = await pulled();
  rmSync(join(r.dir, "pick-map-r1.json"));
  assert.equal(fin(r.out).code, 2);
});
await check("finish: pictures that are not the key's fail, and the words never show the key", async () => {
  const r = await pulled(CARD);
  writeFileSync(join(r.out, "p1-a.png"), PNG(77));
  const { code, text } = fin(r.out);
  assert.equal(code, 1);
  assert.doesNotMatch(text, /p1-a/);
});
await check("finish: a card that leaks after the join fails, stays unjoined, and the key is not quoted", async () => {
  const r = await pulled({ ...CARD, title: "A new Match Day" });
  const { code, text } = fin(r.out);
  assert.equal(code, 1);
  assert.match(text, /leak check: FAIL/);
  assert.equal(json(join(r.out, "entry.json")).pick, undefined);
  assert.doesNotMatch(text, /"[ab]"/);
});
await check("finish: a report in the folder fails", async () => {
  const r = await pulled(CARD);
  writeFileSync(join(r.out, "REPORT-R1.md"), "x");
  assert.equal(fin(r.out).code, 1);
});
await check("finish: a copy of the folder under another name takes --round", async () => {
  const r = await pulled(CARD);
  const copy = join(r.dir, "card-x");
  cpSync(r.out, copy, { recursive: true });
  assert.equal(fin(copy).code, 2);
  assert.equal(fin(copy, { round: "r1" }).code, 0);
  assert.equal(basename(copy), "card-x");
});

rmSync(T, { recursive: true, force: true });
console.log(`\n${passed} passed, ${failed.length} failed${haveParallax ? "" : " (parity skipped)"}`);
process.exit(failed.length ? 1 : 0);
