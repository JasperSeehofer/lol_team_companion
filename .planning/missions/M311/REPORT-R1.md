# M311 R1 — Team Companion solo foundations

Branch `mission/M311-team-companion-solo-foundations`, cut from main `db59d8d4` (M160 in). Main had not moved when I merged `origin/main` at the end ("Already up to date"). Final code tip: `7070771f`, after one correction round. Commits after it contain only planning files.

All five items are built. CI is green on the final code tip. Nothing from the scope is moved to R2. Nothing met the "stop and report" list. **Nothing here has run against the real Riot API or on real games.**

## Correction round (2026-12-16)

The fresh check said FIX with two faults. Both were real and are fixed. I pushed the new tests alone first (`b901ae44`): all six failed on the old code in run 49727825300, 243 others passed. With the fix (`7070771f`) all pass.

| Finding | What was wrong | What changed |
|---|---|---|
| **F1** lost games | A ranked game that failed while later ones were stored was never asked for again. | Its id is noted on the account (`user.solo_sync_missed`) before the next game starts. If that write fails, the sync stops there. Every later sync tries up to 20 noted games again, after the new ones, the longest untried first. Tests: the oldest game fails; a game on page 2 fails; a game Riot first answers with "not found"; games that never arrive do not block newer ones. `docs/ARCHITECTURE.md` describes this. |
| **F2** team games pushed out | The team query did not sort before its cut at 200 rows. In the test it dropped the 100 newest games of one of three members. | Sorted in Rust. Sorting alone was not enough, because the members' own games would still fill the 200 rows. So the pages now get the newest 200 rows **and**, besides them, up to 200 rows of games that two or more members share. Test: three members, 300 own games, two older games together; both stay and both can be reviewed. |
| **N1** same cut elsewhere | Player card and Draft Graph. | Fixed the same way and tested. The Draft Graph's own cut at 2,000 rows is not exercised by a test. |
| **N3** names after deletion | The privacy page did not say it. | It now says that cached scoreboards can show your Riot name and account id until the 12 months are over, also after you delete your account. No behaviour or retention changed. |
| **N4** "at most every ten minutes" | Untrue after a sync that stopped early. | The text now says "every ten minutes at most, or sooner when the last sync did not finish" on the privacy page, My games, the profile and the changelog. |
| **N2**, **N5** | Late timelines; rubric ids not checked. | Not changed. Both are known limits, described under "What 'nothing ran against Riot' leaves unproven" and "Checks". |

**New stored field.** `solo_sync_missed` holds ids of the player's own ranked games until they arrive. I read it as the same kind of data as the synced games, not a new category. It is in the data download, is cleared when another Riot account is linked, goes with the account, and the privacy page names it.

**What F2 does not cover.** Members' own ranked games no longer push the newest team games off the team pages. Two members who often queue together can still fill the shared rows (100 games of two are 200 rows), and then older team games drop off. Found by the second fresh read, not reproduced.

**Still true on the team page:** its short list of five recent games shows the newest games of any kind, so the members' own ranked games can fill it. Changing what that list means is a team-page decision, so I left it.

## Decisions applied on the owner's behalf

The owner's card `team-companion-solo-decisions-2026-12-09` was unanswered. The overseer applied **six** of its suggestions: four answers and two defaults. The owner chose none of them.

| # | Decision | Applied | Hard to change later? |
|---|---|---|---|
| 1 | Framing | The personal layer for team players, not a standalone solo product | No |
| 2 | Sync model | Sync on visit, no background polling | No |
| 3 | Order | These foundations before the review loop | Nothing in the code |
| 4 | Start | After M160's fresh check | Nothing in the code |
| 5 | Flex queue (440) | Left out unless the player turns it on | No |
| 6 | First sync | **Capped at 100 games** | **Yes.** Later syncs stop at the first complete game, so a higher cap would not bring older games in. That needs new code and two requests per game. |

Two separate kinds of choice:

- **The builder's own, hard to change:** "ahead" at 300 gold, and the minute marks (first frame from 9:59 to 10:30, the same for 15). Frames are not stored, so another rule needs every old timeline from Riot again.
- **The overseer's ruling, hard to change:** names left out of synced games. Bringing them back needs one request per game.

