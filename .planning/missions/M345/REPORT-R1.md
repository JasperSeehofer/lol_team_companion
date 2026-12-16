# M345 R1 — Team Companion blind pick: report

**Result: built and proven in CI.** Both self-test runs ended as the page expects: run A kept My games at phone and desk, dropped the sign-in page at both, and the leak check passed; run B (the same app built twice) found nothing to pick and wrote no folder, no key and no card. No screen of Team Companion changes. Not proven by a real case: the write-back after a failed run (simulated on a local copy of the repository only) and the reveal after his answer (the first real pick is its test, page § On landing 4).

## Budget

- Asked 3.2 M, cap 4.4 M, max-wall 10h. I cannot read my own meter, and no meter note arrived during the round; the overseer reads the figure.
- Wall: started 18:05, this report written 19:48 (16 December, host clock). The stop rule was not reached.
- CI: three "Blind pick" runs (24, 13 and 13 minutes) and one "CI" run per push. EUR 0.

## Least-confident decisions

Written before any code (S0); the last line of each says how it turned out.

1. **`writeRound` gets one changed line, as part of the page's second deviation.** `writeRound` calls `pickHtml(visible)`; without the `houseTokens()` default it must pass the tokens (`o.tokens`). Both lines are declared in `core.mjs`'s header, and the self-test undoes exactly these two and compares the rest byte for byte. Alternative: a default that reads the frozen file. I would change it if "two deviations" is read as two lines of code. *Stands.*
2. **The shared target dir is a link in each runner worktree, not `CARGO_TARGET_DIR`.** cargo-leptos writes to `target/site` under the workspace, so a linked `target` keeps the main CI's paths. Alternative: the variable plus an explicit site root. *Worked in all three runs.*
3. **Only requests of the branch's own mission are run.** A merge of main can carry another mission's request into a push. Alternative: run every changed request. I would change it if missions start sharing branches. *Stands; tried on a local copy.*
4. **The rehearsal joins a stand-in card when the round folder has no `entry.json` yet,** because some leaks show only after the join. I would change it if it refuses a name the real card accepts. *Stands.*
5. **Both sides are seeded at the same moment, and the browser clock is pinned to one time for both.** Alternative: mask every time. *Run B: 0.000 % on all four pairs, with one mask only (the toasts).*
6. **A failed run leaves no round.** The driver removes pictures and key and restores `entry.json`; only the log comes back. *Covered by the self-test.*
7. **A head that does not build fails the run; a base that does not build drops its pairs.** *Covered by the self-test; neither happened in CI.*
8. **Added after run A's first try: a run that keeps no pair fails when a screen did not come up on the head side.** The page says zero kept pairs is "nothing to pick". Taken literally, the first try, which photographed no version of My games, ended green with "nothing to pick". A later round could have landed a screen change on that. "No visible change", "new surface" and "could not render old" still end as nothing to pick. I would change it if the overseer wants the page's words to the letter.

## What was built

| Item | Where |
|---|---|
| S1 the copied core, tokens, settings | `e2e/blind-pick/core.mjs`, `tokens.json`, `blind-pick.config.json` |
| S2 the self-test | `e2e/blind-pick/selftest.mjs` (30 checks) |
| S3 the driver | `e2e/blind-pick/pick.mjs` |
| S4 the workflow "Blind pick" and its build step | `.github/workflows/blind-pick.yml`, `scripts/blind_pick_build.sh` |
| S5 the finish step | `e2e/blind-pick/finish.mjs` |
| S7 the how-to | `docs/ARCHITECTURE.md` § Blind pick (M345), two lines in `CLAUDE.md` § Testing |

### Shared and new, as built

Copied from `manyfold-works/parallax`, `app/test/lib/blind-pair-lib.mjs` at `57d1717a`. The sha256 is of the source lines.

