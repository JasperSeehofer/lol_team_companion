/**
 * A stand-in for the Riot API on this machine (M311), for e2e only. Start it
 * before the server and start the server with RIOT_API_BASE_URL pointing here:
 *
 *   node e2e/riot-stub.mjs 3999
 *   RIOT_API_BASE_URL=http://127.0.0.1:3999 ... lol_team_companion
 *
 * Riot IDs with the tag STUB exist ("Name#STUB"); a name ending in n<k> has
 * k ranked Solo/Duo games, otherwise 12. Every player also has one ARAM game
 * and no Flex games. Any other Riot ID gets a 403, like a rejected key.
 * Games are the synthetic fixture pair (tests/fixtures/synthetic_ranked_*),
 * with id, time, player, champion and result changed per game.
 *
 * Control: GET /__stub/calls?name=<name> counts the requests made for that
 * player by kind; POST /__stub/add?name=<name>&n=<k> plays k more games.
 */
import fs from "node:fs";
import http from "node:http";
import { fileURLToPath } from "node:url";

const PORT = Number(process.argv[2] || process.env.RIOT_STUB_PORT || 3999);
/** Slow enough that a page can be seen syncing, fast enough for a test. */
const DELAY_MS = Number(process.env.RIOT_STUB_DELAY_MS || 100);
const fixture = (name) =>
  JSON.parse(fs.readFileSync(fileURLToPath(new URL(`../tests/fixtures/${name}`, import.meta.url)), "utf8"));
const MATCH = fixture("synthetic_ranked_match.json");
const TIMELINE = fixture("synthetic_ranked_timeline.json");
const HOUR = 3_600_000;
const START = Date.now();

/** puuid -> player */
const players = new Map();

function playerFor(name) {
  const puuid = `stub-${name}`;
  let p = players.get(puuid);
  if (!p) {
    const n = /n(\d+)$/.exec(name);
    p = {
      puuid,
      // Ten thousand ids per player, so no two players share a game.
      base: 8_000_000_000 + players.size * 10_000,
      solo: n ? Number(n[1]) : 12,
      calls: { ids: 0, match: 0, timeline: 0, league: 0 },
    };
    players.set(puuid, p);
  }
  return p;
}

const soloIds = (p) => Array.from({ length: p.solo }, (_, i) => `EUW1_${p.base + p.solo - 1 - i}`);
const aramId = (p) => `EUW1_${p.base + 9_000}`;

/** The player and game number an id belongs to. */
function gameOf(id) {
  const n = Number(id.split("_")[1]);
  for (const p of players.values()) {
    const i = n - p.base;
    if (i === 9_000) return { p, i, aram: true };
    if (i >= 0 && i < p.solo) return { p, i, aram: false };
  }
  return null;
}

const MID = ["Ahri", "Ahri", "Ahri", "Orianna", "Viktor", "Ahri", "Orianna"];

/** Mostly mid (participant 3), every tenth game bot (participant 4). */
const seat = (i) => (i % 10 === 9 ? 3 : 2);

function matchFor(id, { p, i, aram }) {
  const m = structuredClone(MATCH);
  // Oldest first by number, the newest an hour before the stub started.
  const end = START - (p.solo - i) * 5 * HOUR;
  m.metadata.matchId = id;
  m.info.gameId = Number(id.split("_")[1]);
  m.info.gameEndTimestamp = end;
  m.info.gameStartTimestamp = end - m.info.gameDuration * 1000;
  m.info.gameCreation = m.info.gameStartTimestamp - 60_000;
  if (aram) {
    m.info.queueId = 450;
    m.info.gameMode = "ARAM";
    m.info.gameEndTimestamp = START - HOUR;
  }
  const blueWins = i % 3 !== 0;
  for (const q of m.info.participants) q.win = (q.teamId === 100) === blueWins;
  for (const t of m.info.teams) t.win = (t.teamId === 100) === blueWins;
  const me = m.info.participants[seat(i)];
  me.puuid = p.puuid;
  me.kills = 2 + (i % 8);
  me.assists = 3 + (i % 5);
  if (seat(i) === 2) me.championName = MID[i % MID.length];
  if (aram) for (const q of m.info.participants) q.teamPosition = "";
  m.metadata.participants = m.info.participants.map((q) => q.puuid);
  return m;
}

