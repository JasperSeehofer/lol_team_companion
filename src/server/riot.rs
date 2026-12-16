//! Riot API access through one shared [`RiotClient`].
//!
//! The client is built once at startup (`main.rs`), stored in the app state
//! and provided to server functions as context (`authz::riot()`). Sharing it
//! matters: riven's built-in rate limiter only sees the requests that go
//! through the same `RiotApi`. On top of that, every request takes a token
//! from the process-wide [`RiotBudget`] (development-key limits by default),
//! and multi-request jobs check [`RiotClient::ensure_headroom`] first so they
//! fail fast with "Riot is busy, try again in N s" instead of stalling.
//!
//! Routing comes from the user's profile region (`user.riot_region`, set on
//! /profile) or, for opponents and team-wide work, the team's region; see
//! [`platform_for`]. Without `RIOT_API_KEY` the client is "not configured"
//! and every call fails with a friendly message; a wrong (e.g. dummy) key is
//! rejected by Riot with 401/403, which `authz::server_err` also turns into a
//! friendly message.
//!
//! Test seam (M311): `RIOT_API_BASE_URL` (or [`RiotClient::with_base_url`])
//! points the same client at a stub server on this machine. The requests,
//! their paths, riven's parsing and the budget are then the real ones; only
//! loopback addresses are accepted, so the key never goes anywhere else.

use std::time::Duration;

use riven::consts::{PlatformRoute, RegionalRoute};
use thiserror::Error;

use crate::server::rate_limit::RiotBudget;

#[derive(Debug, Error)]
pub enum RiotError {
    #[error("Riot API error: {0}")]
    Api(String),
    /// Boxed: `riven::RiotApiError` is large and would bloat every
    /// `Result<_, RiotError>` (clippy::result_large_err).
    #[error("riven error: {0}")]
    Riven(Box<riven::RiotApiError>),
    /// No `RIOT_API_KEY` is configured.
    #[error("no Riot API key configured")]
    NotConfigured,
    /// The process-wide request budget is spent; retry after this many seconds.
    #[error("Riot request budget spent; retry in {0} s")]
    Busy(u64),
}

impl RiotError {
    /// Whether asking again later cannot help: Riot has no such game (our
    /// own "not found" or an HTTP 404). Busy budgets, rate limits, a
    /// rejected key and server errors are not permanent.
    pub fn is_permanent(&self) -> bool {
        match self {
            RiotError::Api(_) => true,
            RiotError::Riven(e) => e.status_code().map(|s| s.as_u16()) == Some(404),
            RiotError::NotConfigured | RiotError::Busy(_) => false,
        }
    }
}

impl From<riven::RiotApiError> for RiotError {
    fn from(e: riven::RiotApiError) -> Self {
        RiotError::Riven(Box::new(e))
    }
}

/// Requests a background sync leaves in the budget for people who are
/// waiting for an answer (linking an account, opening a game) (M311).
pub const SYNC_RESERVE: u32 = 12;

/// Match ids per page: the most Riot returns for one request.
pub const MATCH_ID_PAGE: u32 = 100;

/// `url` when it is `http://127.0.0.1:<port>` or `http://localhost:<port>`
/// (a trailing slash is dropped); `None` for any other address.
pub fn loopback_base_url(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let port = url
        .strip_prefix("http://127.0.0.1:")
        .or_else(|| url.strip_prefix("http://localhost:"))?;
    port.parse::<u16>()
        .ok()
        .filter(|p| *p > 0)
        .map(|_| url.to_string())
}

/// Requests one match-history sync makes: the ID list plus 20 matches.
pub const MATCH_HISTORY_REQUESTS: u32 = 21;

/// How long a single request may wait for a budget token before the job
/// gives up with [`RiotError::Busy`].
const MAX_TOKEN_WAIT: Duration = Duration::from_secs(5);

/// The shared Riot API client.
pub struct RiotClient {
    api: Option<riven::RiotApi>,
    budget: RiotBudget,
}

impl RiotClient {
    /// Build from `RIOT_API_KEY` and the `RIOT_GLOBAL_BUDGET_*` variables.
    pub fn from_env() -> Self {
        Self::new(std::env::var("RIOT_API_KEY").ok(), RiotBudget::from_env())
    }

    /// Build from the validated configuration (`config::AppConfig`).
    pub fn from_config(cfg: &crate::server::config::RiotConfig) -> Self {
        let budget = RiotBudget::new(cfg.budget_per_sec, cfg.budget_per_min);
        match &cfg.base_url {
            Some(url) => Self::with_base_url(cfg.api_key.clone(), budget, url),
            None => Self::new(cfg.api_key.clone(), budget),
        }
    }

    /// A client that sends its requests to a stub on this machine instead of
    /// Riot. An address that is not loopback leaves the client unconfigured.
    pub fn with_base_url(key: Option<String>, budget: RiotBudget, url: &str) -> Self {
        let mut client = Self::new(key.clone(), budget);
        client.api = match (client.api, loopback_base_url(url), key) {
            (Some(_), Some(url), Some(key)) => Some(riven::RiotApi::new(
                riven::RiotApiConfig::with_key(key.trim()).set_base_url(url),
            )),
            (Some(_), None, _) => {
                tracing::error!(
                    "RIOT_API_BASE_URL is not a loopback address; Riot features are off"
                );
                None
            }
            _ => None,
        };
        client
    }

    /// A client for `key` (`None` or blank: not configured).
    pub fn new(key: Option<String>, budget: RiotBudget) -> Self {
        let key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
        let api = match key {
            // riven panics on a key that is not a valid HTTP header value.
            Some(k) if k.bytes().all(|b| b.is_ascii_graphic()) => Some(riven::RiotApi::new(k)),
            Some(_) => {
                tracing::warn!("RIOT_API_KEY contains invalid characters; Riot features are off");
                None
            }
            None => None,
        };
        Self { api, budget }
    }

