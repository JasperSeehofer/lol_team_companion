# M160 publish round r1: atelier frame-strip critique

Mode: critique of frame strips. Before = `frames/before/` (main dc2ba58); after = `frames/after/` (branch, CI run 47949304304). Judged against this repo's `docs/DESIGN.md` / `input.css` (Survey) and my item-0 cards (`../atelier-critique-r1.md`, cards a to d). Tree meta is out of scope (deferred to R2).

Capture note: I made no new captures. I judged the CI stills only (390 full page, 1280 full page, 1280 -flow viewport, plus `solo-nav-menu-390` and `player-notes-expanded-1280`). Nothing on these surfaces moves, so no motion strip was needed. I did not recompute contrast from pixels: these surfaces only reuse existing tokens. I did not run `rubric-check.mjs` or the UX checklist, so this is a craft review of the frames, not a full critique-mode pass. Process: this run had no subagent tool, so I could not follow the "Opus edits / Sonnet reads" clause. I did the reads and wrote this one file myself. I touched no app file.

## Verdicts

| Surface | Verdict | One line |
|---|---|---|
| solo-nav | PASS | Prep, Review and Team are gone (not greyed out). The bar reads Match Day / You / Find or create a team, and the phone menu has no empty group headings. |
| no-team-draft | PASS | Before: a full draft editor that could not save (a dishonest control surface). After: one plain empty state that names what is missing. |
| no-team-game-plan | PASS | Same pattern, and the copy is specific to the page ("written for your team's starting five"). |
| no-team-post-game | PASS | The editor full of controls that do nothing is gone. The copy is specific to the page. |
| checklist | FIX | Invite moved to step 2 as agreed, but the step 1 done label and the step 2 button still miss card (a)/(b). |
| team-page-none | PASS | Create and join sit side by side at 1280 and stack at 390 with create first. Chalk "Create team" is the one primary action. |
| team-page-leader | FIX | The merge works, but it added the "How players join" prose that card (b) said to delete, and the request line now appears twice. |
| team-page-coach | FIX | Same prose block. Otherwise right: Leave team, coach-scoped roster hint, invite panel. |
| auto-place | FIX | An inline Callout with Undo/Keep beats the toast in card (d). Undo/Keep are too small at 390, and the bell count needs checking. |
| player-notes | FIX | Collapsed by default (Law 11 holds), but "Edit note" floats centred, the preview sits below its own button, and the expanded frame shows nothing expanded. |

**Overall: FIX.** No REJECT. Every structural decision landed: hubs filtered by team, honest no-team walls, one team page, notes collapsed. What is left is copy and alignment debt plus one capture gap. None of it changes a primitive. The signature moment to show the owner first is the before/after of **no-team-draft** at 1280: from a full editor that could not save to three lines and one button.

## Per surface (before -> after)

**solo-nav.** Before: five hubs, and three of them led to a wall. After: `Match Day · You · Find or create a team`. The phone menu has TODAY / YOU / the link / COMMUNITY. Matches card (a). Nits (optional): the link sits inline after "You", not right-aligned as in the card. That is acceptable, because a right-aligned link next to the Go to box would compete with it. The phone menu has an empty band above "Find or create a team" (y≈465 to 490 on `solo-nav-menu-390`): a row height of padding with no heading. Drop it or turn it into a hairline (`border-rule`) in the phone menu `Sheet` in `src/components/nav.rs`.

**no-team-draft / game-plan / post-game.** Before, all three rendered editors that a user without a team could not save. That broke the honesty rule (MISSION section 6). After: eyebrow, title, H2 "{Things} belong to a team", two sentences, outline "Find or create a team". Nav highlighting stays honest: no hub is marked active. Optional: the button is the only action in the view, so DESIGN 6.9 "one primary action per view" would allow chalk. I leave the outline as it is, because the nav link already carries the same target and chalk would make this wall shout. The post-game eyebrow changed from "POST-GAME" to "REVIEWS", which matches the hub language. Fine.