## What "nothing ran against Riot" leaves unproven

- Whether real timelines have the frame times, positions and kill events the numbers rely on, and how often the position is empty.
- How the client and the shared budget behave under Riot's real limits during 202 requests, including "too many requests" answers. The stub's limits are very wide.
- Timelines that arrive late or never, remakes, and the order and completeness of Riot's id pages. A game whose timeline Riot does not have yet counts as complete and is not asked for again.
- Whether 300 gold is a sensible "ahead".
- Migration 18 on the production database. It ran only on in-memory test databases.

## Budget

- Budget 10.0 M, cap 14.0 M, wall 16 h. I cannot read my meter and no meter note reached me, so the metered figure is the overseer's to add.
- Wall: round 1 ran from 03:39 to 05:42 CET on 2026-12-16. The correction round started at 06:33 CET.
- Helpers: none (no Sonnet, Opus or inherit-model agent was started).

## The decisions I am least confident about

1. **Synced games show champions, not names.** This is the overseer's ruling of 2026-12-09. The match page shows the champion where a name is left out.
   - Alternative: fetch the names when a player opens the game (one more Riot request per opened game).
   - Would change my mind: the owner missing the names.
2. **"Already stored" means "stored complete by this sync".** Rows from a team sync or the old button have no derived numbers, so they are fetched once more and do not end the paging. Games that failed are found through the noted ids, not by paging.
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
- Fetches match and timeline for new ids only, oldest first, so a paused sync leaves no gap behind it. Failed games are noted and tried again (see F1).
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

- **Columns, not a table.** The numbers are one-to-one with `player_match`, are read with it, and have the same owner. A separate table would need its own user link, deletion and export treatment and uniqueness rule for no gain. There are 14 fields plus `derived_from` (`timeline`, `events` or `none`), all optional, and `user.solo_sync_flex` and `user.solo_sync_missed`.
- **Migration 18, `solo_rows_backfill`.** 17 stays reserved for M159 round 2. It is additive, can be repeated, and never calls Riot. For stored ranked games with a cached timeline it fills role, side, lane opponent champion and the event-based numbers. Patch and the 10- and 15-minute differences need frames, which were never cached, so a later sync fetches them: up to 20 older games per sync, on top of those found while paging.
- **Minute marks.** The first frame from 9:59 to 10:30 (the same for 15). A shorter game has no value, never a zero.
- **Enemy half.** Split at the line x + y = 14,805 through the map centre (7,375 / 7,430).
- **CS** is lane minions plus jungle monsters.
- **Fixture.** `tests/fixtures/synthetic_ranked_{match,timeline}.json` is **synthetic**, with invented ids and names and a frame for every minute. No real one was supplied, and none could be fetched here. The script that makes it is committed.
- **Other players.** Synced rows carry no name, Riot ID or PUUID of the nine others; a test searches the stored rows for them. The new numbers are stored and exported, but no page shows them yet; the review pages come next. Export covers the new fields; deletion removes the rows that hold them.

### Item 4: derived profile

- `/me` shows the main role (last 50 ranked games) and the core pool (champions behind 80 % of them, at most 5), worked out on read. "Add to pool" acts only on a click.

### Item 5: fixes

- Goals use the newest 20 ranked games, sorted in Rust.
- My games has a queue column, and non-ranked games are hidden behind a switch.
- `docs/RIOT-REGISTRATION-CHECK.md` covers sync on visit, the new fields, and snapshot retention as coded (12 months).

## Privacy page: before and after

| | Before | After |
|---|---|---|
| Ranked games | "For a game you open: the public match data of all ten players and its timeline." | New item: ranked games are synced when you open My games, Learnings or the start page (every ten minutes at most, or sooner when the last sync did not finish) or press the button; every new field is listed, and the noted ids of games that did not arrive. New item: the scoreboard and timeline of each synced game, with the names and Riot account ids of the nine others left out. |
| Opened games | as above | "For a game someone opens: … with their names and Riot account ids, and its timeline." |
| Cached for 12 months | Opened games | Opened and synced games; your Riot name and account id can stay there after you delete your account |
| When Riot is asked | "when you or your team sync, link a Riot ID or scout an opponent" | Visits are named too |

