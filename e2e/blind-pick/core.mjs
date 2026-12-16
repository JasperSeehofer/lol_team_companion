// M345 — the blind pick's core, copied from parallax (M256). Do not edit the blocks:
// a change is made in parallax first and copied here by a new round.
//
// Provenance
//   repository  manyfold-works/parallax
//   path        app/test/lib/blind-pair-lib.mjs
//   commit      57d1717a
//   (sha256 is of the source lines, each with its newline)
//   block 1  L46-133  sha256 6dc158d80aced17785dc14f13557e8244935598f4acf95cb30829f66e57ba230  guards, letters, PNG hygiene
//   block 2  L212-223  sha256 8798b174a012b5e1360155cc0d1855dac829c5f852d7c2b7ee3f66dafe850bd5  contextOptions
//   block 3  L266-303  sha256 8be330d4c2e0b2cf21c9d0704c364d7017c7ec17e786d7fb2ab4d9c6e1d8e191  diffFraction
//   block 4  L305-312  sha256 134f1ff8e4451b3bdae4a0f13ad5d7c03eb0c16b49449bc09feace8f9afa7b6d  pairTitle
//   block 5  L360-662  sha256 b945ccb9c73e1086d0b01e5d6626d2b2ed91b34709b1da5f20477326654aaa35  pick.html, writeRound, the pick block, the leak check
//
// Two deviations, and nothing else inside the blocks:
//   1. the source's imports of ./temp-build.mjs and ./tmp.mjs are gone (parallax's
//      build and temp-dir helpers; none of the copied blocks uses them);
//   2. pickHtml has no houseTokens() default: its tokens are passed in. That is two
//      changed lines in block 5, pickHtml's signature and its one call in writeRound
//      (`o.tokens`). The values are frozen in tokens.json.
// e2e/blind-pick/selftest.mjs undoes the two lines and compares every block with the
// hashes above and, where a parallax clone is at hand, with the source itself.
import { spawnSync } from "node:child_process";
import { createHash, randomInt } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, statfsSync, utimesSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { basename, dirname, join, relative, resolve, sep } from "node:path";

// >>> block 1 L46-133
// ---------------------------------------------------------------------------
// Guards
// ---------------------------------------------------------------------------
/** The live producer's port is never contacted, never used. */
export function assertSafePort(port) {
  if (Number(port) === 7743) throw new Error("refusing port 7743 (the live producer)");
  return port;
}

/** A producer HOME must be a temp dir under the OS tmpdir, never the real home. */
export function assertTempHome(home) {
  const real = (p) => {
    try {
      return realpathSync(p);
    } catch {
      return resolve(p);
    }
  };
  const h = real(home);
  const t = real(tmpdir());
  const me = real(homedir());
  if (h === me || !(h + sep).startsWith(t + sep) || h === t) throw new Error(`refusing HOME ${home}: not a temp dir under ${t}`);
  return home;
}

/** Free bytes on the filesystem holding `dir`. */
export function freeBytes(dir = tmpdir()) {
  const s = statfsSync(dir);
  return Number(s.bavail) * Number(s.bsize);
}

export function bytesOf(p) {
  if (!existsSync(p)) return 0;
  const out = spawnSync("du", ["-sb", p], { encoding: "utf8" });
  return Number(String(out.stdout).split(/\s+/)[0]) || 0;
}

// ---------------------------------------------------------------------------
// Letters
// ---------------------------------------------------------------------------
/** For each of n pairs: which side carries the letter A ("new" | "old"). rng(2) → 0|1. */
export function assignLetters(n, rng = (k) => randomInt(k)) {
  const out = [];
  for (let i = 0; i < n; i++) out.push(rng(2) === 0 ? "new" : "old");
  return out;
}

/** Keep or drop a captured pair. Never fakes one. */
export function classifyPair({ oldOk, newOk, diffFrac, threshold, oldFailed = false }) {
  if (oldFailed) return { keep: false, why: "could not render old" };
  if (!newOk && !oldOk) return { keep: false, why: "could not render either side" };
  if (!newOk) return { keep: false, why: "could not render new" };
  if (!oldOk) return { keep: false, why: "new surface, nothing to compare" };
  if (diffFrac === null || diffFrac === undefined) return { keep: false, why: "could not compare" };
  if (diffFrac < threshold) return { keep: false, why: "no visible change" };
  return { keep: true, why: null };
}

