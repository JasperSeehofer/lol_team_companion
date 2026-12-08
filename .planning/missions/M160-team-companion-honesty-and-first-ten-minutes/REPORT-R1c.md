# M160 — REPORT-R1c (finishing round: no new items, no fix round)

## Budget

- The meter read **12.63 M** at the start and **14.89 M** before this report, against a 17.0 M cap and the 15.5 M stop. The stop was not reached.
- I verified nothing locally: no cargo and no local tests. The host rules held (no mission-land unit was running, and MemAvailable was above 2 GB). CI was the only gate.

## Shas

- origin/main `dc2ba58` and the branch's write-back `48a92e7` were as the brief said; nothing had moved since 2026-12-01.
- Merged `dc2ba58` → `476834c`.
  - The only conflict was the Playwright spec list in `ci.yml`.
  - I resolved it as the union and added `frames-m149.spec.ts`.
  - The merge brought M149's `ubuntu-24.04` pins for the e2e and image jobs. That pin is what fixes the "Install e2e dependencies" failures; R1b's "outside outage" diagnosis was wrong.
- The helper branch `mission/M160-team-companion-honesty-and-first-ten-minutes-before` got the same merge at `94b63b3`.
  - Its `ci.yml` keeps its one-spec Playwright line and `MISSION_FRAMES_SUB: before`.
  - **It is CI-only and must never be merged.**

## CI

| Run | Sha | Result |
|---|---|---|
| 47949304304 | `476834c` (merge) | Playwright ran: 228 tests, **1 failure, `tree-meta.spec.ts:17`** (`tree-title` not found). Every other job green. No `link.rs:161` panic. |
| 47949308812 | `94b63b3` (before helper) | Frames written. The only failure is the tree capture, which only works with item 9. |
| **47958674648** | **`627d938`** (item 9 reverted) | **Green on all five jobs.** Playwright: 227 tests, 0 failures, 0 flaky. Server log: 0 matching lines. |

This report's own commit is the final tip; its run is listed in the closing section.

## VERIFY-R1's five blocking findings

| # | Finding | State | Where |
|---|---|---|---|
| 1 | CI red on the tip (`tree-meta`) | **Fixed by moving item 9 to R2.** CI is green without it (run 47958674648). | `627d938` |
| 2 | Item 9 ships broken | **Reverted to R2**, per the R1b ruling (one red run where Playwright ran). | `3bf47f1`, `37d27ee` and `1c858e3` reverted in `d676deb`/`1661b1d`. Item 9's CHANGELOG line and its frames capture were removed in `627d938`. The `tree-meta` entry is out of `ci.yml`. `update_tree_meta` is an orphan again, waiting for R2. |
| 3 | Server panic at `leptos_router` `link.rs:161` | **It predates the branch and was absent here.** It is on main's M148 run 39007209640 (`ba0c92b`, 2026-10-17). Neither R1c run logged it (0 matching lines). Not fixed; it is a Harden candidate. | `REPORT-R1b.md`; `ci-e2e-summary.md` of both runs |
| 4 | Item 11, CHANGELOG | **Fixed.** It covers items 1–8 (the tree line was removed with item 9). | `acfd6b0`, `627d938` |
| 5 | UI DoD: frame strips, atelier, rubric | **Mostly done; the atelier verdict is FIX.** | see the next two sections |

On finding 5:
- The `frames-m160` before strip (main `dc2ba58`) and after strip (run 47958674648) are both captured, at 390 and 1280 plus a flow frame, for 10 surfaces.
- The atelier verdict is **FIX** (polish only), in `publish-round-r1/atelier-frames-critique.md`.
- The rubric output is in `publish-round-r1/rubric-check.md`.
- Frames: `publish-round-r1/frames/{before,after}/{solo-nav,no-team-draft,no-team-game-plan,no-team-post-game,checklist,team-page-none,team-page-leader,team-page-coach,auto-place,player-notes}-*.png`, plus `solo-nav-menu-390.png` and `player-notes-expanded-1280.png`.

## Atelier frame critique (FIX on polish; nothing structural)

**PASS:** solo-nav, the three no-team pages (draft, game plan, post-game), and team-page-none.

**FIX, recorded for R2** (no fix round in this session):
- **Checklist:** for a founder, step 1's done label should name the region ("Created, EUW"). Step 2 should be "Invite a player →" linking to `#invite`, with one sentence of copy.
- **Team page, leader and coach:** remove the "How players join" prose block, which repeats "No requests waiting". Hide the single-tab Team sub-nav. At 390, put Invite right after Roster.
- **Auto-place:**
  - The Undo and Keep buttons are about 28 px tall at 390; they need the 44 px touch size.
  - The bell shows "1" while Join requests shows none. The likely cause is the new `auto_placed` count, which the bell adds in. This needs checking before the next round.
- **Player notes:**
  - Left-align "Edit note", put the preview before the button, and separate the note from Remove at 390.
  - `player-notes-expanded-1280.png` is the same picture as the flow frame. It needs a new capture with the field open and scrolled into view.
- **Two stale atelier cards:**
  - Card (b) said coaches see no join requests. M148's rule lets coaches answer them, so the page is right.
  - Card (d) asked for a toast. The callout that shipped is accepted instead.
- **Outside M160:** stacked toasts cover the opponents page. This belongs on the bug board.

## Rubric (CI's `rubric-check.mjs`, run 47958674648)

- **Harness limit:** the harness covers public pages only, so `/auth/login`, register and reset. M160's surfaces are all signed in, so the rubric says nothing about them; the atelier frame critique stands in for it.
- On the public pages the results match M148's:
  - **PASS:** A1–A3, I7, V1, V4.
  - **FIX:** I1, I2, I6, I8 and V2, V3. I1, I2, I6 and I8 are heuristic "GUESS" checks that don't apply to signed-out forms. V2 (off-scale spacing) and V3 (characters per line) were not changed by M160.

## Also done this round

- Fixed the `noteText` scope in `frames-m160.spec.ts` (`627d938`).
- Copied the before frames from the helper branch into this mission's folder (`603970c`).
- Removed the after frames of the tree surface.

## R2 (carried)

- Item 9: tree meta, specs `item9-spec.md` and `item9-fix1.md`. CI showed the title Suspense still never resolves after Create.
- Item 10: the lesson pipeline (`item10-spec.md`).
- The atelier FIX list above.
- Item 8's `aria-expanded`.
- The F05 sites in `game_plan.rs`, `post_game.rs` and `draft.rs`.
- The intermittent `link.rs:161` panic.

## Final tip

The final tip is this report's commit. Its own CI run is the done criterion: green, Playwright included, on that exact sha. Its write-back is not pulled.