**checklist** (`src/models/guidance.rs`, `src/components/guidance.rs`).
- Step 1 done reads only "Done". My recorded decision was a done label that names the choice: "Created, EUW" for founders and plain "Done" for joiners. Add the region to the founder's done label. This is the cheap way to make a wrong region discoverable.
- Step 2's button reads "How teammates join →". For a leader or coach it should be the action: "Invite a player →" to `/team/dashboard#invite`. Today it points at the prose block that should be deleted (see below). For a player, keep it as a team fact with no button.
- Step 2 copy says "team page" twice in one sentence. Cut it to: "The leader or a coach sends an invite link from the team page; players with an account ask to join there."
- 390: fine. The steps stack and the Next/To do labels stay right-aligned.

**team-page-none.** Clean, and much better than before (a wall that sent people to a second page). Nit: card (b)'s line "Have an invite link? Open it; it adds you to the team." is missing. Add it under Join if it fits. It is the main way invited joiners arrive.

**team-page-leader** (`src/pages/team/dashboard.rs`).
- Delete the "How players join" section (eight lines of prose that repeat the Invite panel's own text). Card (b): "Delete 'How players join' prose; keep ONE sentence under Invite."
- The line "No requests waiting right now. Answer under 'Join requests'" sits directly above a "Join requests" section that says "No requests waiting." It is the same fact stated twice, and it goes once the prose block goes.
- The Team hub's sub-nav now has one tab ("Team"). A sub-nav with one item is chrome with no choice. Hide the sub-nav row when a hub has a single page (`src/components/nav.rs`).
- 390: Invite comes after Recent games and Pool gaps (y≈1160 of 2576). Card (b) puts it straight after Roster at 390, because checklist step 2 sends people there. Reorder the single-column DOM, or use `order-*` below `lg`. Keep the reading order and the tab order the same.
- Good: the "Roster and joining" button is gone, there is no Roster tab, the header keeps Edit team quiet, and requests sit above team notes.

**team-page-coach.** The same "How players join" deletion applies. Everything else is right: "Leave team" instead of Edit, "The leader makes coaches and removes players" in the roster hint, "you or the leader place them" in the invite copy, and the full link with Copy and Disable. Coaches seeing Join requests is consistent with the M148 rule that coaches answer them, which supersedes card (b)'s "no #requests for coach" (my card was stale on this point).

**auto-place.** It ships as an inline info Callout ("auto_… joined as Mid starter." with Undo and Keep) under the header, not as a toast. I accept the deviation: a notice that waits for the leader is more honest than one that disappears. The player also shows in MID on the roster, as card (d) required. Fixes:
- 390: Undo and Keep render about 28 px tall. Use `size=Touch` (44 px) on both buttons in the Callout's action row.
- The nav bell shows "1" while Join requests says "No requests waiting." If the bell counts this placement notice, its `aria-label` and tooltip must say so ("1 new member placed"). If it counts requests, the two numbers contradict each other. Check this before PASS.
- Copy matches the card ("joined as Mid starter", role written out, no "automatically").

**player-notes** (`src/pages/opponents.rs`, PlayerRow).
- Law 11 holds: in the flow frame, no row has a textarea open, and the preview is closed.
- "Edit note" is a quiet button centred in the row at 1280 and at 390. Nothing else on the row is centred. Left-align it with the Riot ID field. At 1280 it can also sit inline after Refresh/Remove, per card (c).
- The preview ("This player is very aggressive in lane") renders below the button as a free line. Put it on one line first, `text-secondary truncate`, with the button after it, so the note reads as part of the row and the button as its control.
- At 390, "Remove" and "Edit note" are two centred text buttons stacked under each other. They read as one list. Separate them, and keep Remove last.
- Capture gap: `player-notes-expanded-1280.png` is the same image as the -flow frame (viewport at the top of the page, toasts showing). The expanded field is never in view, so I cannot judge it. Recapture with the row scrolled into view and the field expanded.
- Outside M160 scope (FYI): two stacked toasts ("Opponent added", "Mid player added") cover the "Players" heading at 1280 and the Name field at 390 in the flow frame. That is the noise card (d) warned about. Hand it to the bug board, not this round.

## Staleness flags
- STALE: `.planning/missions/M160-…/atelier-critique-r1.md` card (b): "Coach: … No `#requests`" contradicts the M148 rule that coaches answer join requests (CLAUDE.md, Security model). The render is right and the card is wrong.
- STALE: same file, card (d) prescribes a toast; the shipped inline Callout supersedes it (accepted above).
