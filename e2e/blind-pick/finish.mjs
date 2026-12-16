#!/usr/bin/env node
// M345 — the last step of a blind pick, on the brain host, after `git pull --ff-only` brought the
// round back from CI. Node built-ins only.
//
//   node e2e/blind-pick/finish.mjs <round folder> [--round <round>]
//
// The round is read from the folder's name (…round-<round>) unless --round names it. The sealed
// key must stand beside the folder; this step reads it, no person does. It gives every picture and
// pick.html one time (a checkout gives each its own, and the app serves them as Last-Modified),
// joins the pick block into entry.json if CI did not, and runs the leak check with the key.
// Run it again after every change to the card.
// Exit 0 = PASS; 1 = FAIL; 2 = refused.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import * as L from "./core.mjs";
import { unquoted } from "./pick.mjs";

export function finish(folder, { round, print = console.log } = {}) {
  const dir = resolve(folder);
  const refuse = (why) => (print(`refused: ${why}`), 2);
  const fail = (problems) => (print(`leak check: FAIL\n  ${problems.map(unquoted).join("\n  ")}`), 1);
  if (!existsSync(dir) || !statSync(dir).isDirectory()) return refuse("no such folder");
  const name = round ?? /round-([a-z0-9][a-z0-9-]*)$/.exec(basename(dir))?.[1];
  if (!name) return refuse("the folder's name does not say its round; pass --round");
  const key = join(dirname(dir), `pick-map-${name}.json`);
  if (!existsSync(key)) return refuse(`no sealed key for ${name} beside the folder`);
  const map = JSON.parse(readFileSync(key, "utf8"));

  // The parallax app reveals nothing when the pictures are not the ones the key was made for.
  const sha = (f) => (existsSync(f) ? createHash("sha256").update(readFileSync(f)).digest("hex") : null);
  for (const p of map.pairs) {
    if (sha(join(dir, `p${p.k}-a.png`)) !== p.sha_a || sha(join(dir, `p${p.k}-b.png`)) !== p.sha_b) return fail([`pair ${p.k}: the pictures are not the ones the key was made for`]);
  }
  const strays = readdirSync(dir).filter((n) => /^(REPORT|VERIFY|CHECK).*\.md$/.test(n));
  if (strays.length) return fail(strays.map((n) => `${n} is in the folder; the report comes after the pick`));

  const card = join(dir, "entry.json");
  const before = existsSync(card) ? readFileSync(card, "utf8") : null;
  if (before === null) print("card: no entry.json yet; run this again once it is written");
  else {
    const entry = JSON.parse(before);
    if (entry.pick) {
      const want = [map.round, map.base, map.head, map.pairs.length];
      if (JSON.stringify([entry.pick.round, entry.pick.base, entry.pick.head, entry.pick.pairs?.length]) !== JSON.stringify(want)) return fail(["entry.json carries the pick block of another round"]);
      print("card: the pick block is already in entry.json");
    } else {
      try {
        writeFileSync(card, JSON.stringify(L.mergePickIntoEntry(entry, map), null, 2) + "\n");
      } catch (e) {
        return fail([e.message]);
      }
      print(`card: the pick block is joined into entry.json (${map.pairs.length} pairs and the "how sure" question)`);
    }
  }

  const now = new Date(Math.floor(Date.now() / 1000) * 1000);
  const shown = readdirSync(dir).filter((n) => /^p\d+-[ab]\.png$/.test(n) || n === "pick.html");
  for (const n of shown) utimesSync(join(dir, n), now, now);
  print(`time: one for all ${shown.length} files of the pick`);

  const problems = L.leakCheck(dir, { map });
  if (problems.length) {
    if (before !== null) writeFileSync(card, before);
    return fail(problems);
  }
  print("leak check: PASS");
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const argv = process.argv.slice(2);
  const i = argv.indexOf("--round");
  const round = i < 0 ? undefined : argv.splice(i, 2)[1];
  if (argv.length !== 1 || argv[0].startsWith("-")) {
    console.error("usage: finish.mjs <round folder> [--round <round>]");
    process.exit(2);
  }
  process.exit(finish(argv[0], { round }));
}
