//! The solo sync (M311): every ranked game of a linked player, once.
//!
//! It is always started by the player: by opening one of their own pages
//! (`visit`, ten minutes after the last finished sync) or with the "Sync my games" button.
//! There is no scheduler and no background poller. The request that starts a
//! sync asks Riot for the match ids, answers with how many games are new and
//! leaves the fetching to a task, so no page waits for Riot; the page polls
//! [`status`].
//!
//! Which games: per ranked queue, the ids newest first, page by page, until
//! a page holds a game that is already complete (see [`db::SoloRow`]). Only
//! the games newer than that are fetched, oldest first, two requests each
//! (match and timeline). The first sync of a queue takes the newest
//! [`FIRST_SYNC_GAMES`].
//!
//! Games are stored oldest first, so a sync that stops leaves only newer
//! games out and the next one finds them by paging. A game that *failed*
//! while the sync went on would be hidden below the games stored after it:
//! its id is written to `user.solo_sync_missed` before the next game starts,
//! and every later sync tries the ids there again, after the new games.
//!
//! The button also reads the last [`OTHER_GAMES`] games of any queue, as it
//! always did: games outside the synced queues get their score line only (one
//! request each, no timeline).
//!
//! What is stored: the player's own score line and derived block
//! (`player_match`), and the game with its timeline in the shared match
//! cache, so opening it later asks Riot nothing. Names and PUUIDs of the nine
//! other players are withheld there (`withhold_others`); a game somebody
//! opened before is left as it is.
//!
//! When the shared request budget runs low the sync stops, says so, and the
//! next visit goes on where it stopped (`last_solo_sync` is written only by
//! a finished sync).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use riven::consts::PlatformRoute;
use surrealdb::{engine::local::Db, Surreal};

use crate::models::match_data::{
    withhold_others, SoloStats, SoloSyncState, SoloSyncStatus, DERIVED_NONE, QUEUE_FLEX, QUEUE_SOLO,
};
use crate::server::db::{self, DbError, WeakDb};
use crate::server::riot::{self, RiotClient, RiotError, MATCH_ID_PAGE, SYNC_RESERVE};
use crate::server::{authz, solo_metrics};

/// How many games the first sync of a queue fetches.
pub const FIRST_SYNC_GAMES: usize = 100;

/// Most id pages one later sync reads per queue (1,000 games).
const MAX_ID_PAGES: u32 = 10;

/// Stored games without a complete block that one sync completes on top of
/// the new ones; also how many failed games it tries again.
const REFILL_GAMES: usize = 20;

/// How many of the latest games in any queue the button looks at.
const OTHER_GAMES: u32 = 20;

/// Give up after this many games in a row that Riot failed to deliver.
const MAX_FAILURES: u32 = 3;

/// The longest one game may take before it counts as failed.
const GAME_TIMEOUT: Duration = Duration::from_secs(90);

/// Whose games to sync. Built from the session, never from the client.
#[derive(Clone, Debug)]
pub struct Player {
    pub user_id: String,
    pub puuid: String,
    pub platform: PlatformRoute,
}

/// At most one sync per player in this time, by a visit or the button.
pub const COOLDOWN: Duration = Duration::from_secs(60);

/// The signed-in user as a player; `None` without a linked Riot account.
pub fn player(user: &crate::server::auth::AppUser) -> Option<Player> {
    let puuid = user.riot_puuid.as_deref().filter(|p| !p.is_empty())?;
    Some(Player {
        user_id: user.id.clone(),
        puuid: puuid.to_string(),
        platform: riot::platform_for(&[user.riot_region.as_deref()]),
    })
}

#[derive(Debug)]
pub enum SyncError {
    Db(DbError),
    Riot(RiotError),
}

impl From<DbError> for SyncError {
    fn from(e: DbError) -> Self {
        SyncError::Db(e)
    }
}

impl From<RiotError> for SyncError {
    fn from(e: RiotError) -> Self {
        SyncError::Riot(e)
    }
}

impl authz::IntoServerError for SyncError {
    fn into_server_error(self) -> leptos::prelude::ServerFnError {
        match self {
            SyncError::Db(e) => e.into_server_error(),
            SyncError::Riot(e) => e.into_server_error(),
        }
    }
}

// ---------------------------------------------------------------------------
// Status: one sync per player at a time, in this process
// ---------------------------------------------------------------------------

fn statuses() -> &'static Mutex<HashMap<String, SoloSyncStatus>> {
    static STATUSES: OnceLock<Mutex<HashMap<String, SoloSyncStatus>>> = OnceLock::new();
    STATUSES.get_or_init(Default::default)
}