No retention period changed. A new test fails when a `player_match` field is missing from the page.

## Checks

| CI run | Commit | Result |
|---|---|---|
| **49727951635** | `7070771f`, final code tip | **All five jobs succeeded.** Playwright: 234 expected, 0 unexpected, 0 flaky, 0 skipped. 0 slow-request, panic or error lines in the server log |
| 49727825300 | `b901ae44`, new tests without the fix | Failed as intended: 6 new tests failed, 243 integration tests passed |
| 49714678147 | `ae99126f`, round 1 | All five jobs succeeded. Playwright: 234 expected, 0 unexpected |
| 49714484375 | `88a8cfa5` | Playwright: 234 expected, 0 unexpected |
| 49708835917 | `ec97a67d` | Check job succeeded; 1 e2e failure, in my new spec (it looked in the wrong champion-pool tab). Fixed |
| 49707357923 | `8bffdb54` | 2 integration failures: one real fault (next section), one wrong path in my test. Fixed |
| 49703977545 | `abc9dabf`, before branch | 229 expected, 0 unexpected, 1 skipped |

The "Check, lint, unit tests" job runs fmt, both clippy targets, the unit tests and the integration crate. The 100-game data acceptance is the integration test `one_visit_completes_a_hundred_games_and_the_next_asks_for_none`. `ci-check-log.md` is written only on failure, so the one on the branch is that of the intended failure, run 49727825300.

**Design.** `scripts/lint_design.sh`: OK, every rule at zero. `rubric-check.mjs` gives 22 PASS and 14 FIX on each page, before and after, and no verdict changed on the three pages present in both. It was run on the after frames of `ec97a67d`; since then the only change on those pages is the wording of the sync sentence, and I did not run it again. The FIX rows are I1, I2, I6, I8, V1, V2 and V3 and exist on main too, so the rubric is **not** fully passed. The tool printed no rows for A4, I3, I4 and I5, so those were not checked by it. Full output: `rubric-before.md` and `rubric-after.md` in the round folder.

**Frames.** The before frames come from the extra branch `mission/M311-team-companion-solo-foundations-before` (main plus the frames spec). They have no linked-account page, because main has no Riot stub. All frames are in `publish-round-r1/` as `before-*` and `after-*`, at 390 and 1280, with reading-flow versions.

**Refused commands:** none.

## Found on the way

- **My games could miss newer games.** The query sorted by a field of the linked match, which did not order the rows, so its limit kept arbitrary games. Fixed.
- Synced solo games now also reach the Draft Graph's lane-matchup evidence, through the syncing member's own account.
- Items 4 and 5 share the commit `9b82efef`, because both change `me.rs`. The commit order differs from the item order (item 3's columns come first), and the single commits were not compiled one by one.

## R2

Nothing from the scope is left. Optional: what the team page's five recent games should show, a second look for late timelines (N2), and the 300-gold threshold after the first 50 real games.

## Card check

```
$ 71-card-size.sh check .planning/missions/M311/publish-round-r1/entry.json
m311-r1	228
(exit 0)
```

## Card label fix

The publish step refused the card because its link labels had no "(react)" or "(context)" tag. Each of the five labels now ends with the tag of its role; nothing else on the card changed. Checked on a disposable copy of the round folder and an empty stand-in for the app, with the reachability check off:

```
$ publish-preview.sh <copy>/round --live-repo <copy>/live --no-check
> parallax@0.1.0 lint:previews
> node app/test/previews-lint.mjs <copy>/live/app/public/previews/index.json
SKIPPED (--no-check): reachability not verified
(exit 0)
$ previews-lint.mjs <copy>/live/app/public/previews/index.json
(no output)
(exit 0)
$ 71-card-size.sh check entry.json
m311-r1	228
(exit 0)
```

Commit `380186d3` carried an earlier version of this note with two failed checks (exit 1). The stand-in had no `index.json` then; the card was not the cause.
