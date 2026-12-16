//! M311: the solo sync against a stub of the Riot API on this machine (an
//! axum server on 127.0.0.1 serving the synthetic fixture pair). Which games
//! are asked for, what is stored, that a second visit asks for nothing, that
//! a sync stopped by the budget goes on where it stopped, and that nothing
//! of the nine other players is kept.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use surrealdb::{engine::local::Db, types::SurrealValue, Surreal};

use crate::common;
use lol_team_companion::models::match_data::{
    identities_withheld, ranked_profile, SoloStats, SoloSyncState, SoloSyncStatus, DERIVED_EVENTS,
    DERIVED_NONE, DERIVED_TIMELINE, QUEUE_FLEX, QUEUE_SOLO,
};
use lol_team_companion::server::rate_limit::RiotBudget;
use lol_team_companion::server::riot::{self, RiotClient};
use lol_team_companion::server::solo_sync::{self, Player};
use lol_team_companion::server::{account, db};

const MATCH: &str = include_str!("../fixtures/synthetic_ranked_match.json");
const TIMELINE: &str = include_str!("../fixtures/synthetic_ranked_timeline.json");
/// The fixture's participant 3 (mid, Ahri) is the synced player.
const ME: &str = "synthetic-puuid-03";

// ---------------------------------------------------------------------------
// The stub
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Stub {
    /// Match ids by queue, oldest first.
    games: HashMap<i32, Vec<String>>,
    /// Ids Riot lists but answers with this status.
    broken: HashMap<String, u16>,
    /// Ids without a timeline.
    no_timeline: HashSet<String>,
    /// Every request: "ids 420", "match EUW1_1", "timeline EUW1_1", "league".
    calls: Vec<String>,
}

type Shared = Arc<Mutex<Stub>>;

impl Stub {
    fn with(queue: i32, ids: impl IntoIterator<Item = u64>) -> Shared {
        let mut s = Stub::default();
        s.add(queue, ids);
        Arc::new(Mutex::new(s))
    }

    fn add(&mut self, queue: i32, ids: impl IntoIterator<Item = u64>) {
        self.games
            .entry(queue)
            .or_default()
            .extend(ids.into_iter().map(|n| format!("EUW1_{n}")));
    }
}

fn answer(status: u16, body: Value) -> Response {
    (
        StatusCode::from_u16(status).unwrap(),
        // riven sends one request a second until it has seen the limits.
        [
            ("x-app-rate-limit", "20000:10"),
            ("x-app-rate-limit-count", "1:10"),
            ("x-method-rate-limit", "20000:10"),
            ("x-method-rate-limit-count", "1:10"),
        ],
        Json(body),
    )
        .into_response()
}

fn number(id: &str) -> i64 {
    id.split_once('_').unwrap().1.parse().unwrap()
}

async fn ids(
    State(stub): State<Shared>,
    Path(_puuid): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let mut s = stub.lock().unwrap();
    let queue: Option<i32> = q.get("queue").map(|v| v.parse().unwrap());
    s.calls.push(match queue {
        Some(q) => format!("ids {q}"),
        None => "ids any".to_string(),
    });
    let mut list: Vec<String> = s
        .games
        .iter()
        .filter(|(k, _)| queue.is_none_or(|q| q == **k))
        .flat_map(|(_, v)| v.clone())
        .collect();
    list.sort_by_key(|id| std::cmp::Reverse(number(id)));
    let n = |k: &str, d: usize| q.get(k).map(|v| v.parse().unwrap()).unwrap_or(d);
    let page: Vec<String> = list
        .into_iter()
        .skip(n("start", 0))
        .take(n("count", 20))
        .collect();
    answer(200, json!(page))
}

async fn one_match(State(stub): State<Shared>, Path(id): Path<String>) -> Response {
    let mut s = stub.lock().unwrap();
    s.calls.push(format!("match {id}"));
    if let Some(status) = s.broken.get(&id) {
        return answer(*status, json!({"status": {"status_code": status}}));
    }
    let Some(queue) = s
        .games
        .iter()
        .find(|(_, v)| v.contains(&id))
        .map(|(q, _)| *q)
    else {
        return answer(404, json!({"status": {"status_code": 404}}));
    };
    let mut m: Value = serde_json::from_str(MATCH).unwrap();
    m["metadata"]["matchId"] = json!(id);
    m["info"]["queueId"] = json!(queue);
    // A higher number is a later game.
    m["info"]["gameEndTimestamp"] = json!(1_700_000_000_000_i64 + number(&id) * 60_000);
    answer(200, m)
}

async fn timeline(State(stub): State<Shared>, Path(id): Path<String>) -> Response {
    let mut s = stub.lock().unwrap();
    s.calls.push(format!("timeline {id}"));
    if s.no_timeline.contains(&id) {
        return answer(404, json!({"status": {"status_code": 404}}));
    }
    let mut t: Value = serde_json::from_str(TIMELINE).unwrap();
    t["metadata"]["matchId"] = json!(id);
    answer(200, t)
}