    /// Whether a key is configured (it may still be rejected by Riot).
    pub fn is_configured(&self) -> bool {
        self.api.is_some()
    }

    fn api(&self) -> Result<&riven::RiotApi, RiotError> {
        self.api.as_ref().ok_or(RiotError::NotConfigured)
    }

    /// Take one request token from the global budget, waiting up to
    /// `MAX_TOKEN_WAIT` for it.
    async fn take(&self) -> Result<(), RiotError> {
        loop {
            match self.budget.try_take() {
                Ok(()) => return Ok(()),
                Err(wait) if wait <= MAX_TOKEN_WAIT => tokio::time::sleep(wait).await,
                Err(wait) => return Err(RiotError::Busy(wait.as_secs().max(1))),
            }
        }
    }

    /// Fail fast with [`RiotError::Busy`] unless the global budget can cover
    /// a job of about `requests` Riot calls right now. Also fails with
    /// [`RiotError::NotConfigured`] when there is no key.
    pub fn ensure_headroom(&self, requests: u32) -> Result<(), RiotError> {
        self.api()?;
        self.budget
            .headroom(requests)
            .map_err(|wait| RiotError::Busy(wait.as_secs().max(1)))
    }

    pub async fn get_puuid(
        &self,
        game_name: &str,
        tag_line: &str,
        platform: PlatformRoute,
    ) -> Result<String, RiotError> {
        let api = self.api()?;
        self.take().await?;
        let account = api
            .account_v1()
            .get_by_riot_id(account_region_for(platform), game_name, tag_line)
            .await?
            .ok_or_else(|| RiotError::Api(format!("Account {game_name}#{tag_line} not found")))?;
        Ok(account.puuid)
    }

    pub async fn fetch_match_history(
        &self,
        puuid: &str,
        queue_id: Option<i32>,
        platform: PlatformRoute,
    ) -> Result<Vec<MatchData>, RiotError> {
        let api = self.api()?;

        let queue_filter = queue_id.map(|q| riven::consts::Queue::from(q as u16));

        self.take().await?;
        let match_ids = api
            .match_v5()
            .get_match_ids_by_puuid(
                platform.to_regional(),
                puuid,
                Some(20),
                None,
                queue_filter,
                None,
                None,
                None,
            )
            .await?;

        let mut results = Vec::new();

        for mid in match_ids {
            self.take().await?;
            let Some(m) = api
                .match_v5()
                .get_match(platform.to_regional(), &mid)
                .await?
            else {
                continue;
            };

            let Some(row) = match_data_for(&mid, &m, puuid) else {
                continue;
            };
            results.push(row);
        }

        Ok(results)
    }

    /// One page of a player's match ids in one queue (`None`: any queue),
    /// newest first (one request). `start` counts from the newest game.
    pub async fn match_ids(
        &self,
        puuid: &str,
        queue_id: Option<i32>,
        start: u32,
        count: u32,
        platform: PlatformRoute,
    ) -> Result<Vec<String>, RiotError> {
        let api = self.api()?;
        self.take().await?;
        Ok(api
            .match_v5()
            .get_match_ids_by_puuid(
                platform.to_regional(),
                puuid,
                Some(count.min(MATCH_ID_PAGE) as i32),
                None,
                queue_id.map(|q| riven::consts::Queue::from(q as u16)),
                None,
                Some(start as i32),
                None,
            )
            .await?)
    }

    /// Fetch champion mastery data for a player by PUUID.
    ///
    /// Returns a list of (champion_name, mastery_level, mastery_points) tuples,
    /// ordered by mastery points descending (highest mastery first).
    ///
    /// Returns an empty Vec on API error — callers should degrade gracefully.
    pub async fn fetch_champion_masteries(
        &self,
        puuid: &str,
        platform: PlatformRoute,
    ) -> Result<Vec<(String, i32, i32)>, RiotError> {
        let api = self.api()?;
        self.take().await?;
        let masteries = api
            .champion_mastery_v4()
            .get_all_champion_masteries_by_puuid(platform, puuid)
            .await?;
        let result = masteries
            .into_iter()
            .filter_map(|m| {
                // Use the identifier (Data Dragon canonical name) for consistency.
                // Fall back to the display name if identifier is unavailable.
                // Live Data Dragon key map first (knows champions newer
                // than this riven release), then riven's built-in table.
                let name = crate::server::data_dragon::champion_id_for_key(m.champion_id.0 as i64)
                    .or_else(|| {
                        m.champion_id
                            .identifier()
                            .or_else(|| m.champion_id.name())
                            .map(|s| s.to_string())
                    })?;
                Some((name, m.champion_level, m.champion_points))
            })
            .collect();
        Ok(result)
    }

    pub async fn fetch_player_intel(
        &self,
        puuid: &str,
        match_count: usize,
        platform: PlatformRoute,
    ) -> Result<PlayerIntelData, RiotError> {
        let api = self.api()?;
        self.take().await?;
        let match_ids = api
            .match_v5()
            .get_match_ids_by_puuid(
                platform.to_regional(),
                puuid,
                Some(match_count as i32),
                None,
                None,
                None,
                None,
                None,
            )
            .await?;

        let mut recent_champions = Vec::new();
        let mut champion_with_role: Vec<(String, String)> = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for mid in match_ids {
            self.take().await?;
            let Some(m) = api
                .match_v5()
                .get_match(platform.to_regional(), &mid)
                .await?
            else {
                continue;
            };
            if let Some(p) = m.info.participants.iter().find(|p| p.puuid == puuid) {
                let champion_name = p.champion_name.clone();
                let team_position = p.team_position.clone();
                // Track per-match role data (not deduplicated)
                champion_with_role.push((champion_name.clone(), team_position));
                // Track unique champions for recent_champions
                if seen.insert(champion_name.clone()) {
                    recent_champions.push(champion_name);
                }
            }
        }

        let mastery_data = self.fetch_champion_masteries(puuid, platform).await?;

        Ok(PlayerIntelData {
            recent_champions,
            champion_with_role,
            mastery_data,
        })
    }

