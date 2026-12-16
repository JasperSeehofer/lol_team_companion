# M311 R1 — Team Companion solo foundations

Branch `mission/M311-team-companion-solo-foundations`, cut from main `db59d8d4` (M160 in). Main had not moved when I merged `origin/main` at the end ("Already up to date"). Final code tip: `ae99126f`. Commits after it contain only planning files.

All five items are built. CI is green on the final code tip. Nothing is moved to R2. Nothing met the "stop and report" list. **Nothing here has run against the real Riot API or on real games.**

## Budget

- Budget 10.0 M, cap 14.0 M, wall 16 h. I cannot read my meter and no meter note reached me, so the metered figure is the overseer's to add.
- Wall: start 03:39 CET, code tip pushed 05:00 CET, CI green on it by 05:41 CET on 2026-12-16.
- Helpers: none (no Sonnet, Opus or inherit-model agent was started).

## The decisions I am least confident about

1. **Synced games show champions, not names.** This is the overseer's ruling of 2026-12-09. The match page shows the champion where a name is left out.
   - Alternative: fetch the names when a player opens the game (one more Riot request per opened game).
   - Would change my mind: the owner missing the names.
2. **"Already stored" means "stored complete by this sync".** Rows from a team sync or the old button have no derived numbers, so they are fetched once more and do not end the paging.
   - Alternative: stop at any stored id. Fewer requests, but the holes the old 20-game sync left would stay.
   - Would change my mind: trouble with the Riot request budget.
3. **"Ahead" = at least 300 total gold over the lane opponent** at the last minute mark before the death.
   - Alternative: team gold, or a 500 threshold.
   - Would change my mind: the first 50 real games. A change means a recomputation, and the gold frames are not stored, so old games would need Riot again.
4. **Columns on `player_match`, no new table.** Argued under item 3.
   - Would change my mind: two versions of the derived numbers side by side.
5. **The test seam is a local stub server behind `RIOT_API_BASE_URL`**, not a trait. The real client code is tested, paging and errors included, and e2e uses the same seam.
   - The variable accepts only `127.0.0.1` or `localhost`; any other value stops the server.
   - Alternative: a trait with an in-memory fake.
   - Would change my mind: the owner not wanting this variable in a production build.
6. **The button still fetches the last 20 games of other queues** (score line only, one request each), because the old button did.
   - Alternative: ranked only.

## What shipped

### Item 1: test seam and incremental ranked sync (`src/server/solo_sync.rs`, `e2e/riot-stub.mjs`)

- Pages ranked ids (queue 420; 440 only when the player turns Flex on, default off) back to the first complete game. The first sync is capped at 100 games per queue. A later sync reads at most 10 pages.
- Fetches match and timeline for new ids only, oldest first, so a paused sync leaves no gap behind it.
- Stops with "Riot is busy" when fewer than 14 requests are left in the shared budget (12 stay reserved for others), and goes on at the next visit. Three failures in a row end a sync.
- `last_solo_sync` is written only by a finished sync. Linking another Riot account clears it.

| Riot requests | match ids | match | timeline | league | total |
|---|---|---|---|---|---|
| First sync, 100 games | 1 | 100 | 100 | 1 | 202 |
| Second visit within 10 minutes | 0 | 0 | 0 | 0 | 0 |
| Later visit, nothing new | 1 | 0 | 0 | 0 | 1 |
| Later visit, 3 new games | 1 | 3 | 3 | 1 | 8 |

These counts are asserted in `tests/integration/solo_sync.rs`.

### Item 2: sync on visit

- `/me`, `/personal-learnings` and the start page without a team start a sync when the last finished one is more than 10 minutes old. There is no scheduler. The button stays.
- The page shows "Syncing N new games" and refreshes itself. The 60-second cooldown and the per-IP limit apply.

### Item 3: the per-game row (`src/server/solo_metrics.rs`, `schema.surql`)

- **Columns, not a table.** The numbers are one-to-one with `player_match`, are read with it, and have the same owner. A separate table would need its own user link, deletion and export treatment and uniqueness rule for no gain. There are 14 fields plus `derived_from` (`timeline`, `events` or `none`), all optional, and `user.solo_sync_flex`.
- **Migration 18, `solo_rows_backfill`.** 17 stays reserved for M159 round 2. It is additive, can be repeated, and never calls Riot. For stored ranked games with a cached timeline it fills role, side, lane opponent champion and the event-based numbers. Patch and the 10- and 15-minute differences need frames, which were never cached, so a later sync fetches them: up to 20 older games per sync, on top of those found while paging.
- **Minute marks.** The first frame from 9:59 to 10:30 (the same for 15). A shorter game has no value, never a zero.
- **Enemy half.** Split at the line x + y = 14,805 through the map centre (7,375 / 7,430).
- **CS** is lane minions plus jungle monsters.
- **Fixture.** `tests/fixtures/synthetic_ranked_{match,timeline}.json` is **synthetic**, with invented ids and names and a frame for every minute. No real one was supplied, and none could be fetched here. The script that makes it is committed.
- **Other players.** Synced rows carry no name, Riot ID or PUUID of the nine others; a test searches the stored rows for them. Export covers the new fields; deletion removes the rows that hold them.

