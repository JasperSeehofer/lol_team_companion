//! The derived block of one synced ranked game (M311): pure functions from a
//! match and its timeline to [`SoloStats`]. No network, no database.
//!
//! How the numbers are read:
//! - **Minute marks.** Riot sends one frame a minute, a few milliseconds
//!   late. The 10-minute value is the first frame from 9:59 to 10:30; a game
//!   that ended earlier has none.
//! - **Differences** are the player minus the lane opponent: the enemy Riot
//!   puts in the same position. CS counts lane minions and jungle monsters.
//! - **Deaths** are the timeline's `CHAMPION_KILL` events with the player as
//!   victim (executions included).
//! - **Ahead** means at least [`AHEAD_GOLD`] total gold more than the lane
//!   opponent at the last minute mark before the death, so the gold the
//!   death itself gave away does not count.
//! - **Enemy half**: the map is cut along the river, the line through its
//!   centre where `x + y` is [`RIVER_SUM`]. Blue's base is at the bottom left
//!   (small sums), red's at the top right.

use riven::models::match_v5::{Match, Timeline};

use crate::models::match_data::{
    MatchParticipant, SoloStats, TimelineEvent, DERIVED_EVENTS, DERIVED_NONE, DERIVED_TIMELINE,
};
use crate::server::riot;

/// The gold lead over the lane opponent that counts as ahead: one kill.
pub const AHEAD_GOLD: i32 = 300;

/// `x + y` on the river line. Summoner's Rift spans -120 to 14,870 in x and
/// -120 to 14,980 in y, so its centre is (7,375, 7,430).
pub const RIVER_SUM: i32 = 14_805;

/// Deaths before this count as early.
const EARLY_MS: i64 = 10 * 60_000;

/// One player's totals at one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameLine {
    pub at_ms: i64,
    pub cs: i32,
    pub gold: i32,
    pub xp: i32,
}

/// A player's line through the timeline's frames, in time order.
pub fn frame_lines(timeline: &Timeline, participant_id: i32) -> Vec<FrameLine> {
    timeline
        .info
        .frames
        .iter()
        .filter_map(|f| {
            let p = f.participant_frames.as_ref()?.get(&participant_id)?;
            Some(FrameLine {
                at_ms: i64::from(f.timestamp),
                cs: p.minions_killed + p.jungle_minions_killed,
                gold: p.total_gold,
                xp: p.xp,
            })
        })
        .collect()
}

/// The totals at a minute mark; `None` when the game ended before it.
pub fn at_minute(lines: &[FrameLine], minute: i64) -> Option<FrameLine> {
    let mark = minute * 60_000;
    lines
        .iter()
        .find(|l| l.at_ms >= mark - 1_000 && l.at_ms <= mark + 30_000)
        .copied()
}

/// "15.24.612.1234" is patch "15.24".
pub fn patch_of(game_version: &str) -> Option<String> {
    let mut parts = game_version.split('.');
    let (major, minor) = (parts.next()?, parts.next()?);
    let number = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    (number(major) && number(minor)).then(|| format!("{major}.{minor}"))
}

/// Whether a map position is in the half of the enemy of `team_id`.
pub fn in_enemy_half(team_id: i32, x: i32, y: i32) -> bool {
    if team_id == 100 {
        x + y > RIVER_SUM
    } else {
        x + y < RIVER_SUM
    }
}

/// Deaths of a player that happened while they were [`AHEAD_GOLD`] or more
/// ahead of the lane opponent at the last frame before.
pub fn deaths_while_ahead(deaths_ms: &[i64], me: &[FrameLine], opponent: &[FrameLine]) -> i32 {
    let gold_before =
        |lines: &[FrameLine], t: i64| lines.iter().rev().find(|l| l.at_ms <= t).map(|l| l.gold);
    deaths_ms
        .iter()
        .filter(|&&t| {
            matches!((gold_before(me, t), gold_before(opponent, t)),
                (Some(mine), Some(theirs)) if mine - theirs >= AHEAD_GOLD)
        })
        .count() as i32
}