    pub async fn fetch_ranked_data(
        &self,
        puuid: &str,
        platform: PlatformRoute,
    ) -> Result<Vec<RankedEntry>, RiotError> {
        let api = self.api()?;
        self.take().await?;
        let entries = api
            .league_v4()
            .get_league_entries_by_puuid(platform, puuid)
            .await?;
        Ok(entries
            .into_iter()
            .map(|e| RankedEntry {
                queue_type: format!("{:?}", e.queue_type),
                tier: e.tier.map(|t| format!("{:?}", t)).unwrap_or_default(),
                division: e.rank.map(|d| format!("{:?}", d)).unwrap_or_default(),
                lp: e.league_points,
                wins: e.wins,
                losses: e.losses,
            })
            .collect())
    }

    /// Fetch a game without its timeline (one request from the global budget).
    pub async fn fetch_match(
        &self,
        match_id: &str,
        platform: PlatformRoute,
    ) -> Result<riven::models::match_v5::Match, RiotError> {
        let api = self.api()?;
        self.take().await?;
        api.match_v5()
            .get_match(platform.to_regional(), match_id)
            .await?
            .ok_or_else(|| RiotError::Api(format!("Match {match_id} not found")))
    }

    /// Fetch a game and its timeline from Match-V5 (two requests from the
    /// global budget). `None` for the timeline: Riot has none for it.
    pub async fn fetch_match_and_timeline(
        &self,
        match_id: &str,
        platform: PlatformRoute,
    ) -> Result<
        (
            riven::models::match_v5::Match,
            Option<riven::models::match_v5::Timeline>,
        ),
        RiotError,
    > {
        let api = self.api()?;
        let m = self.fetch_match(match_id, platform).await?;
        self.take().await?;
        let timeline = api
            .match_v5()
            .get_timeline(platform.to_regional(), match_id)
            .await?;
        Ok((m, timeline))
    }

    pub async fn fetch_full_match_detail(
        &self,
        match_id: &str,
        platform: PlatformRoute,
    ) -> Result<FullMatchData, RiotError> {
        let (m, timeline) = self.fetch_match_and_timeline(match_id, platform).await?;
        Ok(full_match_from_riot(match_id, &m, timeline.as_ref()))
    }
}

/// The score line of the player `puuid` in a fetched game; `None` when they
/// are not in it.
pub fn match_data_for(
    match_id: &str,
    m: &riven::models::match_v5::Match,
    puuid: &str,
) -> Option<MatchData> {
    let p = m.info.participants.iter().find(|p| p.puuid == puuid)?;
    Some(MatchData {
        match_id: match_id.to_string(),
        queue_id: u16::from(m.info.queue_id) as i32,
        game_duration: m.info.game_duration as i32,
        game_end_epoch_ms: m.info.game_end_timestamp,
        champion: p.champion_name.clone(),
        kills: p.kills,
        deaths: p.deaths,
        assists: p.assists,
        cs: p.total_minions_killed + p.neutral_minions_killed,
        vision_score: p.vision_score,
        damage: p.total_damage_dealt_to_champions,
        win: p.win,
    })
}

/// The enemy in the same position as `user`; `None` when Riot gave no
/// position or nobody on the other side has it.
pub fn lane_opponent<'a>(
    participants: &'a [MatchParticipant],
    user: &MatchParticipant,
) -> Option<&'a MatchParticipant> {
    if user.team_position.is_empty() {
        return None;
    }
    participants
        .iter()
        .find(|p| p.team_id != user.team_id && p.team_position == user.team_position)
}

/// All ten participants of a Match-V5 game.
pub fn participants_from_match(m: &riven::models::match_v5::Match) -> Vec<MatchParticipant> {
    m.info
        .participants
        .iter()
        .map(|p| MatchParticipant {
            participant_id: p.participant_id,
            puuid: p.puuid.clone(),
            summoner_name: p.summoner_name.clone(),
            champion_name: p.champion_name.clone(),
            team_id: u16::from(p.team_id) as i32,
            team_position: p.team_position.clone(),
            kills: p.kills,
            deaths: p.deaths,
            assists: p.assists,
            cs: p.total_minions_killed + p.neutral_minions_killed,
            vision_score: p.vision_score,
            damage: p.total_damage_dealt_to_champions,
            gold_earned: p.gold_earned,
            items: [p.item0, p.item1, p.item2, p.item3, p.item4, p.item5],
            win: p.win,
        })
        .collect()
}

/// The cached form of a fetched game (no network): its participants and,
/// when Riot has a timeline, the timeline events ([`timeline_events_from_riot`]).
pub fn full_match_from_riot(
    match_id: &str,
    m: &riven::models::match_v5::Match,
    timeline: Option<&riven::models::match_v5::Timeline>,
) -> FullMatchData {
    let participants = participants_from_match(m);
    let raw_timeline_events = timeline
        .map(|t| timeline_events_from_riot(t, &participants))
        .unwrap_or_default();
    FullMatchData {
        match_id: match_id.to_string(),
        game_duration: m.info.game_duration as i32,
        game_mode: format!("{:?}", m.info.game_mode),
        participants,
        raw_timeline_events,
        has_timeline: timeline.is_some(),
    }
}