/// Where the player's latest sync stands (idle when none ran since the
/// server started).
pub fn status(user_id: &str) -> SoloSyncStatus {
    statuses()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(user_id)
        .cloned()
        .unwrap_or_default()
}

/// The player's sync slot. Dropped without [`Slot::finish`] (the request was
/// cancelled, the task failed) it reads "stopped", never "running" for ever.
struct Slot {
    user_id: String,
    finished: bool,
}

impl Slot {
    /// `None` while another sync of this player is running.
    fn claim(user_id: &str) -> Option<Self> {
        let mut map = statuses().lock().unwrap_or_else(|p| p.into_inner());
        let entry = map.entry(user_id.to_string()).or_default();
        if entry.state == SoloSyncState::Running {
            return None;
        }
        *entry = SoloSyncStatus {
            state: SoloSyncState::Running,
            ..SoloSyncStatus::default()
        };
        Some(Self {
            user_id: user_id.to_string(),
            finished: false,
        })
    }

    fn update(&self, change: impl FnOnce(&mut SoloSyncStatus)) {
        let mut map = statuses().lock().unwrap_or_else(|p| p.into_inner());
        change(map.entry(self.user_id.clone()).or_default());
    }

    fn finish(mut self, state: SoloSyncState, message: Option<String>) -> SoloSyncStatus {
        self.finished = true;
        self.update(|s| {
            s.state = state;
            s.message = message;
        });
        status(&self.user_id)
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if !self.finished {
            self.update(|s| s.state = SoloSyncState::Stopped);
        }
    }
}

// ---------------------------------------------------------------------------
// Which games
// ---------------------------------------------------------------------------

/// One game to fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Job {
    match_id: String,
    /// Not stored yet (otherwise its row is completed).
    new: bool,
    /// Outside the synced queues: only the score line, no timeline.
    score_only: bool,
    /// Failed in an earlier sync (its id is in `user.solo_sync_missed`).
    retry: bool,
}

/// The ids of one page (newest first) that are newer than its last complete
/// game and not complete themselves, and whether paging ends here.
fn wanted(page: &[String], complete: &HashSet<&str>) -> (Vec<String>, bool) {
    let known = page.iter().rposition(|id| complete.contains(id.as_str()));
    let newer = &page[..known.unwrap_or(page.len())];
    let ids = newer
        .iter()
        .filter(|id| !complete.contains(id.as_str()))
        .cloned()
        .collect();
    let last_page = page.len() < MATCH_ID_PAGE as usize;
    (ids, known.is_some() || last_page)
}

/// The games this sync fetches: the new ones, oldest first per queue; then
/// the ones an earlier sync failed to get, the longest untried first (after
/// the new ones, so a game Riot never delivers blocks nothing); then stored
/// games that miss their block, newest first.
async fn plan(
    db: &Surreal<Db>,
    client: &RiotClient,
    player: &Player,
    button: bool,
) -> Result<Vec<Job>, SyncError> {
    let rows = db::solo_rows(db, &player.user_id).await?;
    let first_sync = db::never_solo_synced(db, &player.user_id).await?;
    let mut queues = vec![QUEUE_SOLO];
    if db::solo_sync_flex(db, &player.user_id).await? {
        queues.push(QUEUE_FLEX);
    }
    let missed = db::solo_sync_missed(db, &player.user_id).await?;
    let stored: HashSet<&str> = rows.iter().map(|r| r.match_id.as_str()).collect();
    let mut jobs: Vec<Job> = Vec::new();
    for queue in &queues {
        let complete: HashSet<&str> = rows
            .iter()
            .filter(|r| r.complete && r.queue_id == *queue)
            .map(|r| r.match_id.as_str())
            .collect();
        let cap = if first_sync || complete.is_empty() {
            FIRST_SYNC_GAMES
        } else {
            (MAX_ID_PAGES * MATCH_ID_PAGE) as usize
        };
        let mut ids: Vec<String> = Vec::new();
        let mut start = 0;
        while ids.len() < cap && start < MAX_ID_PAGES * MATCH_ID_PAGE {
            let page = client
                .match_ids(
                    &player.puuid,
                    Some(*queue),
                    start,
                    MATCH_ID_PAGE,
                    player.platform,
                )
                .await?;
            let (mut found, end) = wanted(&page, &complete);
            ids.append(&mut found);
            if end {
                break;
            }
            start += MATCH_ID_PAGE;
        }
        ids.truncate(cap);
        ids.retain(|id| !missed.contains(id));
        jobs.extend(ids.into_iter().rev().map(|match_id| Job {
            new: !stored.contains(match_id.as_str()),
            match_id,
            score_only: false,
            retry: false,
        }));
    }
    jobs.extend(missed.iter().take(REFILL_GAMES).map(|id| Job {
        new: !stored.contains(id.as_str()),
        match_id: id.clone(),
        score_only: false,
        retry: true,
    }));
    let planned: HashSet<String> = jobs.iter().map(|j| j.match_id.clone()).collect();
    jobs.extend(
        rows.iter()
            .filter(|r| !r.complete && queues.contains(&r.queue_id))
            .filter(|r| !planned.contains(&r.match_id))
            .filter(|r| !crate::models::match_data::is_demo_match_id(&r.match_id))
            .take(REFILL_GAMES)
            .map(|r| Job {
                match_id: r.match_id.clone(),
                new: false,
                score_only: false,
                retry: false,
            }),
    );
    if button {
        let latest = client
            .match_ids(&player.puuid, None, 0, OTHER_GAMES, player.platform)
            .await?;
        let known = db::stored_match_ids(db, &player.user_id).await?;
        jobs.extend(
            latest
                .into_iter()
                .rev()
                .filter(|id| !planned.contains(id) && !missed.contains(id) && !known.contains(id))
                .map(|match_id| Job {
                    match_id,
                    new: true,
                    score_only: true,
                    retry: false,
                }),
        );
    }
    Ok(jobs)
}