| Block | Source lines | sha256 | Deviation |
|---|---|---|---|
| Guards, letters, PNG hygiene | 46–133 | `6dc158d80aced17785dc14f13557e8244935598f4acf95cb30829f66e57ba230` | none |
| `contextOptions` | 212–223 | `8798b174a012b5e1360155cc0d1855dac829c5f852d7c2b7ee3f66dafe850bd5` | none |
| `diffFraction` | 266–303 | `8be330d4c2e0b2cf21c9d0704c364d7017c7ec17e786d7fb2ab4d9c6e1d8e191` | none |
| `pairTitle` | 305–312 | `134f1ff8e4451b3bdae4a0f13ad5d7c03eb0c16b49449bc09feace8f9afa7b6d` | none |
| `pick.html`, `writeRound`, the pick block, the leak check | 360–662 | `b945ccb9c73e1086d0b01e5d6626d2b2ed91b34709b1da5f20477326654aaa35` | the two token lines (decision 1) |

The source's imports of `temp-build.mjs` and `tmp.mjs` are gone; no copied block uses them. Frozen: `tokens.json` (the result of `houseTokens()`). Copied settings: viewports, theme, `maxSurfaces`, `diffThreshold`, `maskColor`. New: the request and its checks, the rehearsal, starting and seeding both sides, sign-in, the capture, the log, the finish step, the workflow.

### Choices the page leaves open

- One mask (`[data-toast]`); a picture counts once two in a row are equal; one retry for a screen that fails; disk floor 1.5 GB after the builds.
- The Riot API's names lead to the runner itself in every run, not only for an old base.
- The request takes an optional `note`, because only a changed request file starts a second try.
- `finish.mjs` also compares the pictures with the key's hashes, as the parallax app does before it reveals, and refuses a REPORT, VERIFY or CHECK file in the folder, as the rail does.
- A leak-check problem is printed without what it quotes, so no output can show a value of the key.
- The temp root is named after the mission (`m345-…`), as the prompt's last line asks, not `tcpick-…`.

## The self-test

Red on a tree without the tool (`906cc18f`): `ERR_MODULE_NOT_FOUND … core.mjs`. Red with S1 only: `8 passed, 21 failed`. The check for decision 8 was red first too: `29 passed, 1 failed`.

Green, after the merge of main, plainly and with `INVOCATION_ID=tcpick-proof JOURNAL_STREAM=8:1`:

```
ok    core: five blocks, each equal to its recorded hash once the two named lines are undone
ok    core: between the blocks there are only comments and imports
ok    parity: every block is the source's own lines at the pinned commit
ok    parity: tokens.json is houseTokens()
ok    parity: the copied settings are parallax's
ok    parity: letters and keep or drop
ok    parity: PNG hygiene
ok    parity: pick.html
ok    parity: the round folder and its key, both orders
ok    parity: the card join
ok    parity: the leak check, clean and with every planted tell
ok    the key's path is the one the parallax app reads
ok    letters: both orders occur over 40 seeded runs, and the same seed gives the same letters
ok    driver: a round is written, blind, with the key beside it and a log that names no letter
ok    driver: without a card yet, the folder holds the pictures and pick.html only
ok    driver: nothing to pick writes no folder, no key and no card, and exits 3
ok    driver: a key already beside the folder refuses before any capture
ok    driver: a request to another host fails the run and leaves no round
ok    driver: a head that could not be built fails the run, a base that could not drops its pairs
ok    driver: a screen the head cannot show is a failure, never a quiet "nothing to pick"
ok    driver: malformed requests are refused
ok    driver: the rehearsal refuses a card whose words leak, before any capture
ok    driver: a card with a merge question is refused before any capture
ok    guards: port 7743, a data dir outside the temp dir, an address off this machine
ok    finish: one time on every picture and pick.html, the card joined, PASS
ok    finish: without a key beside the folder it refuses
ok    finish: pictures that are not the key's fail, and the words never show the key
ok    finish: a card that leaks after the join fails, stays unjoined, and the key is not quoted
ok    finish: a report in the folder fails
ok    finish: a copy of the folder under another name takes --round

30 passed, 0 failed
(the same 30 lines with the systemd variables; both exit 0)
```

## Run A and run B