function timelineFor(id, { p, i }) {
  const t = structuredClone(TIMELINE);
  t.metadata.matchId = id;
  t.info.gameId = Number(id.split("_")[1]);
  t.metadata.participants[seat(i)] = p.puuid;
  if (t.info.participants) t.info.participants[seat(i)].puuid = p.puuid;
  return t;
}

function send(res, status, body) {
  res.writeHead(status, {
    "content-type": "application/json",
    // riven sends one request a second until it has seen the limits.
    "x-app-rate-limit": "20000:10",
    "x-app-rate-limit-count": "1:10",
    "x-method-rate-limit": "20000:10",
    "x-method-rate-limit-count": "1:10",
  });
  res.end(JSON.stringify(body));
}

const notFound = (res) => send(res, 404, { status: { status_code: 404, message: "Data not found" } });

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, `http://127.0.0.1:${PORT}`);
  const path = decodeURIComponent(url.pathname);
  let m;
  if (path === "/__stub/health") return send(res, 200, { ok: true });
  if (path === "/__stub/calls") return send(res, 200, playerFor(url.searchParams.get("name")).calls);
  if (path === "/__stub/add") {
    const p = playerFor(url.searchParams.get("name"));
    p.solo += Number(url.searchParams.get("n") || 1);
    return send(res, 200, { solo: p.solo });
  }
  if ((m = /^\/riot\/account\/v1\/accounts\/by-riot-id\/([^/]+)\/([^/]+)$/.exec(path))) {
    if (m[2] !== "STUB") return send(res, 403, { status: { status_code: 403, message: "Forbidden" } });
    return send(res, 200, { puuid: playerFor(m[1]).puuid, gameName: m[1], tagLine: m[2] });
  }
  if ((m = /^\/lol\/match\/v5\/matches\/by-puuid\/([^/]+)\/ids$/.exec(path))) {
    const p = players.get(m[1]);
    if (!p) return notFound(res);
    p.calls.ids += 1;
    const queue = url.searchParams.get("queue");
    const ids = queue === "420" ? soloIds(p) : queue ? [] : [aramId(p), ...soloIds(p)];
    const start = Number(url.searchParams.get("start") || 0);
    const count = Number(url.searchParams.get("count") || 20);
    return send(res, 200, ids.slice(start, start + count));
  }
  if ((m = /^\/lol\/match\/v5\/matches\/([^/]+)(\/timeline)?$/.exec(path))) {
    const game = gameOf(m[1]);
    if (!game) return notFound(res);
    game.p.calls[m[2] ? "timeline" : "match"] += 1;
    await new Promise((r) => setTimeout(r, DELAY_MS));
    return send(res, 200, m[2] ? timelineFor(m[1], game) : matchFor(m[1], game));
  }
  if ((m = /^\/lol\/league\/v4\/entries\/by-puuid\/([^/]+)$/.exec(path))) {
    const p = players.get(m[1]);
    if (!p) return notFound(res);
    p.calls.league += 1;
    return send(res, 200, [
      {
        leagueId: "stub-league",
        puuid: p.puuid,
        queueType: "RANKED_SOLO_5x5",
        tier: "GOLD",
        rank: "II",
        leaguePoints: 47,
        wins: 61,
        losses: 55,
        hotStreak: false,
        veteran: false,
        freshBlood: false,
        inactive: false,
      },
    ]);
  }
  return notFound(res);
});

server.listen(PORT, "127.0.0.1", () => console.log(`Riot stub on http://127.0.0.1:${PORT}`));