/// What the scoreboard alone says: position, side, lane opponent.
fn from_scoreboard(participants: &[MatchParticipant], me: &MatchParticipant) -> SoloStats {
    let side = match me.team_id {
        100 => Some("blue".to_string()),
        200 => Some("red".to_string()),
        _ => None,
    };
    SoloStats {
        team_position: Some(me.team_position.clone()).filter(|p| !p.is_empty()),
        side,
        lane_opponent_champion: riot::lane_opponent(participants, me)
            .map(|o| o.champion_name.clone()),
        derived_from: Some(DERIVED_NONE.to_string()),
        ..SoloStats::default()
    }
}

/// Add what the kill events say. Returns the death times.
fn add_deaths(stats: &mut SoloStats, me: &MatchParticipant, events: &[TimelineEvent]) -> Vec<i64> {
    let deaths: Vec<&TimelineEvent> = events
        .iter()
        .filter(|e| {
            e.event_type == "CHAMPION_KILL" && e.victim_participant_id == Some(me.participant_id)
        })
        .collect();
    let times: Vec<i64> = deaths.iter().map(|e| e.timestamp_ms).collect();
    stats.deaths_pre10 = Some(times.iter().filter(|&&t| t < EARLY_MS).count() as i32);
    stats.first_death_ms = times.iter().min().copied();
    // One death without a place and the count would be a guess.
    stats.deaths_enemy_half = deaths.iter().try_fold(0, |n, e| {
        e.position
            .map(|p| n + i32::from(in_enemy_half(me.team_id, p.x, p.y)))
    });
    times
}

/// The block of a freshly fetched game. `None` when `puuid` did not play.
pub fn from_riot(
    m: &Match,
    timeline: Option<&Timeline>,
    participants: &[MatchParticipant],
    events: &[TimelineEvent],
    puuid: &str,
) -> Option<SoloStats> {
    let me = participants
        .iter()
        .find(|p| !puuid.is_empty() && p.puuid == puuid)?;
    let mut stats = from_scoreboard(participants, me);
    stats.patch = patch_of(&m.info.game_version);
    let Some(timeline) = timeline.filter(|t| !t.info.frames.is_empty()) else {
        return Some(stats);
    };
    stats.derived_from = Some(DERIVED_TIMELINE.to_string());
    let deaths = add_deaths(&mut stats, me, events);
    if let Some(opponent) = riot::lane_opponent(participants, me) {
        let mine = frame_lines(timeline, me.participant_id);
        let theirs = frame_lines(timeline, opponent.participant_id);
        let diff = |minute: i64, of: fn(&FrameLine) -> i32| {
            Some(of(&at_minute(&mine, minute)?) - of(&at_minute(&theirs, minute)?))
        };
        stats.cs_diff_10 = diff(10, |l| l.cs);
        stats.cs_diff_15 = diff(15, |l| l.cs);
        stats.gold_diff_10 = diff(10, |l| l.gold);
        stats.gold_diff_15 = diff(15, |l| l.gold);
        stats.xp_diff_10 = diff(10, |l| l.xp);
        stats.xp_diff_15 = diff(15, |l| l.xp);
        if !mine.is_empty() && !theirs.is_empty() {
            stats.deaths_while_ahead = Some(deaths_while_ahead(&deaths, &mine, &theirs));
        }
    }
    Some(stats)
}