async fn league(State(stub): State<Shared>, Path(puuid): Path<String>) -> Response {
    stub.lock().unwrap().calls.push("league".into());
    answer(
        200,
        json!([{
            "leagueId": "stub", "puuid": puuid, "queueType": "RANKED_SOLO_5x5",
            "tier": "GOLD", "rank": "II", "leaguePoints": 47, "wins": 61, "losses": 55,
            "hotStreak": false, "veteran": false, "freshBlood": false, "inactive": false
        }]),
    )
}

/// Serve `stub` on a free port; the address ends with the test's runtime.
async fn serve(stub: &Shared) -> String {
    let app = Router::new()
        .route("/lol/match/v5/matches/by-puuid/{puuid}/ids", get(ids))
        .route("/lol/match/v5/matches/{id}", get(one_match))
        .route("/lol/match/v5/matches/{id}/timeline", get(timeline))
        .route("/lol/league/v4/entries/by-puuid/{puuid}", get(league))
        .with_state(stub.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

fn client(url: &str, budget: RiotBudget) -> Arc<RiotClient> {
    Arc::new(RiotClient::with_base_url(
        Some("RGAPI-stub".into()),
        budget,
        url,
    ))
}

fn plenty() -> RiotBudget {
    RiotBudget::new(100_000, 100_000)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

async fn linked_player(d: &Arc<Surreal<Db>>, name: &str) -> Player {
    let user_id = db::create_user(d, name.into(), format!("{name}@example.com"), "hash".into())
        .await
        .unwrap();
    db::update_user_riot(d, user_id.clone(), ME.into(), "Me#TEST".into())
        .await
        .unwrap();
    Player {
        user_id,
        puuid: ME.into(),
        platform: riot::platform_for(&[None]),
    }
}

/// Wait for the player's sync to end.
async fn finished(p: &Player) -> SoloSyncStatus {
    for _ in 0..3000 {
        let s = solo_sync::status(&p.user_id);
        if !s.is_running() {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the sync did not end: {:?}", solo_sync::status(&p.user_id));
}

async fn visit(d: &Arc<Surreal<Db>>, c: &Arc<RiotClient>, p: &Player) -> SoloSyncStatus {
    solo_sync::visit(d, c.clone(), p.clone(), async { true })
        .await
        .unwrap()
}

/// As if the last finished sync was eleven minutes ago.
async fn eleven_minutes_later(d: &Surreal<Db>, p: &Player) {
    d.query("UPDATE type::record('user', $k) SET last_solo_sync = time::now() - 11m WHERE last_solo_sync != NONE")
        .bind(("k", p.user_id.trim_start_matches("user:").to_string()))
        .await
        .unwrap()
        .check()
        .unwrap();
}

fn calls(stub: &Shared) -> Vec<String> {
    stub.lock().unwrap().calls.clone()
}

/// Requests by kind since the last look.
fn take_calls(stub: &Shared) -> BTreeMap<String, usize> {
    let mut kinds = BTreeMap::new();
    for c in std::mem::take(&mut stub.lock().unwrap().calls) {
        *kinds
            .entry(c.split(' ').next().unwrap().to_string())
            .or_insert(0) += 1;
    }
    kinds
}

fn kinds(list: &[(&str, usize)]) -> BTreeMap<String, usize> {
    list.iter().map(|(k, n)| (k.to_string(), *n)).collect()
}

async fn stats(d: &Surreal<Db>, p: &Player, n: u64) -> SoloStats {
    db::get_solo_stats(d, &p.user_id, &format!("EUW1_{n}"))
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("EUW1_{n} is not stored"))
}

/// The fixture game's block for participant 3 (see `solo_metrics`).
fn expected() -> SoloStats {
    SoloStats {
        team_position: Some("MIDDLE".into()),
        side: Some("blue".into()),
        patch: Some("15.24".into()),
        lane_opponent_champion: Some("Syndra".into()),
        deaths_pre10: Some(2),
        first_death_ms: Some(245_000),
        cs_diff_10: Some(8),
        cs_diff_15: Some(3),
        gold_diff_10: Some(160),
        gold_diff_15: Some(-440),
        xp_diff_10: Some(-150),
        xp_diff_15: Some(-225),
        deaths_while_ahead: Some(1),
        deaths_enemy_half: Some(2),
        derived_from: Some(DERIVED_TIMELINE.into()),
    }
}

async fn count(d: &Surreal<Db>, table: &str) -> i64 {
    #[derive(Debug, serde::Deserialize, SurrealValue)]
    struct N {
        n: i64,
    }
    let mut r = d
        .query(format!("SELECT count() AS n FROM {table} GROUP ALL"))
        .await
        .unwrap();
    let rows: Vec<N> = r.take(0).unwrap();
    rows.first().map(|n| n.n).unwrap_or(0)
}

/// A game stored the way the old button and the team sync store it.
async fn store_plain(d: &Surreal<Db>, p: &Player, n: u64) {
    db::store_matches(
        d,
        &p.user_id,
        vec![riot::MatchData {
            match_id: format!("EUW1_{n}"),
            queue_id: QUEUE_SOLO,
            game_duration: 1450,
            game_end_epoch_ms: Some(1_700_000_000_000 + n as i64 * 60_000),
            champion: "Ahri".into(),
            kills: 5,
            deaths: 4,
            assists: 6,
            cs: 180,
            vision_score: 20,
            damage: 20_000,
            win: true,
        }],
    )
    .await
    .unwrap();
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

/// The mission's data acceptance: 100 ranked games, one visit, every game
/// complete; a second visit asks for no match and no timeline.
#[tokio::test(flavor = "multi_thread")]
async fn one_visit_completes_a_hundred_games_and_the_next_asks_for_none() {
    let d = common::test_db().await;
    let p = linked_player(&d, "hundred").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=100);
    let c = client(&serve(&stub).await, plenty());

    let started = visit(&d, &c, &p).await;
    assert_eq!(started.state, SoloSyncState::Running);
    assert_eq!((started.new_games, started.older_games), (100, 0));
    let done = finished(&p).await;
    assert_eq!((done.state, done.done), (SoloSyncState::Done, 100));
    assert_eq!(
        take_calls(&stub),
        kinds(&[("ids", 1), ("match", 100), ("timeline", 100), ("league", 1)])
    );
    assert_eq!(count(&d, "player_match").await, 100);
    for n in 1..=100 {
        assert_eq!(stats(&d, &p, n).await, expected(), "game {n}");
    }

    // Inside ten minutes: no request at all.
    assert_eq!(visit(&d, &c, &p).await, SoloSyncStatus::default());
    assert_eq!(take_calls(&stub), kinds(&[]));
    // Later, without a new game: the one page of ids.
    eleven_minutes_later(&d, &p).await;
    assert_eq!(visit(&d, &c, &p).await.state, SoloSyncState::Done);
    assert_eq!(take_calls(&stub), kinds(&[("ids", 1)]));
    // That finished sync counts: quiet again.
    visit(&d, &c, &p).await;
    assert_eq!(take_calls(&stub), kinds(&[]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sync_stops_at_a_known_game() {
    let d = common::test_db().await;
    let p = linked_player(&d, "known").await;
    // 130 games exist: the first sync takes the newest 100.
    let stub = Stub::with(QUEUE_SOLO, 1001..=1130);
    let c = client(&serve(&stub).await, plenty());
    visit(&d, &c, &p).await;
    assert_eq!(finished(&p).await.new_games, 100);
    assert!(db::get_solo_stats(&d, &p.user_id, "EUW1_1030")
        .await
        .unwrap()
        .is_none());
    take_calls(&stub);

    stub.lock().unwrap().add(QUEUE_SOLO, 1131..=1133);
    eleven_minutes_later(&d, &p).await;
    visit(&d, &c, &p).await;
    assert_eq!(finished(&p).await.new_games, 3);
    assert_eq!(
        calls(&stub),
        [
            "ids 420",
            "match EUW1_1131",
            "timeline EUW1_1131",
            "match EUW1_1132",
            "timeline EUW1_1132",
            "match EUW1_1133",
            "timeline EUW1_1133",
            "league"
        ],
        "only the new games, oldest first"
    );

    // The page shows the newest first, with the queue.
    let recent = db::get_solo_matches(&d, &p.user_id, Some(&[QUEUE_SOLO, QUEUE_FLEX]), 20)
        .await
        .unwrap();
    let ids: Vec<&str> = recent.iter().map(|m| m.match_id.as_str()).collect();
    assert_eq!(&ids[..3], ["EUW1_1133", "EUW1_1132", "EUW1_1131"]);
    assert_eq!(recent.len(), 20);
    assert_eq!(recent[0].queue_id, QUEUE_SOLO);
}

#[tokio::test(flavor = "multi_thread")]
async fn more_than_a_page_since_the_last_sync_loses_no_game() {
    let d = common::test_db().await;
    let p = linked_player(&d, "longbreak").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=3);
    let c = client(&serve(&stub).await, plenty());
    visit(&d, &c, &p).await;
    finished(&p).await;
    take_calls(&stub);

    stub.lock().unwrap().add(QUEUE_SOLO, 4..=123);
    eleven_minutes_later(&d, &p).await;
    assert_eq!(visit(&d, &c, &p).await.new_games, 120);
    finished(&p).await;
    let made = take_calls(&stub);
    assert_eq!((made["ids"], made["match"]), (2, 120));
    assert_eq!(count(&d, "player_match").await, 123);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_busy_budget_pauses_the_sync_and_the_next_visit_goes_on() {
    let d = common::test_db().await;
    let p = linked_player(&d, "busy").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=30);
    let url = serve(&stub).await;
    // 40 requests, then nothing for a long time.
    let small = client(&url, RiotBudget::new(1000, 20));
    visit(&d, &small, &p).await;
    let paused = finished(&p).await;
    assert_eq!(paused.state, SoloSyncState::Stopped);
    assert!(paused.message.unwrap().contains("Riot is busy"));
    assert!(paused.done > 0 && paused.done < 30, "{}", paused.done);
    let first = calls(&stub);
    assert!(first.len() <= 40 - riot::SYNC_RESERVE as usize + 2);
    assert!(first.contains(&"match EUW1_1".to_string()), "oldest first");

    // Not finished, so the next visit is due at once.
    let c = client(&url, plenty());
    assert_eq!(visit(&d, &c, &p).await.new_games, 30 - paused.done);
    assert_eq!(finished(&p).await.state, SoloSyncState::Done);
    let mut matches: Vec<String> = calls(&stub)
        .into_iter()
        .filter(|c| c.starts_with("match "))
        .collect();
    assert_eq!(matches.len(), 30, "no game is fetched twice");
    matches.sort();
    matches.dedup();
    assert_eq!(matches.len(), 30);
    assert_eq!(count(&d, "player_match").await, 30);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_riot_failed_to_deliver_is_tried_again() {
    let d = common::test_db().await;
    let p = linked_player(&d, "gap").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=6);
    stub.lock().unwrap().broken.insert("EUW1_3".into(), 403);
    let c = client(&serve(&stub).await, plenty());
    visit(&d, &c, &p).await;
    let s = finished(&p).await;
    assert_eq!((s.state, s.done), (SoloSyncState::Stopped, 5));
    assert!(s.message.is_some());

    stub.lock().unwrap().broken.clear();
    take_calls(&stub);
    visit(&d, &c, &p).await;
    assert_eq!(finished(&p).await.state, SoloSyncState::Done);
    assert!(calls(&stub).contains(&"match EUW1_3".to_string()));
    assert_eq!(take_calls(&stub)["match"], 1);
    assert_eq!(stats(&d, &p, 3).await, expected());
}

/// Games stored without the block (the old button, the team sync) do not end
/// the paging, and one sync completes them.
#[tokio::test(flavor = "multi_thread")]
async fn older_rows_are_completed_once() {
    let d = common::test_db().await;
    let p = linked_player(&d, "older").await;
    for n in [2, 4] {
        store_plain(&d, &p, n).await;
    }
    let stub = Stub::with(QUEUE_SOLO, 1..=5);
    // Riot has no timeline for one of them: complete, without numbers.
    stub.lock().unwrap().no_timeline.insert("EUW1_4".into());
    // And does not have one stored game at all any more.
    store_plain(&d, &p, 900).await;
    let c = client(&serve(&stub).await, plenty());
    let s = visit(&d, &c, &p).await;
    assert_eq!((s.new_games, s.older_games), (3, 3));
    assert_eq!(finished(&p).await.state, SoloSyncState::Done);
    assert_eq!(count(&d, "player_match").await, 6, "no row twice");
    assert_eq!(stats(&d, &p, 2).await, expected());
    let four = stats(&d, &p, 4).await;
    assert_eq!(four.derived_from.as_deref(), Some(DERIVED_NONE));
    assert_eq!(four.lane_opponent_champion.as_deref(), Some("Syndra"));
    assert_eq!(four.deaths_pre10, None);
    let gone = stats(&d, &p, 900).await;
    assert_eq!(gone.derived_from.as_deref(), Some(DERIVED_NONE));

    take_calls(&stub);
    eleven_minutes_later(&d, &p).await;
    visit(&d, &c, &p).await;
    assert_eq!(take_calls(&stub), kinds(&[("ids", 1)]));
}

#[tokio::test(flavor = "multi_thread")]
async fn flex_is_fetched_only_when_turned_on() {
    let d = common::test_db().await;
    let p = linked_player(&d, "flex").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=2);
    stub.lock().unwrap().add(QUEUE_FLEX, 11..=13);
    let c = client(&serve(&stub).await, plenty());
    visit(&d, &c, &p).await;
    finished(&p).await;
    assert!(!calls(&stub).contains(&"ids 440".to_string()));
    assert_eq!(count(&d, "player_match").await, 2);

    db::set_solo_sync_flex(&d, &p.user_id, true).await.unwrap();
    eleven_minutes_later(&d, &p).await;
    visit(&d, &c, &p).await;
    assert_eq!(finished(&p).await.new_games, 3);
    assert_eq!(stats(&d, &p, 12).await, expected());
}

/// The button reads the ranked standing without a new game too, and stores
/// the score line of games in other queues.
#[tokio::test(flavor = "multi_thread")]
async fn the_button_adds_other_queues_and_the_standing() {
    let d = common::test_db().await;
    let p = linked_player(&d, "button").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=2);
    stub.lock().unwrap().add(450, [7]);
    let c = client(&serve(&stub).await, plenty());
    solo_sync::start(&d, c.clone(), p.clone(), true)
        .await
        .unwrap();
    assert_eq!(finished(&p).await.new_games, 3);
    assert_eq!(
        take_calls(&stub),
        kinds(&[("ids", 2), ("match", 3), ("timeline", 2), ("league", 1)])
    );
    let all = db::get_solo_matches(&d, &p.user_id, None, 20)
        .await
        .unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(stats(&d, &p, 7).await, SoloStats::default());

    let again = solo_sync::start(&d, c, p.clone(), true).await.unwrap();
    assert_eq!(again.state, SoloSyncState::Done);
    assert_eq!(take_calls(&stub), kinds(&[("ids", 2), ("league", 1)]));
    assert!(
        db::get_latest_ranked_snapshot(&d, &p.user_id, "RANKED_SOLO_5x5")
            .await
            .unwrap()
            .is_some()
    );
}

/// The overseer's ruling: rows a sync writes never carry another player's
/// name or PUUID; a game somebody opened keeps what it has.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_of_the_other_players_is_stored() {
    let d = common::test_db().await;
    let p = linked_player(&d, "private").await;
    // Game 2 was opened before the sync.
    let m = serde_json::from_str(MATCH).unwrap();
    let t = serde_json::from_str(TIMELINE).unwrap();
    let full = riot::full_match_from_riot("EUW1_2", &m, Some(&t));
    db::store_match_detail(
        &d,
        "EUW1_2",
        &full.participants,
        &full.raw_timeline_events,
        full.game_duration,
        &full.game_mode,
    )
    .await
    .unwrap();
    let stub = Stub::with(QUEUE_SOLO, 1..=2);
    let c = client(&serve(&stub).await, plenty());
    visit(&d, &c, &p).await;
    assert_eq!(finished(&p).await.state, SoloSyncState::Done);

    let (synced, events, _, _) = db::get_cached_match_detail(&d, "EUW1_1")
        .await
        .unwrap()
        .expect("a synced game is cached, so opening it asks Riot nothing");
    assert_eq!(events.len(), full.raw_timeline_events.len());
    assert!(identities_withheld(&synced));
    for q in &synced {
        assert_eq!(q.puuid.is_empty(), q.participant_id != 3);
        assert!(q.participant_id == 3 || q.summoner_name.is_empty());
        assert!(!q.champion_name.is_empty());
    }
    let (opened, ..) = db::get_cached_match_detail(&d, "EUW1_2")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(opened, full.participants);

    // No other player's identity anywhere in what the sync wrote.
    let mut r = d
        .query(
            "SELECT * FROM player_match; \
             SELECT * FROM match_detail WHERE match_id = 'EUW1_1'; \
             SELECT * FROM match_timeline_event WHERE match_id = 'EUW1_1'; \
             SELECT * FROM match",
        )
        .await
        .unwrap();
    let mut written = String::new();
    for i in 0..4 {
        let v: surrealdb::types::Value = r.take(i).unwrap();
        written.push_str(&v.into_json_value().to_string());
    }
    let raw: Value = serde_json::from_str(MATCH).unwrap();
    for q in raw["info"]["participants"].as_array().unwrap() {
        if q["puuid"] == ME {
            continue;
        }
        for field in ["puuid", "summonerId", "summonerName", "riotIdGameName"] {
            let v = q[field].as_str().unwrap_or_default();
            assert!(
                v.is_empty() || !written.contains(v),
                "{field} {v} was stored"
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn export_and_deletion_cover_the_new_fields() {
    let d = common::test_db().await;
    let p = linked_player(&d, "rights").await;
    db::set_solo_sync_flex(&d, &p.user_id, true).await.unwrap();
    let stub = Stub::with(QUEUE_SOLO, 1..=1);
    let c = client(&serve(&stub).await, plenty());
    visit(&d, &c, &p).await;
    finished(&p).await;

    db::add_solo_sync_missed(&d, &p.user_id, "EUW1_77")
        .await
        .unwrap();
    let export = account::export_user_data(&d, &p.user_id).await.unwrap();
    let export = &export["data"];
    assert_eq!(export["account"]["solo_sync_flex"], json!(true));
    assert_eq!(export["account"]["solo_sync_missed"], json!(["EUW1_77"]));
    let game = &export["synced_games"][0];
    let want = serde_json::to_value(expected()).unwrap();
    for (field, value) in want.as_object().unwrap() {
        assert_eq!(&game[field], value, "{field}");
    }

    account::delete_account(&d, &p.user_id).await.unwrap();
    assert_eq!(count(&d, "player_match").await, 0);
    // A sync that outlives the account writes nothing back.
    solo_sync::start(&d, c, p.clone(), false).await.unwrap();
    assert_eq!(finished(&p).await.state, SoloSyncState::Stopped);
    assert_eq!(count(&d, "player_match").await, 0);
}

/// The new functions are scoped to their user.
#[tokio::test(flavor = "multi_thread")]
async fn another_user_sees_and_changes_nothing() {
    let d = common::test_db().await;
    let p = linked_player(&d, "owner").await;
    let other = linked_player(&d, "other").await;
    store_plain(&d, &p, 1).await;
    let id = "EUW1_1";
    db::set_solo_stats(&d, &p.user_id, id, &expected())
        .await
        .unwrap();
    assert!(db::get_solo_stats(&d, &other.user_id, id)
        .await
        .unwrap()
        .is_none());
    db::set_solo_stats(&d, &other.user_id, id, &SoloStats::default())
        .await
        .unwrap();
    assert_eq!(stats(&d, &p, 1).await, expected());
    assert!(db::solo_rows(&d, &other.user_id).await.unwrap().is_empty());
    assert!(db::ranked_games(&d, &other.user_id, 50)
        .await
        .unwrap()
        .is_empty());
    assert!(db::stored_match_ids(&d, &other.user_id)
        .await
        .unwrap()
        .is_empty());
    db::set_solo_sync_flex(&d, &other.user_id, true)
        .await
        .unwrap();
    assert!(!db::solo_sync_flex(&d, &p.user_id).await.unwrap());
}

/// Another Riot account starts its own first sync.
#[tokio::test]
async fn relinking_resets_the_sync_time() {
    let d = common::test_db().await;
    let p = linked_player(&d, "relink").await;
    db::update_last_solo_sync(&d, &p.user_id).await.unwrap();
    // Noted games: the one that failed last is last; another account's list
    // is not touched.
    let other = linked_player(&d, "relink_other").await;
    for id in ["EUW1_1", "EUW1_2", "EUW1_3", "EUW1_1"] {
        db::add_solo_sync_missed(&d, &p.user_id, id).await.unwrap();
    }
    db::clear_solo_sync_missed(&d, &p.user_id, "EUW1_2")
        .await
        .unwrap();
    db::clear_solo_sync_missed(&d, &other.user_id, "EUW1_3")
        .await
        .unwrap();
    let missed = db::solo_sync_missed(&d, &p.user_id).await.unwrap();
    assert_eq!(missed, ["EUW1_3", "EUW1_1"]);
    db::update_user_riot(&d, p.user_id.clone(), ME.into(), "New name#TEST".into())
        .await
        .unwrap();
    assert!(!db::never_solo_synced(&d, &p.user_id).await.unwrap());
    assert_eq!(db::solo_sync_missed(&d, &p.user_id).await.unwrap().len(), 2);
    db::update_user_riot(&d, p.user_id.clone(), "other".into(), "Other#TEST".into())
        .await
        .unwrap();
    assert!(db::never_solo_synced(&d, &p.user_id).await.unwrap());
    assert!(db::get_should_auto_sync(&d, &p.user_id).await.unwrap());
    let missed = db::solo_sync_missed(&d, &p.user_id).await.unwrap();
    assert!(missed.is_empty());
}

/// Migration 18: a game stored before M311 gets what its cached timeline
/// still tells, without Riot; the next sync completes it.
#[tokio::test(flavor = "multi_thread")]
async fn the_backfill_fills_a_cached_game() {
    let d = common::test_db().await;
    let p = linked_player(&d, "backfill").await;
    store_plain(&d, &p, 1).await;
    store_plain(&d, &p, 2).await;
    let m = serde_json::from_str(MATCH).unwrap();
    let t = serde_json::from_str(TIMELINE).unwrap();
    let full = riot::full_match_from_riot("EUW1_1", &m, Some(&t));
    db::store_match_detail(
        &d,
        "EUW1_1",
        &full.participants,
        &full.raw_timeline_events,
        full.game_duration,
        &full.game_mode,
    )
    .await
    .unwrap();

    for _ in 0..2 {
        // Twice: the step is idempotent.
        lol_team_companion::server::migrations::solo_rows_backfill(&d)
            .await
            .unwrap();
        assert_eq!(
            stats(&d, &p, 1).await,
            SoloStats {
                patch: None,
                cs_diff_10: None,
                cs_diff_15: None,
                gold_diff_10: None,
                gold_diff_15: None,
                xp_diff_10: None,
                xp_diff_15: None,
                deaths_while_ahead: None,
                derived_from: Some(DERIVED_EVENTS.into()),
                ..expected()
            }
        );
        // Not cached: left for the sync.
        assert_eq!(stats(&d, &p, 2).await, SoloStats::default());
    }

    let stub = Stub::with(QUEUE_SOLO, 1..=2);
    let c = client(&serve(&stub).await, plenty());
    assert_eq!(visit(&d, &c, &p).await.older_games, 2);
    finished(&p).await;
    assert_eq!(stats(&d, &p, 1).await, expected());
    assert_eq!(stats(&d, &p, 2).await, expected());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_profile_reads_the_synced_games() {
    let d = common::test_db().await;
    let p = linked_player(&d, "profile").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=4);
    let c = client(&serve(&stub).await, plenty());
    visit(&d, &c, &p).await;
    finished(&p).await;
    let games = db::ranked_games(&d, &p.user_id, 50).await.unwrap();
    let profile = ranked_profile(&games, &[]);
    assert_eq!(profile.main_role, Some(("MIDDLE".to_string(), 4)));
    assert_eq!(profile.core.len(), 1);
    assert_eq!(profile.core[0].champion, "Ahri");
    assert!(!profile.core[0].in_pool);
}

// ---------------------------------------------------------------------------
// Failed games, and team pages beside many synced games (correction round)
// ---------------------------------------------------------------------------

async fn visit_to_the_end(d: &Arc<Surreal<Db>>, c: &Arc<RiotClient>, p: &Player) -> SoloSyncStatus {
    visit(d, c, p).await;
    finished(p).await
}

/// The oldest game fails while every later one is stored: the next visit
/// fetches exactly that one.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_oldest_game_is_tried_again() {
    let d = common::test_db().await;
    let p = linked_player(&d, "oldestfails").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=6);
    stub.lock().unwrap().broken.insert("EUW1_1".into(), 403);
    let c = client(&serve(&stub).await, plenty());
    let s = visit_to_the_end(&d, &c, &p).await;
    assert_eq!((s.state, s.done), (SoloSyncState::Stopped, 5));

    // Still broken, and a newer game arrives: that one is stored, and the
    // failed one stays noted.
    stub.lock().unwrap().add(QUEUE_SOLO, 7..=7);
    let s = visit_to_the_end(&d, &c, &p).await;
    assert_eq!((s.state, s.done), (SoloSyncState::Stopped, 1));

    stub.lock().unwrap().broken.clear();
    take_calls(&stub);
    let s = visit_to_the_end(&d, &c, &p).await;
    assert_eq!((s.state, s.new_games), (SoloSyncState::Done, 1));
    assert_eq!(
        calls(&stub),
        ["ids 420", "match EUW1_1", "timeline EUW1_1", "league"]
    );
    assert_eq!(stats(&d, &p, 1).await, expected());
    assert_eq!(count(&d, "player_match").await, 7);

    // Fetched, so no longer asked for.
    take_calls(&stub);
    eleven_minutes_later(&d, &p).await;
    visit_to_the_end(&d, &c, &p).await;
    assert_eq!(take_calls(&stub), kinds(&[("ids", 1)]));
}

/// A game of the second id page fails; by the next visit the first page is
/// complete.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_game_of_the_second_page_is_tried_again() {
    let d = common::test_db().await;
    let p = linked_player(&d, "secondpage").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=3);
    let c = client(&serve(&stub).await, plenty());
    visit_to_the_end(&d, &c, &p).await;

    stub.lock().unwrap().add(QUEUE_SOLO, 4..=123);
    stub.lock().unwrap().broken.insert("EUW1_5".into(), 403);
    eleven_minutes_later(&d, &p).await;
    let s = visit_to_the_end(&d, &c, &p).await;
    assert_eq!((s.state, s.done), (SoloSyncState::Stopped, 119));

    stub.lock().unwrap().broken.clear();
    let s = visit_to_the_end(&d, &c, &p).await;
    assert_eq!((s.state, s.new_games), (SoloSyncState::Done, 1));
    assert_eq!(stats(&d, &p, 5).await, expected());
    assert_eq!(count(&d, "player_match").await, 123);
}

/// Games Riot never delivers do not keep newer games out: three failures in
/// a row end one sync, and the next one starts with the other games.
#[tokio::test(flavor = "multi_thread")]
async fn games_riot_never_delivers_block_nothing() {
    let d = common::test_db().await;
    let p = linked_player(&d, "neverdelivered").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=8);
    for n in 1..=3 {
        let id = format!("EUW1_{n}");
        stub.lock().unwrap().broken.insert(id, 403);
    }
    let c = client(&serve(&stub).await, plenty());
    let s = visit_to_the_end(&d, &c, &p).await;
    assert_eq!((s.state, s.done), (SoloSyncState::Stopped, 0));
    let s = visit_to_the_end(&d, &c, &p).await;
    assert_eq!((s.state, s.done), (SoloSyncState::Stopped, 5));
    assert_eq!(count(&d, "player_match").await, 5);
}

/// A game Riot lists but answers with "not found" is asked for again too.
#[tokio::test(flavor = "multi_thread")]
async fn a_game_not_found_at_first_is_tried_again() {
    let d = common::test_db().await;
    let p = linked_player(&d, "notfoundyet").await;
    let stub = Stub::with(QUEUE_SOLO, 1..=3);
    stub.lock().unwrap().broken.insert("EUW1_1".into(), 404);
    let c = client(&serve(&stub).await, plenty());
    visit_to_the_end(&d, &c, &p).await;
    assert_eq!(count(&d, "player_match").await, 2);

    stub.lock().unwrap().broken.clear();
    eleven_minutes_later(&d, &p).await;
    visit_to_the_end(&d, &c, &p).await;
    assert_eq!(stats(&d, &p, 1).await, expected());
}

/// Games `ids`, a higher number later, won when the number is above 50.
async fn store_games(d: &Surreal<Db>, user_id: &str, ids: impl IntoIterator<Item = u64>) {
    let games = ids
        .into_iter()
        .map(|n| riot::MatchData {
            match_id: format!("EUW1_{n}"),
            queue_id: QUEUE_SOLO,
            game_duration: 1450,
            game_end_epoch_ms: Some(1_700_000_000_000 + n as i64 * 60_000),
            champion: "Ahri".into(),
            kills: 5,
            deaths: 4,
            assists: 6,
            cs: 180,
            vision_score: 20,
            damage: 20_000,
            win: n > 50,
        })
        .collect();
    db::store_matches(d, user_id, games).await.unwrap();
}

/// Three members with 100 own ranked games each (300 rows, more than the
/// 200 the team pages read), all newer than the games the three played
/// together: those stay, and the newest rows come first.
#[tokio::test(flavor = "multi_thread")]
async fn team_games_stay_beside_the_members_own_games() {
    let d = common::test_db().await;
    let mut members = Vec::new();
    for name in ["trio_a", "trio_b", "trio_c"] {
        members.push(linked_player(&d, name).await.user_id);
    }
    let team = db::create_team(&d, &members[0], "Trio".into(), "EUW".into())
        .await
        .unwrap();
    for m in &members[1..] {
        db::join_team(&d, m, &team).await.unwrap();
    }
    for (i, m) in members.iter().enumerate() {
        store_games(&d, m, 1..=2).await;
        let first = 1000 * (i as u64 + 1);
        store_games(&d, m, first..first + 100).await;
    }

    let rows = db::get_team_match_stats(&d, &team).await.unwrap();
    let ids: Vec<&str> = rows.iter().map(|r| r.riot_match_id.as_str()).collect();
    // The newest 200 rows are the own games of the third and second member.
    let newest: Vec<String> = (3000..3100)
        .rev()
        .chain((2000..2100).rev())
        .map(|n| format!("EUW1_{n}"))
        .collect();
    assert_eq!(ids[..200], newest);
    for game in ["EUW1_1", "EUW1_2"] {
        assert_eq!(ids.iter().filter(|id| **id == game).count(), 3, "{game}");
    }
    assert_eq!(rows.len(), 206);

    // The games the team can review are the two it played together.
    let picks = lol_team_companion::server::review_pick::review_candidates(&d, &team, None)
        .await
        .unwrap();
    let picks: Vec<&str> = picks.iter().map(|c| c.riot_match_id.as_str()).collect();
    assert_eq!(picks, ["EUW1_2", "EUW1_1"]);

    // The short list of the team page starts with the newest games.
    let short = db::get_team_match_stats_limit(&d, &team, 50).await.unwrap();
    let short: Vec<&str> = short.iter().map(|r| r.riot_match_id.as_str()).collect();
    assert_eq!(short[..50], newest[..50]);

    // The Draft Graph reads the same rows, newest first.
    let graph = db::team_game_rows(&d, &team).await.unwrap();
    assert_eq!(graph.len(), 306);
    assert_eq!(graph[0].riot_match_id, "EUW1_3099");
}

/// The form on a player card is that of the newest five games.
#[tokio::test(flavor = "multi_thread")]
async fn a_player_card_shows_the_newest_games() {
    let d = common::test_db().await;
    let user = linked_player(&d, "cardform").await.user_id;
    let team = db::create_team(&d, &user, "Card".into(), "EUW".into())
        .await
        .unwrap();
    // Newest first in the table, so the stored order is the wrong one.
    store_games(&d, &user, (1..=110).rev()).await;
    let card = db::player_card(&d, &team, &user).await.unwrap();
    assert_eq!(card.form, [true; 5]);
    assert_eq!(card.most_played, [("Ahri".to_string(), 50, 50)]);
}