/// Convert a Match-V5 timeline into the events the app keeps (importer
/// version [`TIMELINE_VERSION`](crate::models::match_data::TIMELINE_VERSION)):
/// objectives, buildings, champion kills, ward placements and (since M149)
/// item purchases, with Riot's position where the event has one, plus one
/// `TEAMFIGHT` event per cluster of kills. Pure: no network, no database.
///
/// Positions: Match-V5 gives `CHAMPION_KILL`, `BUILDING_KILL` and
/// `ELITE_MONSTER_KILL` a position; `WARD_PLACED` and `ITEM_PURCHASED` have
/// none (a ward names its `creatorId` and `wardType` only).
pub fn timeline_events_from_riot(
    timeline: &riven::models::match_v5::Timeline,
    participants: &[MatchParticipant],
) -> Vec<TimelineEvent> {
    let team_of = |pid: Option<i32>| {
        pid.and_then(|id| participants.iter().find(|p| p.participant_id == id))
            .map(|p| p.team_id)
    };
    let mut raw_events = Vec::new();
    for frame in &timeline.info.frames {
        for event in &frame.events {
            let event_type = event.r#type.clone();
            let category = classify_event(
                &event_type,
                event.monster_type.as_deref(),
                event.building_type.as_deref(),
            );
            let Some(category) = category else { continue };

            let mut involved = Vec::new();
            if let Some(kid) = event.killer_id {
                involved.push(kid);
            }
            if let Some(vid) = event.victim_id {
                involved.push(vid);
            }
            if let Some(ref assists) = event.assisting_participant_ids {
                involved.extend(assists.iter().copied());
            }
            // The actor that is not a killer: a ward's creator, a buyer.
            let actor = match category {
                EventCategory::Ward => event.creator_id.filter(|&c| c > 0),
                EventCategory::Purchase => event.participant_id.filter(|&c| c > 0),
                _ => None,
            };
            let item_id = if category == EventCategory::Purchase {
                event.item_id
            } else {
                None
            };

            raw_events.push(TimelineEvent {
                timestamp_ms: event.timestamp,
                event_type,
                category,
                team_id: event
                    .team_id
                    .map(|t| u16::from(t) as i32)
                    .or_else(|| event.killer_team_id.map(|t| u16::from(t) as i32))
                    .or_else(|| team_of(actor)),
                killer_participant_id: event.killer_id,
                victim_participant_id: event.victim_id,
                monster_type: event.monster_type.clone(),
                monster_sub_type: event.monster_sub_type.clone(),
                building_type: event.building_type.clone(),
                is_first_blood: false, // set below
                multi_kill_length: event.multi_kill_length,
                is_teamfight: false, // set below
                involved_participants: involved,
                participant_id: actor,
                item_id,
                position: event
                    .position
                    .as_ref()
                    .map(|p| MapPosition { x: p.x, y: p.y }),
            });
        }
    }
    mark_kills(raw_events)
}

/// First blood, teamfight flags and one `TEAMFIGHT` event per cluster of
/// kills, then the events in time order.
fn mark_kills(mut raw_events: Vec<TimelineEvent>) -> Vec<TimelineEvent> {
    // Mark first blood
    if let Some(first_kill) = raw_events
        .iter_mut()
        .find(|e| e.event_type == "CHAMPION_KILL")
    {
        first_kill.is_first_blood = true;
    }

    // Detect teamfights: sliding 10s window, 4+ unique participant IDs
    let kill_events: Vec<(usize, i64, Vec<i32>)> = raw_events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.event_type == "CHAMPION_KILL")
        .map(|(i, e)| (i, e.timestamp_ms, e.involved_participants.clone()))
        .collect();

    let mut teamfight_indices: std::collections::HashSet<usize> = std::collections::HashSet::new();
    for (i, (idx, ts, _)) in kill_events.iter().enumerate() {
        let mut unique_ids: std::collections::HashSet<i32> = std::collections::HashSet::new();
        let mut window_indices = vec![*idx];
        for (jdx, jts, jparticipants) in &kill_events[i..] {
            if *jts - *ts > 10_000 {
                break;
            }
            for pid in jparticipants {
                unique_ids.insert(*pid);
            }
            window_indices.push(*jdx);
        }
        if unique_ids.len() >= 4 {
            for idx in &window_indices {
                teamfight_indices.insert(*idx);
            }
        }
    }
    for idx in &teamfight_indices {
        if let Some(e) = raw_events.get_mut(*idx) {
            e.is_teamfight = true;
        }
    }

    // Group adjacent teamfight kills into clusters and create a single TEAMFIGHT event per cluster
    let mut teamfight_clusters: Vec<Vec<usize>> = Vec::new();
    let mut sorted_tf_indices: Vec<usize> = teamfight_indices.into_iter().collect();
    sorted_tf_indices.sort();
    let mut current_cluster: Vec<usize> = Vec::new();
    for idx in sorted_tf_indices {
        if let Some(last) = current_cluster.last() {
            let last_ts = raw_events[*last].timestamp_ms;
            let cur_ts = raw_events[idx].timestamp_ms;
            if cur_ts - last_ts > 10_000 {
                if !current_cluster.is_empty() {
                    teamfight_clusters.push(current_cluster.clone());
                }
                current_cluster = vec![idx];
            } else {
                current_cluster.push(idx);
            }
        } else {
            current_cluster.push(idx);
        }
    }
    if !current_cluster.is_empty() {
        teamfight_clusters.push(current_cluster);
    }

    for cluster in teamfight_clusters {
        if cluster.is_empty() {
            continue;
        }
        let center_ts = raw_events[cluster[cluster.len() / 2]].timestamp_ms;
        let mut all_involved: Vec<i32> = cluster
            .iter()
            .flat_map(|i| raw_events[*i].involved_participants.clone())
            .collect();
        all_involved.sort();
        all_involved.dedup();
        raw_events.push(TimelineEvent {
            timestamp_ms: center_ts,
            event_type: "TEAMFIGHT".to_string(),
            category: EventCategory::Teamfight,
            team_id: None,
            killer_participant_id: None,
            victim_participant_id: None,
            monster_type: None,
            monster_sub_type: None,
            building_type: None,
            is_first_blood: false,
            multi_kill_length: None,
            is_teamfight: true,
            involved_participants: all_involved,
            participant_id: None,
            item_id: None,
            position: None,
        });
    }

    raw_events.sort_by_key(|e| e.timestamp_ms);
    raw_events
}

