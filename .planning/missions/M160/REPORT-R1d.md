# M160 — REPORT-R1d (fix round for VERIFY-R1b = FIX)

## Budget

- The meter read 15.83 M at the start and 17.87 M before this report, against the 18.2 M stop and the 18.75 M cap.
- Edits were made by one Opus subagent, plus a one-line test fix by me.
- No local cargo ran. Another mission's `land.sh check` held the host for the whole round, so CI was the only build and test gate. `cargo fmt` and `./scripts/lint_design.sh` did run locally; neither is a build.
- I stopped before a fresh atelier critique to stay under 18.2 M.

## The verdict, item by item

| VERIFY-R1b item | State | How / where |
|---|---|---|
| BLOCKING: the stale auto-place Undo could demote a coach or the leader | **Fixed** | See "The security fix" below. Commits on the branch before `4a073a8` (security) and `4a073a8` (atelier, including the `answer_auto_placed` guard), `4b66d28` (test type fix). |
| BLOCKING: 44 px touch targets (auto-place Undo/Keep) | **Fixed** | `ButtonSize::Touch` on Undo and Keep, and on the player-notes Add/Edit note button (`src/pages/team/dashboard.rs`, `src/pages/opponents.rs`). |
| Atelier, checklist | **Fixed** | See "The atelier fixes" below. |
| Atelier, team page (leader and coach) | **Fixed** | See "The atelier fixes" below. |
| Atelier, auto-place (bell shows 1 while requests show none) | **Fixed, smallest reading** | The popover already listed the placement notice. The bell's label now says what it counts (`bell_label`: "1 new member placed", "2 join requests"), with a unit test (`src/components/nav.rs`). |
| Atelier, player notes | **Fixed** | See "The atelier fixes" below. |
| An atelier PASS on the re-captured frames | **Not done** | The frames are re-captured (CI run 48017774402, write-back `61009c6`, `publish-round-r1/frames/after/`), but the atelier re-critique did not run: that would cross the 18.2 M stop. It is the next step for the overseer or the verifier. |
| CI green on the tip after merging origin/main | **Green on `4b66d28`**; the final tip runs now | origin/main had not moved (`dc2ba58`, already merged). Run 48017774402 on `4b66d28`: every job green, Playwright 227/227, server log 0 matching lines, and the integration tests include the three new security cases. The final tip is this report's commit (docs only); see the last section. |
| entry.json summary | **Not refreshed** | Out of budget. Its CI claim still holds (green); the summary does not yet mention R1d's fixes. |

## The security fix

- `auto_placed_at` is now cleared in the same statement or transaction as every place or leadership change:
  - `db::set_member_place`;
  - `db::assign_to_slot`, for both the promoted row and the benched one;
  - `account::hand_over_leadership`.
- `clear_auto_placed(undo)` now requires `roster_type = 'starter'` and a target who is not the leader, in one guarded UPDATE. If no row changes it returns NotFound.
- `answer_auto_placed` applies `may_set_place` when the actor is a coach.
- Integration cases in `tests/integration/team_invites.rs`, all green in CI. Each fails on the old code, because the mark stayed set:
  - made coach, then Undo → NotFound, still coach;
  - leadership handed over, then Undo → NotFound, still leader and starter;
  - benched → the mark is cleared.

## The atelier fixes

**Checklist** (`src/models/guidance.rs`, `src/server/guidance.rs`, unit tests updated):
- Step 1's done label reads "Created, EUW" for the leader. Smallest reading: I took "founder" to mean the current leader.
- Step 2 is "Invite a player" linking to `/team/dashboard#invite` for the leader and coaches. Players see the fact with no button.
- The copy is the critique's one sentence.

**Team page, leader and coach:**
- The "How players join" prose block is removed, which also removes the duplicate "No requests waiting".
- The invite section has `id="invite"`.
- Below `lg`, Invite comes right after Roster.
- A sub-nav with a single tab is hidden.
- e2e updated: `audit-team` and `guidance`.

**Player notes:**
- The preview comes first and is truncated; the button follows; both are left-aligned.
- The notes row sits above the Riot ID row, so Remove is the last control at 390.
- `frames-m160` now captures the expanded frame with the field open and scrolled into view.

## Final tip

This report's commit, on top of the run-48017774402 write-back, is the final tip. Its run starts on push, at `https://api.github.com/repos/JasperSeehofer/lol_team_companion/actions/runs?head_sha=<that sha>`. The commit changes only `.planning/missions/M160/REPORT-R1d.md` against the green `4b66d28` plus its write-back.