### Item 4: derived profile

- `/me` shows the main role (last 50 ranked games) and the core pool (champions behind 80 % of them, at most 5), worked out on read. "Add to pool" acts only on a click.

### Item 5: fixes

- Goals use the newest 20 ranked games, sorted in Rust.
- My games has a queue column, and non-ranked games are hidden behind a switch.
- `docs/RIOT-REGISTRATION-CHECK.md` covers sync on visit, the new fields, and snapshot retention as coded (12 months).

## Privacy page: before and after

| | Before | After |
|---|---|---|
| Ranked games | "For a game you open: the public match data of all ten players and its timeline." | New item: ranked games are synced when you open My games, Learnings or the start page (at most every ten minutes) or press the button; every new field is listed. New item: the scoreboard and timeline of each synced game, with the names and Riot account ids of the nine others left out. |
| Opened games | as above | "For a game someone opens: … with their names and Riot account ids, and its timeline." |
| Cached for 12 months | Opened games | Opened and synced games |
| When Riot is asked | "when you or your team sync, link a Riot ID or scout an opponent" | Visits are named too |

No retention period changed. A new test fails when a `player_match` field is missing from the page.

## Checks

| CI run | Commit | Result |
|---|---|---|
| **49714678147** | `ae99126f`, final code tip | **All five jobs succeeded.** Playwright: 234 expected, 0 unexpected, 0 flaky, 0 skipped. 0 slow-request, panic or error lines in the server log |
| 49714484375 | `88a8cfa5` | Playwright: 234 expected, 0 unexpected |
| 49708835917 | `ec97a67d` | Check job succeeded; 1 e2e failure, in my new spec (it looked in the wrong champion-pool tab). Fixed |
| 49707357923 | `8bffdb54` | 2 integration failures: one real fault (next section), one wrong path in my test. Fixed |
| 49703977545 | `abc9dabf`, before branch | 229 expected, 0 unexpected, 1 skipped |

The "Check, lint, unit tests" job runs fmt, both clippy targets, the unit tests and the integration crate. The 100-game data acceptance is the integration test `one_visit_completes_a_hundred_games_and_the_next_asks_for_none`. The write-backs of two runs crossed, so `ci-e2e-summary.md` on the branch names `88a8cfa5`; the summary for `ae99126f` is in commit `d937393d`. `ci-check-log.md` is written only on failure, so the one on the branch is the old log of run 49707357923.

**Design.** `scripts/lint_design.sh`: OK, every rule at zero. `rubric-check.mjs` gives 22 PASS and 14 FIX on each page, before and after, and no verdict changed on the three pages present in both. It was run on the after frames of `ec97a67d`; no app code changed after that commit. The FIX rows are I1, I2, I6, I8, V1, V2 and V3 and exist on main too, so the rubric is **not** fully passed. The tool printed no rows for A4, I3, I4 and I5, so those were not checked by it. Full output: `rubric-before.md` and `rubric-after.md` in the round folder.

**Frames.** The before frames come from the extra branch `mission/M311-team-companion-solo-foundations-before` (main plus the frames spec). They have no linked-account page, because main has no Riot stub. All frames are in `publish-round-r1/` as `before-*` and `after-*`, at 390 and 1280, with reading-flow versions.

**Refused commands:** none.

## Found on the way

- **My games could miss newer games.** The query sorted by a field of the linked match, which did not order the rows, so its limit kept arbitrary games. Fixed for My games.
- **The same query pattern is in three more places** in `src/server/db.rs` (about lines 2800, 8113 and 9356; the first two are team games and the Draft Graph). I neither changed nor tested them: team pages are out of scope. Worth a small follow-up.
- Synced solo games now also reach the Draft Graph's lane-matchup evidence, through the syncing member's own account.
- Items 4 and 5 share the commit `9b82efef`, because both change `me.rs`. The commit order differs from the item order (item 3's columns come first), and the single commits were not compiled one by one.

## R2

Nothing from the scope is left. Optional: the three queries above, and a look at the 300-gold threshold after the first 50 real games.

## Card check

```
$ 71-card-size.sh check .planning/missions/M311/publish-round-r1/entry.json
m311-r1	228
(exit 0)
```