#[derive(Clone, Debug)]
pub struct MatchData {
    pub match_id: String,
    pub queue_id: i32,
    pub game_duration: i32,
    pub game_end_epoch_ms: Option<i64>,
    pub champion: String,
    pub kills: i32,
    pub deaths: i32,
    pub assists: i32,
    pub cs: i32,
    pub vision_score: i32,
    pub damage: i32,
    pub win: bool,
}

/// Combined intel fetch: champion names, per-match role data, and mastery data in a single call.
///
/// - `recent_champions`: unique champion names played (deduplicated)
/// - `champion_with_role`: (champion_name, team_position) per match — NOT deduplicated, used for role distribution
/// - `mastery_data`: (champion_name, mastery_level, mastery_points) from champion mastery endpoint
pub struct PlayerIntelData {
    pub recent_champions: Vec<String>,
    pub champion_with_role: Vec<(String, String)>,
    pub mastery_data: Vec<(String, i32, i32)>,
}

pub struct RankedEntry {
    pub queue_type: String,
    pub tier: String,
    pub division: String,
    pub lp: i32,
    pub wins: i32,
    pub losses: i32,
}

use crate::models::match_data::{
    EventCategory, MapPosition, MatchParticipant, PerformanceStats, TimelineEvent,
};

pub struct FullMatchData {
    pub match_id: String,
    pub game_duration: i32,
    pub game_mode: String,
    pub participants: Vec<MatchParticipant>,
    pub raw_timeline_events: Vec<TimelineEvent>,
    /// Whether Riot returned a timeline (a re-import never replaces stored
    /// events with nothing).
    pub has_timeline: bool,
}

pub fn platform_route_from_str(region: &str) -> PlatformRoute {
    match region {
        "EUW" => PlatformRoute::EUW1,
        "EUNE" => PlatformRoute::EUN1,
        "NA" => PlatformRoute::NA1,
        "KR" => PlatformRoute::KR,
        "BR" => PlatformRoute::BR1,
        "LAN" => PlatformRoute::LA1,
        "LAS" => PlatformRoute::LA2,
        "OCE" => PlatformRoute::OC1,
        "TR" => PlatformRoute::TR1,
        "RU" => PlatformRoute::RU,
        "JP" => PlatformRoute::JP1,
        "SG" => PlatformRoute::SG2,
        "TW" => PlatformRoute::TW2,
        "VN" => PlatformRoute::VN2,
        "ME" => PlatformRoute::ME1,
        _ => PlatformRoute::EUW1, // safe fallback
    }
}

/// The account-v1 cluster for a platform. account-v1 is served only by
/// AMERICAS, ASIA and EUROPE (any of them finds any account; the nearest is
/// recommended), not by SEA, which match-v5 uses for OCE and South East Asia.
pub fn account_region_for(platform: PlatformRoute) -> RegionalRoute {
    match platform {
        PlatformRoute::NA1 | PlatformRoute::BR1 | PlatformRoute::LA1 | PlatformRoute::LA2 => {
            RegionalRoute::AMERICAS
        }
        PlatformRoute::KR
        | PlatformRoute::JP1
        | PlatformRoute::OC1
        | PlatformRoute::SG2
        | PlatformRoute::TW2
        | PlatformRoute::VN2 => RegionalRoute::ASIA,
        _ => RegionalRoute::EUROPE,
    }
}

/// Region used when neither the profile nor the team has one.
pub const DEFAULT_REGION: &str = "EUW";

/// Region codes the profile and team forms offer.
pub const REGION_CODES: &[&str] = &[
    "EUW", "EUNE", "NA", "KR", "BR", "LAN", "LAS", "OCE", "TR", "RU", "JP", "SG", "TW", "VN", "ME",
];

pub fn is_known_region(code: &str) -> bool {
    REGION_CODES.contains(&code)
}

/// The platform a Match-V5 ID names (`"EUW1_7123456789"` is EUW1).
pub fn platform_from_match_id(match_id: &str) -> Option<PlatformRoute> {
    match_id
        .split_once('_')?
        .0
        .to_ascii_uppercase()
        .parse()
        .ok()
}

/// The platform route for the first region code that is set, in order of
/// preference (for example the user's profile region, then the team's).
/// Falls back to EUW.
pub fn platform_for(regions: &[Option<&str>]) -> PlatformRoute {
    let code = regions
        .iter()
        .flatten()
        .map(|r| r.trim())
        .find(|r| !r.is_empty())
        .unwrap_or(DEFAULT_REGION);
    platform_route_from_str(code)
}

fn classify_event(
    event_type: &str,
    _monster_type: Option<&str>,
    _building_type: Option<&str>,
) -> Option<EventCategory> {
    match event_type {
        "ELITE_MONSTER_KILL" => Some(EventCategory::Objective),
        "BUILDING_KILL" => Some(EventCategory::Tower),
        "CHAMPION_KILL" => Some(EventCategory::Kill),
        "WARD_PLACED" => Some(EventCategory::Ward),
        // Kept since M149 so recalls can be inferred from shop visits
        // (`models::match_data::infer_recalls`); never drawn.
        "ITEM_PURCHASED" => Some(EventCategory::Purchase),
        // ITEM_UNDO is the shop's "undo purchase", not a recall: Riot's
        // Match-V5 timeline has no event for pressing B (M141). Skip it with
        // GAME_END, ITEM_SOLD, SKILL_LEVEL_UP, etc.
        _ => None,
    }
}