// ---------------------------------------------------------------------------
// PNG hygiene
// ---------------------------------------------------------------------------
const PNG_SIG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const KEEP_CHUNKS = new Set(["IHDR", "PLTE", "IDAT", "IEND"]);

/** List a PNG's chunk types. */
export function pngChunks(buf) {
  if (!buf.subarray(0, 8).equals(PNG_SIG)) throw new Error("not a PNG");
  const out = [];
  let o = 8;
  while (o + 8 <= buf.length) {
    const len = buf.readUInt32BE(o);
    const type = buf.toString("latin1", o + 4, o + 8);
    out.push({ type, start: o, end: o + 12 + len });
    o += 12 + len;
    if (type === "IEND") break;
  }
  return out;
}

/** Only the critical chunks: no text, no time, no EXIF, no colour profile. */
export function stripPng(buf) {
  const keep = pngChunks(buf).filter((c) => KEEP_CHUNKS.has(c.type));
  return Buffer.concat([PNG_SIG, ...keep.map((c) => buf.subarray(c.start, c.end))]);
}

export function pngSize(buf) {
  return { width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
}
// <<< block 1

// >>> block 2 L212-223
export function contextOptions(vp, cfg) {
  const v = cfg.viewports[vp];
  if (!v) throw new Error(`unknown viewport ${vp}`);
  return {
    viewport: { width: v.width, height: v.height },
    deviceScaleFactor: v.deviceScaleFactor ?? 1,
    ...(v.isMobile ? { isMobile: true } : {}),
    ...(v.hasTouch ? { hasTouch: true } : {}),
    colorScheme: cfg.theme === "light" ? "light" : "dark",
    reducedMotion: "reduce",
  };
}
// <<< block 2

// >>> block 3 L266-303
/** Fraction of differing pixels between two PNGs (1 when sizes differ), computed in the browser. */
export async function diffFraction(browser, a, b) {
  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  try {
    return await page.evaluate(
      async ([ab, bb]) => {
        const load = (b64) =>
          new Promise((res, rej) => {
            const i = new Image();
            i.onload = () => res(i);
            i.onerror = rej;
            i.src = "data:image/png;base64," + b64;
          });
        const [ia, ib] = await Promise.all([load(ab), load(bb)]);
        if (ia.naturalWidth !== ib.naturalWidth || ia.naturalHeight !== ib.naturalHeight) return 1;
        const w = ia.naturalWidth;
        const h = ia.naturalHeight;
        const px = (img) => {
          const c = document.createElement("canvas");
          c.width = w;
          c.height = h;
          const g = c.getContext("2d", { willReadFrequently: true });
          g.drawImage(img, 0, 0);
          return g.getImageData(0, 0, w, h).data;
        };
        const da = px(ia);
        const db = px(ib);
        let n = 0;
        for (let i = 0; i < da.length; i += 4) if (da[i] !== db[i] || da[i + 1] !== db[i + 1] || da[i + 2] !== db[i + 2] || da[i + 3] !== db[i + 3]) n++;
        return n / (w * h);
      },
      [a.toString("base64"), b.toString("base64")],
    );
  } finally {
    await ctx.close();
  }
}
// <<< block 3

// >>> block 4 L305-312
// ---------------------------------------------------------------------------
// The round folder
// ---------------------------------------------------------------------------
const VP_WORD = { phone: "Phone", desk: "Desk" };
export function pairTitle(p) {
  return `${VP_WORD[p.viewport] ?? p.viewport} · ${p.surface}`;
}

// <<< block 4

// >>> block 5 L360-662
function esc(s) {
  return String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
}

/** The static pick page: letters only, A first in every pair, alt "A"/"B".
 * Two columns at every width (the pair is seen together, phone too); the
 * letter sits above its image; each image is capped to the viewport (inside
 * the viewer's iframe, vh is the frame's height) and opens full size in a new
 * tab (the sandbox allows popups), never inside the frame. One rule for both
 * images, so a pair always renders at the same size. */
export function pickHtml(pairs, tokens) {
  const vars = Object.entries(tokens)
    .map(([k, v]) => `${k}: ${v};`)
    .join(" ");
  const fig = (p, l) =>
    `<figure><figcaption>${l.toUpperCase()}</figcaption><a href="p${p.k}-${l}.png" target="_blank" rel="noopener"><img src="p${p.k}-${l}.png" alt="${l.toUpperCase()}" width="${p.width}" height="${p.height}"></a></figure>`;
  const sections = pairs
    .map(
      (p) => `  <section class="pair" aria-labelledby="h${p.k}">
    <h2 id="h${p.k}">${esc(pairTitle(p))}</h2>
    <div class="row">
      ${fig(p, "a")}
      ${fig(p, "b")}
    </div>
  </section>`,
    )
    .join("\n");
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="dark">
<title>Pick blind</title>
<style>
  :root { ${vars} color-scheme: dark; }
  * { box-sizing: border-box; }
  body { margin: 0; background: var(--ground); color: var(--text); font: 16px/1.45 "Fira Sans", system-ui, -apple-system, "Segoe UI", sans-serif; }
  main { max-width: 120rem; margin: 0 auto; padding: .75rem .75rem 2rem; }
  h1 { font-size: 1rem; font-weight: 600; margin: 0; }
  .lede { color: var(--text-2); font-size: .875rem; margin: .125rem 0 .5rem; max-width: 60ch; }
  .pair { border-top: 1px solid var(--line); padding-top: .5rem; margin-top: .5rem; }
  h2 { font-size: .9375rem; font-weight: 600; margin: 0 0 .375rem; }
  .row { display: grid; grid-template-columns: 1fr 1fr; gap: .5rem; align-items: start; }
  @media (min-width: 48rem) { .row { gap: 1.25rem; } }
  figure { margin: 0; min-width: 0; }
  figcaption { font-size: 1.125rem; font-weight: 700; text-align: center; padding-bottom: .25rem; }
  figure a { display: block; width: fit-content; max-width: 100%; margin-inline: auto; border: 1px solid var(--line-control); border-radius: 4px; overflow: hidden; }
  figure a:focus-visible { outline: 2px solid var(--focus); outline-offset: 3px; }
  img { display: block; max-width: 100%; max-height: calc(100vh - 6.5rem); width: auto; height: auto; }
</style>
</head>
<body>
<main>
  <h1>Pick blind</h1>
  <p class="lede">Tap a screen to open it full size. Letters are revealed
  once you send; the order of the two is random for each pair.</p>
${sections}
</main>
</body>
</html>
`;
}

/** Remove the files a previous run of this harness wrote into the round folder. */
function clearRound(outDir) {
  if (!existsSync(outDir)) return;
  for (const n of readdirSync(outDir)) if (/^p\d+-[ab]\.png$/.test(n) || n === "pick.html") rmSync(join(outDir, n), { force: true });
}

/**
 * Write the kept pairs: images in letter order, pick.html, one mtime for all,
 * and the sealed map beside (never inside) the round folder.
 * @param {{outDir:string, mapPath:string, round:string, mission:string, subject:string, base:string, head:string,
 *   pairs:{surface:string, viewport:string, atelier?:string, newPng:Buffer, oldPng:Buffer}[], dropped:object[], rng?:Function, mtime?:Date}} o
 */
export function writeRound(o) {
  const outDir = resolve(o.outDir);
  const mapPath = resolve(o.mapPath);
  if ((mapPath + sep).startsWith(outDir + sep)) throw new Error("the sealed map must sit beside the round folder, never inside it");
  mkdirSync(outDir, { recursive: true });
  clearRound(outDir);
  const sides = assignLetters(o.pairs.length, o.rng);
  const mtime = o.mtime ?? new Date(Math.floor(Date.now() / 1000) * 1000);
  const written = [];
  const mapPairs = [];
  o.pairs.forEach((p, i) => {
    const k = i + 1;
    const aIsNew = sides[i] === "new";
    const A = stripPng(aIsNew ? p.newPng : p.oldPng);
    const B = stripPng(aIsNew ? p.oldPng : p.newPng);
    const sa = pngSize(A);
    const sb = pngSize(B);
    if (sa.width !== sb.width || sa.height !== sb.height) throw new Error(`pair ${k}: sizes differ`);
    const fa = join(outDir, `p${k}-a.png`);
    const fb = join(outDir, `p${k}-b.png`);
    writeFileSync(fa, A);
    writeFileSync(fb, B);
    written.push(fa, fb);
    // sha_a/sha_b: the producer checks the served copy against them before it reveals (a re-capture
    // after publishing draws new letters; a stale map must never reveal the wrong side)
    const sha = (b) => createHash("sha256").update(b).digest("hex");
    mapPairs.push({ k, surface: p.surface, viewport: p.viewport, atelier: p.atelier ?? null, a: aIsNew ? "new" : "old", b: aIsNew ? "old" : "new", sha_a: sha(A), sha_b: sha(B) });
  });
  const visible = mapPairs.map((m) => {
    const s = pngSize(readFileSync(join(outDir, `p${m.k}-a.png`)));
    return { k: m.k, surface: m.surface, viewport: m.viewport, width: s.width, height: s.height };
  });
  const html = join(outDir, "pick.html");
  writeFileSync(html, pickHtml(visible, o.tokens));
  written.push(html);
  for (const f of written) utimesSync(f, mtime, mtime);
  const map = { v: "pick-map/1", round: o.round, mission: o.mission, subject: o.subject, base: o.base, head: o.head, pairs: mapPairs, dropped: o.dropped ?? [] };
  mkdirSync(dirname(mapPath), { recursive: true });
  writeFileSync(mapPath, JSON.stringify(map, null, 2) + "\n");
  return { map, files: written.map((f) => basename(f)) };
}

// ---------------------------------------------------------------------------
// The pick block on the card (`--merge-into`)
// ---------------------------------------------------------------------------
export const PICK_CHIPS = [
  { label: "A", consequence: "recorded as your pick; the letters are revealed once you send" },
  { label: "B", consequence: "recorded as your pick; the letters are revealed once you send" },
  { label: "No difference", consequence: "recorded as your pick; the letters are revealed once you send" },
];
export const SURE_TEXT = "How sure are you of these picks?";
export const SURE_CHIPS = [
  { label: "Curious — worth trying", consequence: "counts as a light preference" },
  { label: "Convinced — clearly better", consequence: "counts as a firm preference" },
];
export const PICK_LINK_LABEL_TEXT = "Old or new — pick blind";
export const PICK_LINK_LABEL = `(react) ${PICK_LINK_LABEL_TEXT}`;

export function pairQuestionText(p) {
  return `${pairTitle(p)}: which would you rather use every day?`;
}

/**
 * Add the pick block to an entry.json object (returns a new object).
 * Refuses an entry that already carries a merge question: a card never
 * carries both (the land tap is the app's "Land it" request).
 * The `pick` key carries refs and surfaces only — never the letter map.
 */
export function mergePickIntoEntry(entry, map) {
  const kinds = Array.isArray(entry.kind) ? entry.kind : [];
  const qKinds = (entry.questions ?? []).map((q) => (q && typeof q === "object" ? q.kind : undefined));
  if (kinds.includes("merge") || qKinds.includes("merge")) throw new Error("refusing: this entry.json carries a merge question; a card carrying the blind pick never carries a merge question");
  if (entry.pick) throw new Error("refusing: this entry.json already carries a pick block");
  const n = (entry.questions ?? []).length;
  // align the index-aligned arrays to the existing questions before appending
  const pad = (arr, fill) => {
    const a = Array.isArray(arr) ? [...arr] : [];
    while (a.length < n) a.push(fill(a.length));
    return a.slice(0, n);
  };
  const questions = [...(entry.questions ?? [])];
  const suggested = pad(entry.suggested, (i) => {
    const q = questions[i];
    return q && typeof q === "object" && Array.isArray(q.chips) ? q.chips.map((c) => c.label) : [];
  });
  const kind = pad(entry.kind, () => "ruling");
  const yes = pad(entry.yes, () => "");
  const pairs = [];
  for (const p of map.pairs) {
    pairs.push({ q: questions.length, surface: p.surface, viewport: p.viewport, atelier: p.atelier ?? null });
    questions.push({ text: pairQuestionText(p), kind: "free", chips: PICK_CHIPS.map((c) => ({ ...c })) });
    suggested.push(PICK_CHIPS.map((c) => c.label));
    kind.push("ruling");
    yes.push("");
  }
  const sure_q = questions.length;
  questions.push({ text: SURE_TEXT, kind: "free", chips: SURE_CHIPS.map((c) => ({ ...c })) });
  suggested.push(SURE_CHIPS.map((c) => c.label));
  kind.push("ruling");
  yes.push("");
  // the publish ritual's href form: /app/previews/<id>/<file> (scripts/publish-preview.sh checks it resolves)
  const href = entry.id ? `/app/previews/${entry.id}/pick.html` : "pick.html";
  const links = [{ label: PICK_LINK_LABEL, href }, ...(entry.links ?? []).filter((l) => !/(^|\/)pick\.html$/.test(l?.href ?? ""))];
  return {
    ...entry,
    questions,
    suggested,
    kind,
    yes,
    links,
    pick: { v: "pick/1", round: map.round, subject: map.subject, base: map.base, head: map.head, pairs, sure_q },
  };
}

// ---------------------------------------------------------------------------
// Leak test
// ---------------------------------------------------------------------------
const TEXT_EXT = /\.(html?|json|md|txt|css|js|svg)$/i;
const SIDE_WORDS = "old|new|main|base|head|before|after|newer|older|current|previous|updated|proposed|landed|baseline|candidate|branch|original|revised|shipped|earlier|later";
// The letter is a capital A/B standing alone, a pair file name (p1-a, p1-b.png), or a quoted single
// letter ('a', "B"); the side word in any case; anything up to 80 characters apart, across lines.
const ciWord = (w) => [...w].map((c) => `[${c.toLowerCase()}${c.toUpperCase()}]`).join("");
const LETTER = `(?:(?<![\\w])[AB](?![\\w])|\\bp\\d+-[abAB]\\b|['"][abAB]['"])`;
function leakRes(extra = []) {
  const words = [...SIDE_WORDS.split("|").map(ciWord), ...extra.filter(Boolean).map((w) => `${w.replace(/[^0-9a-zA-Z]/g, "")}[0-9a-f]*`)].join("|");
  return [new RegExp(`${LETTER}[\\s\\S]{0,80}?\\b(?:${words})\\b`, "g"), new RegExp(`\\b(?:${words})\\b[\\s\\S]{0,80}?${LETTER}`, "g")];
}

/** Text that names a letter near a side word (either order). `extra`: more words (e.g. sha prefixes).
 * The JSON keys "base"/"head" of the card's own pick block (refs only, allowed) are not words. */
export function leakHits(text, extra = []) {
  // HTML tag names (<main>, <head>) are markup, not words
  // The pick link's own fixed label ("Old or new — pick blind") names no letter: it is not a pairing.
  const t = text
    .split(PICK_LINK_LABEL_TEXT)
    .join("(pick link)")
    .replace(/"(base|head)"\s*:/g, '"_ref":')
    .replace(/<\/?[a-zA-Z][a-zA-Z0-9]*/g, "<tag");
  const hits = [];
  for (const re of leakRes(extra)) for (const m of t.matchAll(re)) hits.push(m[0]);
  return hits;
}

function walk(dir) {
  const out = [];
  for (const n of readdirSync(dir)) {
    const p = join(dir, n);
    const st = statSync(p);
    if (st.isDirectory()) out.push(...walk(p));
    else out.push(p);
  }
  return out;
}

/**
 * Everything a published round folder must NOT reveal. Returns a list of
 * problems (empty = blind).
 * @param {string} dir the round folder (or its published copy)
 * @param {{map?:object}} [o] the sealed map, to search for its values
 */
export function leakCheck(dir, o = {}) {
  const problems = [];
  const files = walk(dir);
  const rel = (f) => relative(dir, f);
  // 1. the map is not in the folder
  for (const f of files) if (/pick-map/i.test(basename(f))) problems.push(`sealed map file in the folder: ${rel(f)}`);
  // 2. file names: images by letter only
  for (const f of files) {
    const n = basename(f);
    if (/\.png$/i.test(n) && /^p\d+-/.test(n) && !/^p\d+-[ab]\.png$/.test(n)) problems.push(`pair image not named by letter: ${n}`);
    if (new RegExp(`(^|[-_.])(${SIDE_WORDS})([-_.]|$)`, "i").test(n) && /^p\d+/.test(n)) problems.push(`file name names a side: ${n}`);
  }
  // 3. text files: no letter next to a side word; no map JSON or derived value
  const mapStrings = [];
  if (o.map) {
    mapStrings.push(JSON.stringify(o.map), JSON.stringify(o.map, null, 2), JSON.stringify(o.map.pairs));
    for (const p of o.map.pairs ?? []) {
      mapStrings.push(JSON.stringify({ a: p.a, b: p.b }), `"a":"${p.a}"`, `"a": "${p.a}"`, `"b":"${p.b}"`, `"b": "${p.b}"`, `p${p.k}-a.png: ${p.a}`, `p${p.k}-b.png: ${p.b}`);
    }
  }
  for (const f of files) {
    if (!TEXT_EXT.test(f)) continue;
    const text = readFileSync(f, "utf8");
    for (const h of leakHits(text, o.map ? [String(o.map.base ?? "").slice(0, 7), String(o.map.head ?? "").slice(0, 7)] : [])) problems.push(`${rel(f)}: letter next to a side word: ${JSON.stringify(h.slice(0, 80))}`);
    for (const s of mapStrings) if (s && text.includes(s)) problems.push(`${rel(f)}: carries a value of the sealed map: ${JSON.stringify(s.slice(0, 60))}`);
  }
  // 4. images: per pair same size and same mtime, no ancillary text/exif chunk
  const pngs = files.filter((f) => /^p\d+-[ab]\.png$/.test(basename(f)));
  const byPair = new Map();
  for (const f of pngs) {
    const k = /^p(\d+)-/.exec(basename(f))[1];
    const buf = readFileSync(f);
    let chunks = [];
    try {
      chunks = pngChunks(buf).map((c) => c.type);
    } catch {
      problems.push(`${rel(f)}: not a PNG`);
      continue;
    }
    for (const t of ["tEXt", "iTXt", "zTXt", "eXIf", "tIME"]) if (chunks.includes(t)) problems.push(`${rel(f)}: carries a ${t} chunk`);
    const arr = byPair.get(k) ?? [];
    arr.push({ f, size: pngSize(buf), mtime: Math.floor(statSync(f).mtimeMs / 1000) });
    byPair.set(k, arr);
  }
  for (const [k, arr] of byPair) {
    if (arr.length !== 2) {
      problems.push(`pair ${k}: ${arr.length} image(s), expected 2`);
      continue;
    }
    if (arr[0].size.width !== arr[1].size.width || arr[0].size.height !== arr[1].size.height) problems.push(`pair ${k}: images differ in pixel size`);
    if (arr[0].mtime !== arr[1].mtime) problems.push(`pair ${k}: images differ in mtime`);
  }
  // 5. pick.html: letters only, A first in every pair
  const html = files.find((f) => basename(f) === "pick.html");
  if (html) {
    const t = readFileSync(html, "utf8");
    for (const m of t.matchAll(/\balt="([^"]*)"/g)) if (m[1] !== "A" && m[1] !== "B") problems.push(`pick.html: alt text ${JSON.stringify(m[1])} is not a letter`);
    const srcs = [...t.matchAll(/\bsrc="([^"]*)"/g)].map((m) => m[1]);
    for (const s of srcs) if (!/^p\d+-[ab]\.png$/.test(s)) problems.push(`pick.html: image ${s} is not named by letter`);
    for (let i = 0; i < srcs.length; i += 2) {
      const a = srcs[i];
      const b = srcs[i + 1];
      if (!/-a\.png$/.test(a ?? "") || !/-b\.png$/.test(b ?? "") || a.replace(/-a\.png$/, "") !== (b ?? "").replace(/-b\.png$/, "")) problems.push(`pick.html: pair at ${i / 2 + 1} does not list A first, then B of the same pair`);
    }
  }
  return problems;
}
// <<< block 5
