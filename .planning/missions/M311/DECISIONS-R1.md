# M311 R1 — least-confident decisions (written before the code, 2026-12-16)

REPORT-R1.md carries the final version of this list.

1. **Test seam = a local stub server behind a loopback-only base URL** (`RIOT_API_BASE_URL`), not a trait. Alternative: a trait with an in-memory fake. Would change my mind: riven refusing a base URL, or the owner not wanting the variable to exist in a production build (it accepts 127.0.0.1 and localhost only).
2. **"Already stored" means "stored by this sync"**: a row from a team sync or the old button has no derived block, so it is fetched once more instead of ending the paging. Alternative: stop at any stored id (fewer requests, but leaves holes the old sync made). Would change my mind: a budget problem at Riot.
3. **Columns on `player_match`**, not a `player_match_solo` table. Would change my mind: a second derived block per game (other importer versions side by side).
4. **Synced games open without the other players' names** (the overseer's ruling), showing champions instead. Alternative: fetch the names when the game is opened (one more request per opened game). Would change my mind: the owner missing the names.
5. **"Ahead" = at least 300 gold over the lane opponent at the last minute mark before the death.** Alternative: team gold, or 500. Would change my mind: the first 50 real games.