pub fn compute_performance(
    participants: &[MatchParticipant],
    user_participant_id: i32,
    game_duration_secs: i32,
) -> PerformanceStats {
    let user = participants
        .iter()
        .find(|p| p.participant_id == user_participant_id)
        .expect("user participant must exist");
    let total_damage: i32 = participants.iter().map(|p| p.damage).sum();
    let damage_share_pct = if total_damage > 0 {
        (user.damage as f32 / total_damage as f32) * 100.0
    } else {
        0.0
    };
    let game_min = game_duration_secs as f32 / 60.0;
    let cs_per_min = if game_min > 0.0 {
        user.cs as f32 / game_min
    } else {
        0.0
    };
    let avg_cs_per_min = if game_min > 0.0 {
        participants.iter().map(|p| p.cs as f32).sum::<f32>() / 10.0 / game_min
    } else {
        0.0
    };
    let avg_vision = participants
        .iter()
        .map(|p| p.vision_score as f32)
        .sum::<f32>()
        / 10.0;
    let avg_gold = participants
        .iter()
        .map(|p| p.gold_earned as f32)
        .sum::<f32>()
        / 10.0;

    // Lane opponent: same position, opposite team
    let lane_opponent = lane_opponent(participants, user);

    PerformanceStats {
        damage_share_pct,
        vision_score: user.vision_score,
        vision_score_avg: avg_vision,
        cs_per_min,
        cs_per_min_avg: avg_cs_per_min,
        gold_earned: user.gold_earned,
        gold_earned_avg: avg_gold,
        lane_opponent_damage: lane_opponent.map(|o| o.damage),
        lane_opponent_vision: lane_opponent.map(|o| o.vision_score),
        lane_opponent_cs_per_min: lane_opponent.map(|o| {
            if game_min > 0.0 {
                o.cs as f32 / game_min
            } else {
                0.0
            }
        }),
        lane_opponent_gold: lane_opponent.map(|o| o.gold_earned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use riven::consts::{PlatformRoute, RegionalRoute};

    #[test]
    fn platform_route_from_str_all_regions() {
        assert_eq!(platform_route_from_str("EUW"), PlatformRoute::EUW1);
        assert_eq!(platform_route_from_str("EUNE"), PlatformRoute::EUN1);
        assert_eq!(platform_route_from_str("NA"), PlatformRoute::NA1);
        assert_eq!(platform_route_from_str("KR"), PlatformRoute::KR);
        assert_eq!(platform_route_from_str("BR"), PlatformRoute::BR1);
        assert_eq!(platform_route_from_str("LAN"), PlatformRoute::LA1);
        assert_eq!(platform_route_from_str("LAS"), PlatformRoute::LA2);
        assert_eq!(platform_route_from_str("OCE"), PlatformRoute::OC1);
        assert_eq!(platform_route_from_str("TR"), PlatformRoute::TR1);
        assert_eq!(platform_route_from_str("RU"), PlatformRoute::RU);
        assert_eq!(platform_route_from_str("JP"), PlatformRoute::JP1);
        assert_eq!(platform_route_from_str("SG"), PlatformRoute::SG2);
        assert_eq!(platform_route_from_str("TW"), PlatformRoute::TW2);
        assert_eq!(platform_route_from_str("VN"), PlatformRoute::VN2);
        assert_eq!(platform_route_from_str("ME"), PlatformRoute::ME1);
        assert_eq!(platform_route_from_str("unknown"), PlatformRoute::EUW1);
        assert_eq!(platform_route_from_str(""), PlatformRoute::EUW1);
    }

    #[test]
    fn platform_prefers_the_first_region_that_is_set() {
        assert_eq!(platform_for(&[Some("KR"), Some("NA")]), PlatformRoute::KR);
        assert_eq!(platform_for(&[None, Some("NA")]), PlatformRoute::NA1);
        assert_eq!(
            platform_for(&[Some("  "), Some("EUNE")]),
            PlatformRoute::EUN1
        );
        assert_eq!(platform_for(&[None, None]), PlatformRoute::EUW1);
        assert_eq!(platform_for(&[]), PlatformRoute::EUW1);
        assert!(is_known_region("OCE"));
        assert!(!is_known_region("Mars"));
        for code in REGION_CODES {
            // Every offered code maps to a route other than the fallback,
            // except EUW itself.
            if *code != "EUW" {
                assert_ne!(platform_route_from_str(code), PlatformRoute::EUW1, "{code}");
            }
        }
    }

    #[test]
    fn match_ids_name_their_platform() {
        assert_eq!(
            platform_from_match_id("EUW1_7123456789"),
            Some(PlatformRoute::EUW1)
        );
        assert_eq!(platform_from_match_id("na1_1"), Some(PlatformRoute::NA1));
        assert_eq!(platform_from_match_id("KR_42"), Some(PlatformRoute::KR));
        assert_eq!(platform_from_match_id("MOON1_1"), None);
        assert_eq!(platform_from_match_id("nounderscore"), None);
    }

    #[tokio::test]
    async fn an_unconfigured_client_reports_not_configured() {
        let c = RiotClient::new(None, RiotBudget::new(20, 50));
        assert!(!c.is_configured());
        assert!(matches!(
            c.get_puuid("a", "b", PlatformRoute::EUW1).await,
            Err(RiotError::NotConfigured)
        ));
        assert!(matches!(
            c.ensure_headroom(1),
            Err(RiotError::NotConfigured)
        ));
        let blank = RiotClient::new(Some("   ".into()), RiotBudget::new(20, 50));
        assert!(!blank.is_configured());
        let bad = RiotClient::new(Some("key\nwith newline".into()), RiotBudget::new(20, 50));
        assert!(
            !bad.is_configured(),
            "invalid header characters must not panic"
        );
    }

    #[tokio::test]
    async fn a_spent_budget_fails_fast_with_busy() {
        let c = RiotClient::new(Some("RGAPI-dummy".into()), RiotBudget::new(10, 1));
        assert!(c.is_configured());
        // Long window holds 2 requests; a 5-request job cannot start once
        // they are used.
        c.budget.try_take().unwrap();
        c.budget.try_take().unwrap();
        match c.ensure_headroom(5) {
            Err(RiotError::Busy(secs)) => assert!(secs >= 1),
            other => panic!("expected Busy, got {other:?}"),
        }
    }

    #[test]
    fn account_region_mapping() {
        // account-v1 has no SEA cluster: OCE and South East Asia use ASIA,
        // the Middle East uses EUROPE.
        assert_eq!(account_region_for(PlatformRoute::OC1), RegionalRoute::ASIA);
        assert_eq!(account_region_for(PlatformRoute::SG2), RegionalRoute::ASIA);
        assert_eq!(account_region_for(PlatformRoute::TW2), RegionalRoute::ASIA);
        assert_eq!(account_region_for(PlatformRoute::VN2), RegionalRoute::ASIA);
        assert_eq!(
            account_region_for(PlatformRoute::ME1),
            RegionalRoute::EUROPE
        );
        for p in [
            PlatformRoute::OC1,
            PlatformRoute::SG2,
            PlatformRoute::TW2,
            PlatformRoute::VN2,
            PlatformRoute::ME1,
        ] {
            assert_ne!(account_region_for(p), RegionalRoute::SEA, "{p:?}");
        }
        // AMERICAS group
        assert_eq!(
            account_region_for(PlatformRoute::NA1),
            RegionalRoute::AMERICAS
        );
        assert_eq!(
            account_region_for(PlatformRoute::BR1),
            RegionalRoute::AMERICAS
        );
        assert_eq!(
            account_region_for(PlatformRoute::LA1),
            RegionalRoute::AMERICAS
        );
        assert_eq!(
            account_region_for(PlatformRoute::LA2),
            RegionalRoute::AMERICAS
        );
        // ASIA group
        assert_eq!(account_region_for(PlatformRoute::KR), RegionalRoute::ASIA);
        assert_eq!(account_region_for(PlatformRoute::JP1), RegionalRoute::ASIA);
        // EUROPE group
        assert_eq!(
            account_region_for(PlatformRoute::EUW1),
            RegionalRoute::EUROPE
        );
        assert_eq!(
            account_region_for(PlatformRoute::EUN1),
            RegionalRoute::EUROPE
        );
        assert_eq!(
            account_region_for(PlatformRoute::TR1),
            RegionalRoute::EUROPE
        );
        assert_eq!(account_region_for(PlatformRoute::RU), RegionalRoute::EUROPE);
    }

    #[test]
    fn test_classify_event_types() {
        assert!(matches!(
            classify_event("ELITE_MONSTER_KILL", Some("BARON_NASHOR"), None),
            Some(EventCategory::Objective)
        ));
        assert!(matches!(
            classify_event("BUILDING_KILL", None, Some("TOWER_BUILDING")),
            Some(EventCategory::Tower)
        ));
        assert!(matches!(
            classify_event("CHAMPION_KILL", None, None),
            Some(EventCategory::Kill)
        ));
        assert!(matches!(
            classify_event("WARD_PLACED", None, None),
            Some(EventCategory::Ward)
        ));
        // An item undo is a shop action, never a recall (M141).
        assert!(classify_event("ITEM_UNDO", None, None).is_none());
        // Purchases are kept (M149) to infer recalls; no rail draws them.
        assert!(matches!(
            classify_event("ITEM_PURCHASED", None, None),
            Some(EventCategory::Purchase)
        ));
        assert!(classify_event("GAME_END", None, None).is_none());
    }

    #[test]
    fn test_compute_performance_stats() {
        use crate::models::match_data::MatchParticipant;

        let user = MatchParticipant {
            participant_id: 1,
            puuid: "user1".into(),
            summoner_name: "User".into(),
            champion_name: "Ahri".into(),
            team_id: 100,
            team_position: "MIDDLE".into(),
            kills: 10,
            deaths: 2,
            assists: 5,
            cs: 200,
            vision_score: 30,
            damage: 20000,
            gold_earned: 12000,
            items: [3157, 3089, 3135, 0, 0, 0],
            win: true,
        };

        let mut all_participants = vec![user];
        for i in 2..=10 {
            all_participants.push(MatchParticipant {
                participant_id: i,
                puuid: format!("player{i}"),
                summoner_name: format!("Player{i}"),
                champion_name: "Garen".into(),
                team_id: if i <= 5 { 100 } else { 200 },
                team_position: match i {
                    2 | 7 => "TOP",
                    3 | 8 => "JUNGLE",
                    4 | 9 => "BOTTOM",
                    5 | 10 => "UTILITY",
                    _ => "MIDDLE",
                }
                .into(),
                kills: 5,
                deaths: 5,
                assists: 5,
                cs: 150,
                vision_score: 20,
                damage: 15000,
                gold_earned: 10000,
                items: [0; 6],
                win: i <= 5,
            });
        }

        let perf = compute_performance(&all_participants, 1, 1800); // 30 min game
                                                                    // User did 20000 damage out of total (20000 + 9*15000 = 155000)
        let expected_share = 20000.0_f32 / 155000.0 * 100.0;
        assert!((perf.damage_share_pct - expected_share).abs() < 0.1);
        assert!((perf.cs_per_min - (200.0_f32 / 30.0)).abs() < 0.1);
        assert_eq!(perf.vision_score, 30);
        // Lane opponent is participant with team_position="MIDDLE" on team 200
        assert!(perf.lane_opponent_damage.is_some());
    }

    /// A trimmed Match-V5 timeline that deserializes into riven's own type
    /// (the Sand Table fixture is read as JSON values and has no full
    /// participant frames). Hand-written, not captured from Riot.
    const RIVEN_TIMELINE: &str =
        include_str!("../../tests/fixtures/riot_match_v5_timeline_riven.json");

    fn fixture_participants() -> Vec<MatchParticipant> {
        (1..=10)
            .map(|pid| MatchParticipant {
                participant_id: pid,
                puuid: format!("fx-{pid:02}"),
                summoner_name: format!("P{pid}"),
                champion_name: "Ahri".into(),
                team_id: if pid <= 5 { 100 } else { 200 },
                team_position: String::new(),
                kills: 0,
                deaths: 0,
                assists: 0,
                cs: 0,
                vision_score: 0,
                damage: 0,
                gold_earned: 0,
                items: [0; 6],
                win: pid <= 5,
            })
            .collect()
    }

    fn converted() -> Vec<TimelineEvent> {
        let t: riven::models::match_v5::Timeline =
            serde_json::from_str(RIVEN_TIMELINE).expect("fixture is a riven Timeline");
        timeline_events_from_riot(&t, &fixture_participants())
    }

    #[test]
    fn conversion_keeps_purchases_with_buyer_item_and_team() {
        let events = converted();
        let buys: Vec<(i64, Option<i32>, Option<i32>, Option<i32>)> = events
            .iter()
            .filter(|e| e.category == EventCategory::Purchase)
            .map(|e| (e.timestamp_ms, e.participant_id, e.item_id, e.team_id))
            .collect();
        assert_eq!(
            buys,
            vec![
                (1200, Some(1), Some(1055), Some(100)),
                (1500, Some(1), Some(2003), Some(100)),
                (1800, Some(6), Some(1056), Some(200)),
                (320_000, Some(6), Some(1001), Some(200)),
                (400_000, Some(1), Some(3802), Some(100)),
                (410_000, Some(1), Some(2003), Some(100)),
            ]
        );
        assert!(events.iter().all(|e| e.event_type != "ITEM_PURCHASED"
            || (e.position.is_none() && e.involved_participants.is_empty())));
    }

    #[test]
    fn conversion_keeps_positions_where_riot_has_them() {
        let events = converted();
        let pos = |kind: &str| {
            events
                .iter()
                .find(|e| e.event_type == kind)
                .and_then(|e| e.position)
        };
        assert_eq!(pos("CHAMPION_KILL"), Some(MapPosition { x: 5000, y: 9000 }));
        assert_eq!(
            pos("ELITE_MONSTER_KILL"),
            Some(MapPosition { x: 9866, y: 4414 })
        );
        assert_eq!(pos("BUILDING_KILL"), Some(MapPosition { x: 8955, y: 8510 }));
        // Match-V5 gives wards no position; they name their creator.
        let wards: Vec<(Option<i32>, Option<i32>, Option<MapPosition>)> = events
            .iter()
            .filter(|e| e.category == EventCategory::Ward)
            .map(|e| (e.participant_id, e.team_id, e.position))
            .collect();
        assert_eq!(
            wards,
            vec![(Some(1), Some(100), None), (Some(7), Some(200), None)]
        );
    }

    #[test]
    fn conversion_skips_other_events_and_marks_first_blood() {
        let events = converted();
        for skipped in [
            "PAUSE_END",
            "SKILL_LEVEL_UP",
            "ITEM_UNDO",
            "GAME_END",
            "MYSTERY_EVENT_FROM_A_FUTURE_PATCH",
        ] {
            assert!(events.iter().all(|e| e.event_type != skipped), "{skipped}");
        }
        let kill = events
            .iter()
            .find(|e| e.event_type == "CHAMPION_KILL")
            .unwrap();
        assert!(kill.is_first_blood);
        assert_eq!(kill.involved_participants, vec![1, 6, 2]);
        assert_eq!(kill.participant_id, None);
        assert!(events
            .windows(2)
            .all(|w| w[0].timestamp_ms <= w[1].timestamp_ms));
    }

    #[test]
    fn converted_purchases_give_inferred_recalls() {
        use crate::models::match_data::{infer_recalls, RECALL_EVENT_TYPE};
        let recalls = infer_recalls(&converted());
        // Participant 1's visit at 6:40 (two purchases 10 s apart) is one
        // recall; participant 6's purchase 20 s after dying is the respawn,
        // and the purchases before 1:30 are the opening shop.
        let got: Vec<(i64, Option<i32>, &str)> = recalls
            .iter()
            .map(|e| (e.timestamp_ms, e.participant_id, e.event_type.as_str()))
            .collect();
        assert_eq!(got, vec![(400_000, Some(1), RECALL_EVENT_TYPE)]);
    }

    #[test]
    fn the_base_url_is_loopback_only() {
        assert_eq!(
            loopback_base_url("http://127.0.0.1:3999/").as_deref(),
            Some("http://127.0.0.1:3999")
        );
        assert!(loopback_base_url("http://localhost:3999").is_some());
        for bad in [
            "https://example.com",
            "http://127.0.0.1",
            "http://127.0.0.1:0",
            "http://127.0.0.1:80@example.com",
            "http://127.0.0.1.example.com:80",
            "http://127.0.0.1:3999/path",
            "",
        ] {
            assert!(loopback_base_url(bad).is_none(), "{bad}");
        }
        let key = || Some("RGAPI-dummy".to_string());
        let budget = || RiotBudget::new(20, 50);
        assert!(!RiotClient::with_base_url(key(), budget(), "https://example.com").is_configured());
        assert!(RiotClient::with_base_url(key(), budget(), "http://127.0.0.1:1").is_configured());
        assert!(!RiotClient::with_base_url(None, budget(), "http://127.0.0.1:1").is_configured());
    }

    #[test]
    fn only_missing_games_are_permanent_failures() {
        assert!(RiotError::Api("Match X not found".into()).is_permanent());
        assert!(!RiotError::Busy(3).is_permanent());
        assert!(!RiotError::NotConfigured.is_permanent());
    }
}