/// What a game cached before M311 can still tell (migration 18): its
/// scoreboard and events, no frames and no patch. The player is found by
/// PUUID, else by the champion they played when only one participant has it.
pub fn from_cache(
    participants: &[MatchParticipant],
    events: &[TimelineEvent],
    puuid: &str,
    champion: &str,
) -> Option<SoloStats> {
    let by_puuid = participants
        .iter()
        .find(|p| !puuid.is_empty() && p.puuid == puuid);
    let me = by_puuid.or_else(|| {
        let mut same = participants
            .iter()
            .filter(|p| p.champion_name.eq_ignore_ascii_case(champion));
        same.next().filter(|_| same.next().is_none())
    })?;
    let mut stats = from_scoreboard(participants, me);
    stats.derived_from = Some(DERIVED_EVENTS.to_string());
    if !events.is_empty() {
        add_deaths(&mut stats, me, events);
    }
    Some(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::riot::{full_match_from_riot, FullMatchData};

    /// Synthetic, not captured from Riot (tests/fixtures/make_synthetic_ranked.py).
    const MATCH: &str = include_str!("../../tests/fixtures/synthetic_ranked_match.json");
    const TIMELINE: &str = include_str!("../../tests/fixtures/synthetic_ranked_timeline.json");

    fn fixture() -> (Match, Timeline, FullMatchData) {
        let m: Match = serde_json::from_str(MATCH).expect("fixture is a riven Match");
        let t: Timeline = serde_json::from_str(TIMELINE).expect("fixture is a riven Timeline");
        let full = full_match_from_riot("EUW1_9000000001", &m, Some(&t));
        (m, t, full)
    }

    fn stats_of(puuid: &str) -> SoloStats {
        let (m, t, full) = fixture();
        from_riot(
            &m,
            Some(&t),
            &full.participants,
            &full.raw_timeline_events,
            puuid,
        )
        .unwrap()
    }

    #[test]
    fn the_fixture_game_gives_every_number() {
        assert_eq!(
            stats_of("synthetic-puuid-03"),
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
        );
    }

    #[test]
    fn the_lane_opponent_sees_the_mirror() {
        let s = stats_of("synthetic-puuid-08");
        assert_eq!(s.side.as_deref(), Some("red"));
        assert_eq!(s.lane_opponent_champion.as_deref(), Some("Ahri"));
        assert_eq!((s.cs_diff_10, s.gold_diff_15), (Some(-8), Some(440)));
        assert_eq!((s.deaths_pre10, s.first_death_ms), (Some(1), Some(400_000)));
        // (8300, 8200) is on red's own side of the river.
        assert_eq!(s.deaths_enemy_half, Some(0));
    }

    #[test]
    fn a_player_without_deaths_has_zeros_and_no_first_death() {
        let s = stats_of("synthetic-puuid-02");
        assert_eq!((s.deaths_pre10, s.first_death_ms), (Some(0), None));
        assert_eq!(
            (s.deaths_while_ahead, s.deaths_enemy_half),
            (Some(0), Some(0))
        );
    }

    #[test]
    fn no_timeline_leaves_the_numbers_out() {
        let (m, _, full) = fixture();
        let s = from_riot(&m, None, &full.participants, &[], "synthetic-puuid-03").unwrap();
        assert_eq!(s.derived_from.as_deref(), Some(DERIVED_NONE));
        assert_eq!(s.lane_opponent_champion.as_deref(), Some("Syndra"));
        assert_eq!((s.deaths_pre10, s.cs_diff_10), (None, None));
        assert!(from_riot(&m, None, &full.participants, &[], "someone-else").is_none());
        assert!(from_riot(&m, None, &full.participants, &[], "").is_none());
    }

    #[test]
    fn a_short_game_has_no_fifteen_minute_numbers() {
        let (m, mut t, full) = fixture();
        t.info.frames.retain(|f| f.timestamp < 12 * 60_000);
        let s = from_riot(&m, Some(&t), &full.participants, &[], "synthetic-puuid-03").unwrap();
        assert_eq!((s.cs_diff_10, s.cs_diff_15), (Some(8), None));
    }

    #[test]
    fn without_a_position_there_is_no_lane_opponent() {
        let (m, t, mut full) = fixture();
        full.participants[2].team_position.clear();
        let s = from_riot(
            &m,
            Some(&t),
            &full.participants,
            &full.raw_timeline_events,
            "synthetic-puuid-03",
        )
        .unwrap();
        assert_eq!((s.team_position, s.lane_opponent_champion), (None, None));
        assert_eq!((s.gold_diff_10, s.deaths_while_ahead), (None, None));
        assert_eq!(s.deaths_pre10, Some(2));
    }

    #[test]
    fn minute_marks_take_the_first_frame_after_the_mark() {
        let l = |at_ms: i64| FrameLine {
            at_ms,
            cs: 0,
            gold: 0,
            xp: 0,
        };
        let lines = [l(540_150), l(600_170), l(612_000)];
        assert_eq!(at_minute(&lines, 10), Some(l(600_170)));
        // The game ended at 9:45: its last frame is not the 10-minute mark.
        assert_eq!(at_minute(&[l(540_150), l(585_000)], 10), None);
        assert_eq!(at_minute(&[], 10), None);
    }

    #[test]
    fn ahead_is_measured_before_the_death() {
        let l = |at_ms: i64, gold: i32| FrameLine {
            at_ms,
            cs: 0,
            gold,
            xp: 0,
        };
        let me = [l(0, 500), l(60_000, 1_300), l(120_000, 1_400)];
        let them = [l(0, 500), l(60_000, 1_000), l(120_000, 1_700)];
        assert_eq!(deaths_while_ahead(&[61_000], &me, &them), 1);
        assert_eq!(deaths_while_ahead(&[30_000, 121_000], &me, &them), 0);
        assert_eq!(deaths_while_ahead(&[60_000, 119_000], &me, &them), 2);
    }

    #[test]
    fn the_river_cuts_the_map() {
        // Fountains, then the two outer mid towers.
        for (x, y, reds_half) in [
            (400, 400, false),
            (14_300, 14_400, true),
            (5_846, 6_396, false),
            (8_955, 8_510, true),
        ] {
            assert_eq!(in_enemy_half(100, x, y), reds_half, "blue at {x},{y}");
            assert_eq!(in_enemy_half(200, x, y), !reds_half, "red at {x},{y}");
        }
    }

    #[test]
    fn patches_are_major_and_minor() {
        assert_eq!(patch_of("15.24.612.1234").as_deref(), Some("15.24"));
        assert_eq!(patch_of("15"), None);
        assert_eq!(patch_of("a.b"), None);
        assert_eq!(patch_of(""), None);
    }

    #[test]
    fn a_cached_game_gives_what_needs_no_frames() {
        let (_, _, full) = fixture();
        let ev = &full.raw_timeline_events;
        let s = from_cache(&full.participants, ev, "synthetic-puuid-03", "Ahri").unwrap();
        assert_eq!(s.derived_from.as_deref(), Some(DERIVED_EVENTS));
        assert_eq!((s.deaths_pre10, s.deaths_enemy_half), (Some(2), Some(2)));
        assert_eq!(
            (s.patch, s.cs_diff_10, s.deaths_while_ahead),
            (None, None, None)
        );
        // By champion when the PUUID is not in the list, only when unique.
        assert!(from_cache(&full.participants, ev, "", "ahri").is_some());
        assert!(from_cache(&full.participants, ev, "", "Zed").is_none());
        let mut twice = full.participants.clone();
        twice[0].champion_name = "Ahri".into();
        assert!(from_cache(&twice, ev, "", "Ahri").is_none());
        // Deaths without a place (cached before M149): no half is claimed.
        let mut old = ev.clone();
        old.iter_mut().for_each(|e| e.position = None);
        let s = from_cache(&full.participants, &old, "synthetic-puuid-03", "Ahri").unwrap();
        assert_eq!((s.deaths_pre10, s.deaths_enemy_half), (Some(2), None));
        // Only a scoreboard: no events, no death count.
        let s = from_cache(&full.participants, &[], "synthetic-puuid-03", "Ahri").unwrap();
        assert_eq!(s.deaths_pre10, None);
    }

    #[test]
    fn synced_games_keep_only_the_own_identity() {
        use crate::models::match_data::{identities_withheld, withhold_others};
        let (_, _, full) = fixture();
        assert!(!identities_withheld(&full.participants));
        let kept = withhold_others(&full.participants, "synthetic-puuid-03");
        assert!(identities_withheld(&kept));
        for (a, b) in full.participants.iter().zip(&kept) {
            if a.participant_id == 3 {
                assert_eq!(a, b);
                continue;
            }
            assert!(b.puuid.is_empty() && b.summoner_name.is_empty());
            assert_eq!(
                (&a.champion_name, &a.team_position, a.cs),
                (&b.champion_name, &b.team_position, b.cs)
            );
        }
        let none = withhold_others(&full.participants, "");
        assert!(none.iter().all(|p| p.puuid.is_empty()));
    }
}