// ---------------------------------------------------------------------------
// Fetch and store
// ---------------------------------------------------------------------------

/// Fetch one game and store it: the player's row first (it fails when the
/// account is gone), then the shared cache when nobody opened the game yet.
async fn sync_game(
    db: &WeakDb,
    client: &RiotClient,
    player: &Player,
    job: &Job,
) -> Result<(), SyncError> {
    let match_id = job.match_id.as_str();
    // The id names its platform; the player's region is the fallback.
    let platform = riot::platform_from_match_id(match_id).unwrap_or(player.platform);
    if job.score_only {
        let m = client.fetch_match(match_id, platform).await?;
        let (Some(db), Some(score)) = (db.get(), riot::match_data_for(match_id, &m, &player.puuid))
        else {
            return Ok(());
        };
        let by = Some(player.user_id.as_str());
        db::store_matches_with_synced_by(&db, &player.user_id, vec![score], by).await?;
        return Ok(());
    }
    let (m, timeline) = client.fetch_match_and_timeline(match_id, platform).await?;
    // Upgraded after the requests: a task must not keep the database open
    // while it waits for Riot (shutdown).
    let Some(db) = db.get() else {
        return Err(DbError::Other("the server is shutting down".into()).into());
    };
    let full = riot::full_match_from_riot(match_id, &m, timeline.as_ref());
    let score = riot::match_data_for(match_id, &m, &player.puuid);
    let stats = solo_metrics::from_riot(
        &m,
        timeline.as_ref(),
        &full.participants,
        &full.raw_timeline_events,
        &player.puuid,
    );
    let (Some(score), Some(stats)) = (score, stats) else {
        // A stored row from a Riot account that was linked before: this
        // game is not the linked player's, so nothing more will come.
        return give_up(&db, player, match_id).await;
    };
    db::store_solo_game(&db, &player.user_id, score, &stats).await?;
    if !db::match_detail_cached(&db, match_id).await? {
        let participants = withhold_others(&full.participants, &player.puuid);
        if let Err(e) = db::store_match_detail(
            &db,
            match_id,
            &participants,
            &full.raw_timeline_events,
            full.game_duration,
            &full.game_mode,
        )
        .await
        {
            // Somebody opened the game at the same moment, or the write
            // failed: the page fetches it when it is opened.
            tracing::warn!(%match_id, error = %e, "synced game not cached");
        }
    }
    Ok(())
}

/// Mark a stored game as complete without numbers: Riot has nothing more.
/// What an older timeline gave stays. Does nothing when it is not stored.
async fn give_up(db: &Surreal<Db>, player: &Player, match_id: &str) -> Result<(), SyncError> {
    if let Some(stats) = db::get_solo_stats(db, &player.user_id, match_id).await? {
        let stats = SoloStats {
            derived_from: Some(DERIVED_NONE.to_string()),
            ..stats
        };
        db::set_solo_stats(db, &player.user_id, match_id, &stats).await?;
    }
    Ok(())
}