| | Run A, first try | Run A | Run B |
|---|---|---|---|
| "Blind pick" run | 49856969012 | 49862451122 | 49865762341 |
| Request commit | `36dc66e1` | `9ed7a239` | `a5c4db65` |
| Conclusion | success | success | success |
| Time | 24 min (cold cache) | 13 min | 13 min |
| Base, head | `db59d8d4`, `906cc18f` | the same | `380186d3`, `afdb06ba` |
| My games, phone | dropped: could not render either side | **kept, 18.679 %** | dropped: no visible change, 0.000 % |
| My games, desk | dropped: could not render either side | **kept, 12.272 %** | dropped: no visible change, 0.000 % |
| Sign-in page, phone and desk | dropped: no visible change, 0.000 % | the same | the same |
| Requests to another machine | none | none | none |
| Disk at the start, left behind | 75.5 GB, 0 bytes | 75.4 GB, 0 bytes | 75.4 GB, 0 bytes |
| Leak check | no round | **PASS** | no round |
| Came back | the log | the folder (4 pictures, `pick.html`), the key beside it, the log | the log only |

- **The first try** failed on sign-in: Home loads twice there (the server's redirect, then the hydrated page), and the second load cut off the way to My games. The driver now lets Home settle and tries an interrupted page again. The run ended green, which led to decision 8. It had written no key, so the second try drew the first letters of this round.
- **Run B** ended with the driver's exit 3 and a green job. `round-selftest-b` and `pick-map-selftest-b.json` do not exist on the branch.
- I looked at one picture of run A to see that the screen was really there and fully loaded. I did not open the key.
- **The two write-backs met** during run B: the main CI's frames came first, the pick's log after them; both are on the branch.
- **The driver is unchanged since run B** (`git diff a5c4db65 -- e2e/blind-pick/pick.mjs e2e/blind-pick/core.mjs` is empty).

## The finish step and the card dry run

`finish.mjs` on run A's folder: one time on all 5 files, `leak check: PASS`, exit 0. On the copy `.selftest/card-a/` with a test `entry.json` (`m345-selftest-a`, no merge question, never published): the pick block joined, one time, `leak check: PASS`, exit 0. Its card checks on a disposable copy:

```
publish-preview.sh --no-check  → SKIPPED (--no-check): reachability not verified · exit 0
previews-lint.mjs              → exit 0 (notes on other cards only)
71-card-size.sh check          → m345-selftest-a.0 248 · .1 248 · .2 248 · exit 0
```

The copy the publish step made keeps the one time on all pictures and `pick.html`.

## The end card

`m345-r1`, in `publish-round-r1/`. Its three checks on a disposable copy:

```
publish-preview.sh --no-check  → SKIPPED (--no-check): reachability not verified · exit 0, no note on the figures file
previews-lint.mjs              → exit 0, no note on this card
71-card-size.sh check          → m345-r1 228 · exit 0
```

## What the done criterion says, line by line

| # | State |
|---|---|
| 1 self-test, plain and with the systemd variables, red first | done |
| 2 run A | done |
| 3 run B | done |
| 4 finish on run A's folder | done |
| 5 card dry run | done |
| 6 only § Files; no host address in added lines | only § Files: done. **One exception in the second half:** the live producer's port number stands in `core.mjs` (the copied guard), `pick.mjs` (never take that port) and `selftest.mjs` (the refusal the page asks for). Each refuses it; nothing connects to it. No host path and no host address is in an added line, and no key value outside the sealed key file itself. |
| 7 "CI" green on the final tip | starts with the push of this commit; the verifier and `deploy/land.sh` read it. "CI" was green on `36dc66e1`, `9ed7a239` and `a5c4db65`, whose tool is this one but for one test address in the self-test; `origin/main` had not moved, so the merge changed nothing. |
| 8 the end card's checks | done |
| 9 a fresh verifier | the overseer's |

## Limits the overseer should know

- **The key is public.** It is committed beside the pictures in a public repository (page, Risk 2). Anyone who looks for it finds it; no log or page names a letter.
- **A file's size is not hidden.** Two pictures of one screen differ in bytes. That does not say which is newer, but someone who knows both screens could guess. The parallax tool has the same limit.
- **Only the newest waiting pick run is kept** (GitHub's rule for a concurrency group). Two missions that ask while a third is running: the older one is cancelled and must push again. The how-to says: one request, then wait.
- **Each push to a mission branch also starts the full "CI" run** (about 45 minutes), as before.

## Cut, refused, left behind

- Nothing was cut.
- One command was refused: a safety check on this host stopped a shell command whose text (the workflow file) held `rm "$KEEP/$card"`, because a removal with an unset variable can reach too far. I did not run it again; the workflow and the build script were written without any such removal.
- Temp roots: `/tmp/m345-SXOqXX` and the self-test's own, removed.