/// One snapshot of the player's ranked standing (league-v4, one request).
async fn sync_standing(db: &WeakDb, client: &RiotClient, player: &Player) -> Result<(), SyncError> {
    let entries = client
        .fetch_ranked_data(&player.puuid, player.platform)
        .await?;
    let Some(db) = db.get() else { return Ok(()) };
    for e in entries {
        if e.queue_type.contains("RANKED_SOLO") || e.queue_type.contains("RANKED_FLEX") {
            db::store_ranked_snapshot(
                &db,
                &player.user_id,
                &e.queue_type,
                &e.tier,
                &e.division,
                e.lp,
                e.wins,
                e.losses,
            )
            .await?;
        }
    }
    Ok(())
}

fn busy_message(secs: u64) -> String {
    format!(
        "Riot is busy, so the sync stopped early. It goes on when you open this page again in {} s or later.",
        secs.max(60)
    )
}

const FAILED_MESSAGE: &str =
    "Riot did not answer for some games. They are tried again when you next open this page.";

const OTHERS_FAILED_MESSAGE: &str =
    "Riot did not answer for some games outside your ranked queues. Press Sync my games to try them again.";

/// Remember a ranked game that could not be stored, before any newer one is
/// stored. `false` when that failed too: the sync must stop there, so that
/// the next one still finds the game by paging.
async fn note_missed(db: &WeakDb, player: &Player, job: &Job) -> bool {
    if job.score_only {
        // The button looks at the latest games by id every time.
        return true;
    }
    let Some(db) = db.get() else { return false };
    match db::add_solo_sync_missed(&db, &player.user_id, &job.match_id).await {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!(match_id = %job.match_id, error = %e, "failed game not noted");
            false
        }
    }
}

/// Work through the plan. Ends the slot in every case.
async fn run(
    db: WeakDb,
    client: Arc<RiotClient>,
    player: Player,
    jobs: Vec<Job>,
    standing: bool,
    slot: Slot,
) -> SoloSyncStatus {
    let mut in_a_row = 0;
    let mut missed = 0;
    let mut others_missed = 0;
    for job in &jobs {
        if let Err(e) = client.ensure_headroom(SYNC_RESERVE + 2) {
            let secs = match e {
                RiotError::Busy(s) => s,
                _ => 0,
            };
            tracing::info!(user = %player.user_id, "solo sync paused: Riot budget");
            return slot.finish(SoloSyncState::Stopped, Some(busy_message(secs)));
        }
        let game = sync_game(&db, &client, &player, job);
        let mut failed = false;
        match tokio::time::timeout(GAME_TIMEOUT, game).await {
            Ok(Ok(())) => {
                in_a_row = 0;
                if job.retry {
                    let Some(db) = db.get() else { break };
                    let id = &job.match_id;
                    if let Err(e) = db::clear_solo_sync_missed(&db, &player.user_id, id).await {
                        // It is fetched once more, nothing is lost.
                        tracing::warn!(match_id = %id, error = %e, "fetched game still noted");
                    }
                }
                slot.update(|s| s.done += 1);
            }
            Ok(Err(SyncError::Riot(RiotError::Busy(secs)))) => {
                return slot.finish(SoloSyncState::Stopped, Some(busy_message(secs)));
            }
            Ok(Err(SyncError::Riot(e))) if e.is_permanent() => {
                // Riot lists the game but does not have it. A game not stored
                // yet is asked for again by later syncs.
                if job.new {
                    if !note_missed(&db, &player, job).await {
                        return slot
                            .finish(SoloSyncState::Stopped, Some(FAILED_MESSAGE.to_string()));
                    }
                    slot.update(|s| s.done += 1);
                    continue;
                }
                let Some(db) = db.get() else { break };
                if let Err(e) = give_up(&db, &player, &job.match_id).await {
                    tracing::warn!(match_id = %job.match_id, error = ?e, "could not mark the game");
                }
                slot.update(|s| s.done += 1);
            }
            Ok(Err(SyncError::Db(DbError::NotFound))) => {
                // The account was deleted while the sync ran.
                return slot.finish(SoloSyncState::Stopped, None);
            }
            Ok(Err(e)) => {
                tracing::warn!(match_id = %job.match_id, error = ?e, "game not synced");
                failed = true;
            }
            Err(_) => {
                tracing::warn!(match_id = %job.match_id, "game not synced: timed out");
                failed = true;
            }
        }
        if failed {
            in_a_row += 1;
            if job.score_only {
                others_missed += 1;
            } else {
                missed += 1;
            }
            if !note_missed(&db, &player, job).await {
                break;
            }
        }
        if in_a_row >= MAX_FAILURES {
            break;
        }
    }
    if standing && in_a_row < MAX_FAILURES {
        if let Err(e) = sync_standing(&db, &client, &player).await {
            tracing::warn!(user = %player.user_id, error = ?e, "ranked standing not synced");
        }
    }
    if missed > 0 {
        return slot.finish(SoloSyncState::Stopped, Some(FAILED_MESSAGE.to_string()));
    }
    if others_missed > 0 {
        return slot.finish(
            SoloSyncState::Stopped,
            Some(OTHERS_FAILED_MESSAGE.to_string()),
        );
    }
    let written = match db.get() {
        Some(db) => db::update_last_solo_sync(&db, &player.user_id).await,
        None => Ok(()),
    };
    if let Err(e) = written {
        tracing::warn!(user = %player.user_id, error = %e, "sync time not stored");
    }
    slot.finish(SoloSyncState::Done, None)
}

/// Start a sync: ask Riot for the ids, answer with how many games there are
/// to fetch and fetch them in a task. With nothing to fetch it is done when
/// this returns. `button`: pressed by the player, so the ranked standing is
/// read even without a new game.
pub async fn start(
    db: &Arc<Surreal<Db>>,
    client: Arc<RiotClient>,
    player: Player,
    button: bool,
) -> Result<SoloSyncStatus, SyncError> {
    let Some(slot) = Slot::claim(&player.user_id) else {
        return Ok(status(&player.user_id));
    };
    let jobs = match plan(db, &client, &player, button).await {
        Ok(jobs) => jobs,
        Err(e) => {
            slot.finish(SoloSyncState::Stopped, None);
            return Err(e);
        }
    };
    let new = jobs.iter().filter(|j| j.new).count() as u32;
    slot.update(|s| {
        s.new_games = new;
        s.older_games = jobs.len() as u32 - new;
    });
    let weak = WeakDb::new(db);
    if jobs.is_empty() {
        return Ok(run(weak, client, player, jobs, button, slot).await);
    }
    let started = status(&player.user_id);
    tokio::spawn(run(weak, client, player, jobs, button || new > 0, slot));
    Ok(started)
}

/// A visit to one of the player's own pages: sync when the last finished
/// sync is older than ten minutes (`db::get_should_auto_sync`), otherwise
/// nothing at all. A sync that is already running is reported. `allowed`
/// (the rate limit and the cooldown) is asked only when a sync is due, so
/// looking at a page costs no limit; refused means nothing happens.
pub async fn visit(
    db: &Arc<Surreal<Db>>,
    client: Arc<RiotClient>,
    player: Player,
    allowed: impl std::future::Future<Output = bool>,
) -> Result<SoloSyncStatus, SyncError> {
    let now = status(&player.user_id);
    if now.state == SoloSyncState::Running {
        return Ok(now);
    }
    if !db::get_should_auto_sync(db, &player.user_id).await? {
        return Ok(SoloSyncStatus::default());
    }
    if !allowed.await {
        return Ok(SoloSyncStatus::default());
    }
    start(db, client, player, false).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(from: usize, n: usize) -> Vec<String> {
        (0..n).map(|i| format!("EUW1_{}", from - i)).collect()
    }

    #[test]
    fn paging_ends_at_a_complete_game() {
        let p = page(1000, 100);
        let complete: HashSet<&str> = ["EUW1_997"].into();
        let (ids, end) = wanted(&p, &complete);
        assert_eq!(ids, ["EUW1_1000", "EUW1_999", "EUW1_998"]);
        assert!(end);
    }

    #[test]
    fn a_gap_between_complete_games_is_picked_up() {
        let p = page(1000, 100);
        let complete: HashSet<&str> = ["EUW1_1000", "EUW1_998", "EUW1_997"].into();
        assert_eq!(wanted(&p, &complete), (vec!["EUW1_999".to_string()], true));
    }

    #[test]
    fn a_full_page_without_a_known_game_goes_on() {
        let none = HashSet::new();
        let (ids, end) = wanted(&page(1000, 100), &none);
        assert_eq!((ids.len(), end), (100, false));
        let (ids, end) = wanted(&page(1000, 40), &none);
        assert_eq!((ids.len(), end), (40, true));
        assert_eq!(wanted(&[], &none), (vec![], true));
    }

    #[test]
    fn one_sync_per_player_and_no_endless_running() {
        let user = "user:slot_test";
        let slot = Slot::claim(user).unwrap();
        assert!(Slot::claim(user).is_none());
        assert!(Slot::claim("user:slot_test_other").is_some());
        drop(slot);
        assert_eq!(status(user).state, SoloSyncState::Stopped);
        let done = Slot::claim(user).unwrap().finish(SoloSyncState::Done, None);
        assert_eq!(done.state, SoloSyncState::Done);
    }
}
