//! Match detail: one game's scoreboard per side, the timeline with event
//! markers shaped by category, and the signed-in player's performance
//! against the game average or their lane opponent.

use crate::components::ui::{
    AvatarSize, Button, ButtonSize, ButtonVariant, Callout, CalloutTone, ChampionAvatar, DraftSide,
    GameResult, GlyphSize, Moment, PageHeader, PageShell, ResultGlyph, Role, RoleLabel,
    SectionHeader, Segment, SegmentSize, SegmentedControl, SideMarker, SideText, Skeleton,
    SkeletonGroup, SkeletonShape, Table, Td, Th, TimelineScrub, Tr,
};
use crate::models::match_data::{
    EventCategory, MatchDetail, MatchParticipant, PerformanceStats, TimelineEvent,
};
use leptos::prelude::*;

#[server]
pub async fn fetch_match_detail(
    match_id: String,
) -> Result<crate::models::match_data::MatchDetail, ServerFnError> {
    use crate::server::{authz, db, rate_limit::Bucket, riot};

    let authz::Ctx { db: surreal, user } = authz::authed().await?;

    if match_id.is_empty() {
        return Err(ServerFnError::new("No match ID provided"));
    }
    // Riot match IDs look like "EUW1_7123456789".
    let valid_id = match_id.split_once('_').is_some_and(|(platform, num)| {
        !platform.is_empty()
            && platform.chars().all(|c| c.is_ascii_alphanumeric())
            && !num.is_empty()
            && num.chars().all(|c| c.is_ascii_digit())
    });
    if !valid_id || match_id.len() > 32 {
        return Err(ServerFnError::new(authz::NOT_FOUND));
    }

    // Cache hit path
    let cached = db::get_cached_match_detail(&surreal, &match_id)
        .await
        .map_err(authz::server_err)?;
    let was_cached = cached.is_some();
    let own_champion = if was_cached {
        db::user_champion_in_match(&surreal, &user.id, &match_id)
            .await
            .map_err(authz::server_err)?
    } else {
        None
    };
    // A game cached by a sync names nobody but the player it was synced for
    // (M311). For someone else who may have played in it, only Riot can tell
    // which player they are: fetch it as if it were not cached.
    let own_puuid = user.riot_puuid.as_deref().unwrap_or("");
    let cached = cached.filter(|(participants, ..)| {
        !crate::models::match_data::identities_withheld(participants)
            || own_puuid.is_empty()
            || own_champion.is_some()
            || participants.iter().any(|p| p.puuid == own_puuid)
            || crate::models::match_data::is_demo_match_id(&match_id)
            || !authz::riot().is_ok_and(|r| r.is_configured())
    });
    if let Some((participants, timeline_events, game_duration, game_mode)) = cached {
        let by_puuid = user.riot_puuid.as_deref().and_then(|puuid| {
            participants
                .iter()
                .find(|p| !puuid.is_empty() && p.puuid == puuid)
                .map(|p| p.participant_id)
        });
        // Without a matching PUUID, the user's own synced row for this game
        // names their champion (the seed tool's demo game has no real PUUIDs).
        let user_pid = match by_puuid {
            Some(pid) => pid,
            None => own_champion
                .and_then(|champ| {
                    participants
                        .iter()
                        .find(|p| p.champion_name.eq_ignore_ascii_case(&champ))
                        .map(|p| p.participant_id)
                })
                .unwrap_or(1),
        };
        let performance = riot::compute_performance(&participants, user_pid, game_duration);
        let (timeline_events, has_purchase_data) =
            crate::models::match_data::viewer_timeline(timeline_events, &participants, user_pid);

        return Ok(crate::models::match_data::MatchDetail {
            match_id: match_id.clone(),
            game_duration,
            game_mode,
            participants,
            timeline_events,
            user_participant_id: user_pid,
            user_puuid: user.riot_puuid.clone().unwrap_or_default(),
            performance,
            has_purchase_data,
        });
    }

    // Cache miss: fetch from Riot API. The seed tool's fictional games
    // (`SEED1_...`) are never looked up on Riot.
    if crate::models::match_data::is_demo_match_id(&match_id) {
        return Err(ServerFnError::new(authz::NOT_FOUND));
    }
    authz::rate_limit(Bucket::Riot).await?;
    let riot_client = authz::riot()?;
    if !riot_client.is_configured() {
        return Err(ServerFnError::new(
            "Riot features are off on this server right now.",
        ));
    }
    // Match + timeline.
    riot_client.ensure_headroom(2).map_err(authz::server_err)?;

    // The match ID names its platform ("EUW1_..."); fall back to the profile.
    let platform = riot::platform_from_match_id(&match_id)
        .unwrap_or_else(|| riot::platform_for(&[user.riot_region.as_deref()]));
    let full = riot_client
        .fetch_full_match_detail(&match_id, platform)
        .await
        .map_err(authz::server_err)?;

    let user_pid = full
        .participants
        .iter()
        .find(|p| p.puuid == user.riot_puuid.as_deref().unwrap_or(""))
        .map(|p| p.participant_id)
        .unwrap_or(1);
    let performance = riot::compute_performance(&full.participants, user_pid, full.game_duration);

    // Store in cache (non-fatal on failure)
    let stored = if was_cached {
        db::replace_match_timeline(
            &surreal,
            &match_id,
            &full.participants,
            &full.raw_timeline_events,
            full.game_duration,
            &full.game_mode,
        )
        .await
    } else {
        db::store_match_detail(
            &surreal,
            &match_id,
            &full.participants,
            &full.raw_timeline_events,
            full.game_duration,
            &full.game_mode,
        )
        .await
    };
    if let Err(e) = stored {
        tracing::warn!("Failed to cache match detail for {match_id}: {e}");
    }

    let (timeline_events, has_purchase_data) = crate::models::match_data::viewer_timeline(
        full.raw_timeline_events,
        &full.participants,
        user_pid,
    );
    Ok(crate::models::match_data::MatchDetail {
        match_id,
        game_duration: full.game_duration,
        game_mode: full.game_mode,
        participants: full.participants,
        timeline_events,
        user_participant_id: user_pid,
        user_puuid: user.riot_puuid.unwrap_or_default(),
        performance,
        has_purchase_data,
    })
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn format_damage(damage: i32) -> String {
    if damage >= 1000 {
        format!("{:.1}k", damage as f64 / 1000.0)
    } else {
        damage.to_string()
    }
}

fn format_gold(gold: i32) -> String {
    if gold >= 1000 {
        format!("{:.1}k", gold as f64 / 1000.0)
    } else {
        gold.to_string()
    }
}

fn format_duration(secs: i32) -> String {
    let m = secs / 60;
    let s = secs % 60;
    format!("{m}:{s:02}")
}

fn timeline_pct(event_timestamp_ms: i64, game_duration_secs: i32) -> f64 {
    let game_ms = game_duration_secs as f64 * 1000.0;
    if game_ms <= 0.0 {
        return 0.0;
    }
    ((event_timestamp_ms as f64 / game_ms) * 100.0).clamp(0.0, 100.0)
}

/// The name a player is shown with: their summoner name, or their champion
/// when there is none (a synced game keeps no names of other players, M311,
/// and Riot leaves the field empty for some accounts).
fn shown_name(p: &MatchParticipant) -> &str {
    if p.summoner_name.trim().is_empty() {
        &p.champion_name
    } else {
        &p.summoner_name
    }
}

fn event_tooltip(event: &TimelineEvent, participants: &[MatchParticipant]) -> String {
    let time_min = event.timestamp_ms / 60_000;
    let time_sec = (event.timestamp_ms % 60_000) / 1000;
    let time_str = format!("{time_min}:{time_sec:02}");
    match event.event_type.as_str() {
        "ELITE_MONSTER_KILL" => {
            let monster = event.monster_type.as_deref().unwrap_or("Monster");
            let sub = event
                .monster_sub_type
                .as_deref()
                .map(|s| format!(" ({s})"))
                .unwrap_or_default();
            format!("{time_str} - {monster}{sub} killed")
        }
        "BUILDING_KILL" => {
            let building = event.building_type.as_deref().unwrap_or("Building");
            format!("{time_str} - {building} destroyed")
        }
        "CHAMPION_KILL" => {
            let killer = event
                .killer_participant_id
                .and_then(|id| participants.iter().find(|p| p.participant_id == id))
                .map(shown_name)
                .unwrap_or("Unknown");
            let victim = event
                .victim_participant_id
                .and_then(|id| participants.iter().find(|p| p.participant_id == id))
                .map(shown_name)
                .unwrap_or("Unknown");
            let mut text = format!("{time_str} - {killer} killed {victim}");
            if event.is_first_blood {
                text.push_str(" (First Blood)");
            }
            if let Some(mk) = event.multi_kill_length {
                if mk >= 2 {
                    text.push_str(&format!(" ({mk}x kill)"));
                }
            }
            text
        }
        "WARD_PLACED" => format!("{time_str} - Ward placed"),
        crate::models::match_data::RECALL_EVENT_TYPE => {
            let who = event
                .participant_id
                .and_then(|id| participants.iter().find(|p| p.participant_id == id))
                .map(shown_name)
                .unwrap_or("Unknown");
            format!("Inferred recall, {time_str} - {who} back to base")
        }
        "TEAMFIGHT" => format!(
            "{time_str} - Teamfight ({} players)",
            event.involved_participants.len()
        ),
        _ => format!("{time_str} - {}", event.event_type),
    }
}

// ---------------------------------------------------------------------------
// Scoreboard
// ---------------------------------------------------------------------------

fn position_role(pos: &str) -> Option<Role> {
    match pos {
        "TOP" => Some(Role::Top),
        "JUNGLE" => Some(Role::Jungle),
        "MIDDLE" => Some(Role::Mid),
        "BOTTOM" => Some(Role::Bot),
        "UTILITY" => Some(Role::Support),
        _ => None,
    }
}

#[component]
fn ItemIcon(item_id: i32) -> impl IntoView {
    if item_id > 0 {
        view! {
            <img
                src=crate::models::ddragon::item_icon_url(item_id)
                class="size-6 rounded-ctl border border-rule"
                alt=format!("Item {item_id}")
                loading="lazy"
                width="24"
                height="24"
            />
        }
        .into_any()
    } else {
        view! { <span class="size-6 rounded-ctl border border-dashed border-rule" aria-hidden="true" /> }.into_any()
    }
}

/// "12 / 10 / 24" with no-break spaces, so a K/D/A never wraps.
pub(crate) fn kda_text(kills: i32, deaths: i32, assists: i32) -> String {
    format!("{kills}\u{00a0}/\u{00a0}{deaths}\u{00a0}/\u{00a0}{assists}")
}

/// Rows of one scoreboard in role order (Top to Support, unknown roles
/// last), padded with empty slots to five so both teams' tables have the
/// same rows and the same role sits on the same row in both.
fn scoreboard_rows(mut participants: Vec<MatchParticipant>) -> Vec<Option<MatchParticipant>> {
    let order = |p: &MatchParticipant| {
        position_role(&p.team_position)
            .and_then(|r| Role::ALL.iter().position(|x| *x == r))
            .unwrap_or(Role::ALL.len())
    };
    participants.sort_by_key(|p| (order(p), p.participant_id));
    let mut rows: Vec<Option<MatchParticipant>> = participants.into_iter().map(Some).collect();
    while rows.len() < 5 {
        rows.push(None);
    }
    rows
}

#[component]
fn TeamScoreboard(
    side: DraftSide,
    team_win: bool,
    participants: Vec<MatchParticipant>,
    user_participant_id: i32,
    /// Row under the pointer or focus, in either team (the same role).
    hover_row: RwSignal<Option<usize>>,
    /// Row pinned by a tap or click on its position, in either team.
    pinned_row: RwSignal<Option<usize>>,
) -> impl IntoView {
    let id = match side {
        DraftSide::Blue => "blue-side-h",
        DraftSide::Red => "red-side-h",
    };
    let rows = scoreboard_rows(participants);
    let on_keydown = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Escape" && pinned_row.get_untracked().is_some() {
            pinned_row.set(None);
        }
    };
    view! {
        <section aria-labelledby=id data-scoreboard=side.label().to_lowercase() on:keydown=on_keydown>
            <h2 id=id class="mb-3 flex items-center gap-3 font-display text-heading font-semibold text-primary">
                <SideMarker side=side text=SideText::Long />
                <ResultGlyph result=GameResult::from_win(team_win) size=GlyphSize::Sm word=true />
            </h2>
            <Table caption=format!("{} side scoreboard", side.label()) caption_hidden=true fit=true>
                <thead>
                    <tr>
                        <Th class="w-20">"Pos."</Th>
                        <Th>"Player"</Th>
                        <Th numeric=true class="w-32">"K / D / A"</Th>
                        <Th class="hidden w-48 lg:table-cell">"Items"</Th>
                        <Th numeric=true class="hidden w-24 md:table-cell">"Damage"</Th>
                        <Th numeric=true class="hidden w-20 md:table-cell">"Gold"</Th>
                        <Th numeric=true class="hidden w-20 md:table-cell">"Vision"</Th>
                    </tr>
                </thead>
                <tbody>
                    {rows.into_iter().enumerate().map(|(i, p)| {
                        let active = Signal::derive(move || pinned_row.get().or(hover_row.get()) == Some(i));
                        let pinned = Signal::derive(move || pinned_row.get() == Some(i));
                        let enter = move || hover_row.set(Some(i));
                        let leave = move || {
                            if hover_row.get_untracked() == Some(i) {
                                hover_row.set(None);
                            }
                        };
                        let Some(p) = p else {
                            return view! {
                                <Tr>
                                    <Td><span class="block h-9"></span></Td>
                                    <Td muted=true><span class="sr-only">"No player"</span></Td>
                                    <Td>""</Td>
                                    <Td class="hidden lg:table-cell">""</Td>
                                    <Td class="hidden md:table-cell">""</Td>
                                    <Td class="hidden md:table-cell">""</Td>
                                    <Td class="hidden md:table-cell">""</Td>
                                </Tr>
                            }.into_any();
                        };
                        let is_user = p.participant_id == user_participant_id;
                        let items = p.items;
                        let role = position_role(&p.team_position);
                        let role_word = role.map(|r| r.label().to_string()).unwrap_or_else(|| format!("row {}", i + 1));
                        let avatar_class = if is_user {
                            "inline-flex shrink-0 rounded-ctl outline outline-2 outline-offset-1 outline-accent"
                        } else {
                            "inline-flex shrink-0"
                        };
                        // A player without a name is shown by champion, once (M311).
                        let name = shown_name(&p).to_string();
                        let champion_line =
                            (name != p.champion_name).then(|| p.champion_name.clone());
                        view! {
                            <Tr highlight=active current=is_user on:mouseenter=move |_| enter() on:mouseleave=move |_| leave() on:focusin=move |_| enter() on:focusout=move |_| leave()>
                                <Td>
                                    <Button
                                        variant=ButtonVariant::Quiet
                                        size=ButtonSize::Touch
                                        pressed=pinned
                                        aria_label=format!("Highlight {role_word} in both teams")
                                        on_click=Callback::new(move |_| pinned_row.update(|r| *r = if *r == Some(i) { None } else { Some(i) }))
                                    >
                                        {match role {
                                            Some(r) => view! { <RoleLabel role=r /> }.into_any(),
                                            None => view! { <span class="text-caption text-muted">"None"</span> }.into_any(),
                                        }}
                                    </Button>
                                </Td>
                                <Td>
                                    <span class="flex h-9 min-w-0 items-center gap-2" data-player-cell=is_user.then_some("you")>
                                        <span class=avatar_class data-you-accent=is_user.then_some("true")>
                                            <ChampionAvatar name=p.champion_name.clone() size=AvatarSize::Sm decorative=true />
                                        </span>
                                        <span class="min-w-0 flex-1">
                                            <span class="block truncate font-medium text-primary">
                                                {name}
                                                {is_user.then(|| view! { <span class="sr-only">", you"</span> })}
                                            </span>
                                            {champion_line.map(|c| view! { <span class="block truncate text-caption text-muted">{c}</span> })}
                                        </span>
                                    </span>
                                </Td>
                                <Td numeric=true><span data-kda>{kda_text(p.kills, p.deaths, p.assists)}</span></Td>
                                <Td class="hidden lg:table-cell">
                                    <span class="flex gap-1">
                                        {items.into_iter().map(|i| view! { <ItemIcon item_id=i /> }).collect_view()}
                                    </span>
                                </Td>
                                <Td numeric=true class="hidden md:table-cell">{format_damage(p.damage)}</Td>
                                <Td numeric=true class="hidden md:table-cell">{format_gold(p.gold_earned)}</Td>
                                <Td numeric=true class="hidden md:table-cell">{p.vision_score}</Td>
                            </Tr>
                        }.into_any()
                    }).collect_view()}
                </tbody>
            </Table>
        </section>
    }
}

// ---------------------------------------------------------------------------
// Timeline markers: one shape per category, the side in colour
// ---------------------------------------------------------------------------

/// The marker shape of a timeline category, as SVG in a 16 x 16 box.
fn marker_shape(category: &EventCategory, big: bool) -> AnyView {
    let (fill, stroke) = ("currentColor", "currentColor");
    match category {
        EventCategory::Objective if big => view! { <polygon points="8,0 16,8 8,16 0,8" fill=fill /> }.into_any(),
        EventCategory::Objective => view! { <polygon points="8,2 14,8 8,14 2,8" fill=fill /> }.into_any(),
        EventCategory::Tower => view! { <rect x="3" y="3" width="10" height="10" fill=fill /> }.into_any(),
        EventCategory::Kill => view! { <polygon points="8,2 14,13 2,13" fill=fill /> }.into_any(),
        EventCategory::Ward => view! { <path d="M8 3v10M3 8h10" stroke=stroke stroke-width="2.5" /> }.into_any(),
        // Inferred, so a dashed outline (DESIGN 6.3: inferred = dashed).
        EventCategory::Recall => view! { <circle cx="8" cy="8" r="5" fill="none" stroke=stroke stroke-width="2" stroke-dasharray="2.6 2" /> }.into_any(),
        // Never drawn: `viewer_timeline` removes purchases.
        EventCategory::Purchase => view! { <circle cx="8" cy="8" r="1.5" fill=fill /> }.into_any(),
        EventCategory::Teamfight => view! { <polygon points="4,1 12,1 16,8 12,15 4,15 0,8" fill="none" stroke=stroke stroke-width="2" /> }.into_any(),
    }
}

fn category_word(c: &EventCategory) -> &'static str {
    match c {
        EventCategory::Objective => "Objective",
        EventCategory::Tower => "Tower",
        EventCategory::Kill => "Kill",
        EventCategory::Ward => "Ward",
        EventCategory::Recall => "Recall (inferred)",
        EventCategory::Purchase => "Purchase",
        EventCategory::Teamfight => "Teamfight",
    }
}

/// The stable `data-event-category` value of a category (tests select by it).
fn category_key(c: &EventCategory) -> &'static str {
    match c {
        EventCategory::Recall => "Recall",
        other => category_word(other),
    }
}

const CATEGORIES: [EventCategory; 6] = [
    EventCategory::Objective,
    EventCategory::Tower,
    EventCategory::Kill,
    EventCategory::Ward,
    EventCategory::Recall,
    EventCategory::Teamfight,
];

/// One rail of the timeline: a group of event kinds on its own track.
struct Rail {
    key: &'static str,
    name: &'static str,
    kinds: &'static [EventCategory],
    caption: Option<&'static str>,
}

/// The three rails, top to bottom (M141, the owner's grouping). Riot's
/// Match-V5 timeline has no recall event; since M149 the vision rail adds
/// recalls inferred from item purchases (`models::match_data::infer_recalls`),
/// drawn with a dashed outline, when the stored game has purchases
/// ([`rails_for`] for a game imported before).
static RAILS: [Rail; 3] = [
    Rail {
        key: "objectives",
        name: "Objectives",
        kinds: &[EventCategory::Objective, EventCategory::Tower],
        caption: None,
    },
    Rail {
        key: "fights",
        name: "Fights",
        kinds: &[EventCategory::Kill, EventCategory::Teamfight],
        caption: None,
    },
    Rail {
        key: "vision",
        name: "Vision",
        kinds: &[EventCategory::Ward, EventCategory::Recall],
        caption: Some(RECALL_CAPTION),
    },
];

/// The vision rail's caption when recalls are drawn (atelier card A).
const RECALL_CAPTION: &str = "Wards: yours only. Recalls: your team. Recalls are inferred from item purchases at the fountain; Riot reports no recall event.";

/// The vision rail's caption for a game imported before purchases were kept.
/// Members cannot re-import (admins only), so it says why, not what to do.
const NO_PURCHASES_CAPTION: &str = "Wards: yours only. This game was stored without item purchases, so recalls and positions are not drawn.";

/// The vision rail of a game imported before item purchases were kept
/// (M149): wards only, no recall toggle (no empty markers), and the line
/// that says why they are missing.
static VISION_WITHOUT_PURCHASES: Rail = Rail {
    key: "vision",
    name: "Vision",
    kinds: &[EventCategory::Ward],
    caption: Some(NO_PURCHASES_CAPTION),
};

/// The rails for a game: the vision rail depends on whether its stored
/// timeline holds item purchases.
fn rails_for(has_purchase_data: bool) -> [&'static Rail; 3] {
    let vision = if has_purchase_data {
        &RAILS[2]
    } else {
        &VISION_WITHOUT_PURCHASES
    };
    [&RAILS[0], &RAILS[1], vision]
}

/// Within a rail, a marker closer than this (in percent of the game) to the
/// previous one on its lane moves to the second lane instead of overlapping.
const LANE_GAP_PCT: f64 = 1.2;

/// Lane (0 or 1) for each position, given positions sorted by time. Markers
/// never hide each other's whole shape: a crowded marker takes the lane whose
/// last marker is furthest away.
fn assign_lanes(sorted_pcts: &[f64]) -> Vec<u8> {
    let mut last = [f64::NEG_INFINITY; 2];
    sorted_pcts
        .iter()
        .map(|&p| {
            let lane = if p - last[0] >= LANE_GAP_PCT {
                0
            } else if p - last[1] >= LANE_GAP_PCT || last[1] < last[0] {
                1
            } else {
                0
            };
            last[lane as usize] = p;
            lane
        })
        .collect()
}

/// How many events the phone row "Events near the playhead" shows.
const NEAR_ROW_LEN: usize = 5;

/// The phone row's events (M149): up to `n` consecutive entries of `order`
/// (visible events sorted by `(timestamp_ms, idx)`) nearest to `at_ms`, in
/// time order. The `selected` event, when visible, is always in the window,
/// so a press on a row button or Previous / Next keeps it on screen.
fn near_window(
    order: &[(usize, i64)],
    at_ms: i64,
    selected: Option<usize>,
    n: usize,
) -> Vec<(usize, i64)> {
    if order.is_empty() || n == 0 {
        return Vec::new();
    }
    let (mut lo, mut hi) = match selected.and_then(|s| order.iter().position(|(i, _)| *i == s)) {
        Some(p) => (p, p + 1),
        None => {
            let p = order.partition_point(|(_, t)| *t < at_ms);
            (p, p)
        }
    };
    while hi - lo < n && (lo > 0 || hi < order.len()) {
        let left = (lo > 0).then(|| at_ms - order[lo - 1].1);
        let right = (hi < order.len()).then(|| order[hi].1 - at_ms);
        match (left, right) {
            (Some(l), Some(r)) if r < l => hi += 1,
            (Some(_), _) => lo -= 1,
            (None, _) => hi += 1,
        }
    }
    order[lo..hi].to_vec()
}

/// How a marker is drawn: (big shape, side colour class, the user was
/// involved, inferred). Inferred events (M149: recalls) are drawn with a
/// dashed outline, by `marker_shape` on the track and also on the edge of
/// the phone row's button (DESIGN 6.3: inferred = dashed).
fn marker_look(e: &TimelineEvent, user_pid: i32) -> (bool, &'static str, bool, bool) {
    let big = matches!(e.monster_type.as_deref(), Some(m) if m.contains("BARON") || m.contains("HORDE"))
        || e.category == EventCategory::Teamfight;
    let side = match e.team_id {
        Some(100) => "text-side-blue",
        Some(200) => "text-side-red",
        _ => "text-muted",
    };
    let mine =
        e.killer_participant_id == Some(user_pid) || e.involved_participants.contains(&user_pid);
    let inferred = e.category == EventCategory::Recall;
    (big, side, mine, inferred)
}

/// The short name of an objective, for the scrubber's moments.
fn objective_word(monster_type: Option<&str>) -> &'static str {
    match monster_type.unwrap_or("") {
        "DRAGON" => "Dragon",
        "BARON_NASHOR" => "Baron",
        "RIFTHERALD" => "Herald",
        "HORDE" => "Voidgrubs",
        "ATAKHAN" => "Atakhan",
        _ => "Objective",
    }
}

#[component]
fn Timeline(
    d: MatchDetail,
    user_champion: String,
    opponent_champion: String,
    user_win: bool,
) -> impl IntoView {
    let shown: [RwSignal<bool>; 6] = std::array::from_fn(|_| RwSignal::new(true));
    let selected = RwSignal::new(None::<usize>);
    let duration = d.game_duration;
    let duration_secs = duration.max(0) as u32;
    let playhead = RwSignal::new(0u32);
    let user_pid = d.user_participant_id;
    let has_purchase_data = d.has_purchase_data;
    let events = StoredValue::new(d.timeline_events.clone());
    let participants = StoredValue::new(d.participants.clone());
    let match_id = d.match_id.clone();
    let cat_index = |c: &EventCategory| CATEGORIES.iter().position(|x| x == c).unwrap_or(0);
    let moments: Vec<Moment> = {
        let mut m: Vec<Moment> = d
            .timeline_events
            .iter()
            .filter(|e| e.category == EventCategory::Objective)
            .map(|e| {
                Moment::new(
                    (e.timestamp_ms.max(0) / 1000) as u32,
                    objective_word(e.monster_type.as_deref()),
                )
            })
            .collect();
        m.sort_by_key(|x| x.at);
        m
    };
    // Visible events sorted by time, for Previous / Next.
    let visible_order = move || {
        let mut v: Vec<(usize, i64)> = events.with_value(|evs| {
            evs.iter()
                .enumerate()
                .filter(|(_, e)| shown[cat_index(&e.category)].get())
                .map(|(i, e)| (i, e.timestamp_ms))
                .collect()
        });
        v.sort_by_key(|(i, t)| (*t, *i));
        v
    };
    let step = move |forward: bool| {
        let order = visible_order();
        if order.is_empty() {
            return;
        }
        let pos = selected
            .get_untracked()
            .and_then(|s| order.iter().position(|(i, _)| *i == s));
        let next = match (pos, forward) {
            (None, true) => 0,
            (None, false) => order.len() - 1,
            (Some(p), true) => (p + 1).min(order.len() - 1),
            (Some(p), false) => p.saturating_sub(1),
        };
        let (idx, ts) = order[next];
        selected.set(Some(idx));
        playhead.set((ts.max(0) / 1000) as u32);
    };
    let playhead_pct = move || timeline_pct(playhead.get() as i64 * 1000, duration);
    // Below `md` the track markers sit about 12 px apart late in a game, too
    // close for a 44 px target; the "Events near the playhead" row carries
    // them instead, and the track markers leave the tab order (taps on them
    // still work). `tabindex` cannot follow a CSS breakpoint, so the width is
    // read after hydration (and on resize). Before that, and without
    // JavaScript, the track markers stay focusable.
    let phone = RwSignal::new(false);
    #[cfg(feature = "hydrate")]
    {
        let below_md = || {
            web_sys::window()
                .and_then(|w| w.match_media("(min-width: 48rem)").ok().flatten())
                .is_some_and(|m| !m.matches())
        };
        Effect::new(move |_| phone.set(below_md()));
        let handle = window_event_listener(leptos::ev::resize, move |_| {
            let now = below_md();
            if phone.get_untracked() != now {
                phone.set(now);
            }
        });
        on_cleanup(move || handle.remove());
    }
    // The phone row's events: shown events nearest the playhead (see `near_window`).
    let near = Memo::new(move |_| {
        near_window(
            &visible_order(),
            playhead.get() as i64 * 1000,
            selected.get(),
            NEAR_ROW_LEN,
        )
    });
    view! {
        <section aria-labelledby="timeline-h" data-timeline>
            <SectionHeader title="Timeline" id="timeline-h" meta=format!("0:00 to {}", format_duration(duration)) />
            <div class="flex flex-col gap-4">
                {rails_for(has_purchase_data).into_iter().map(|rail| {
                    let kinds: Vec<usize> = rail.kinds.iter().map(cat_index).collect();
                    let kinds_any = kinds.clone();
                    let kinds_all = kinds.clone();
                    let kinds_toggle = kinds.clone();
                    let kinds_track = kinds.clone();
                    let total = events.with_value(|evs| evs.iter().filter(|e| kinds.contains(&cat_index(&e.category))).count());
                    let any_shown = Signal::derive(move || kinds_any.iter().any(|&k| shown[k].get()));
                    view! {
                        <div role="group" aria-label=format!("{} rail", rail.name) data-rail=rail.key class="grid grid-cols-[6rem_minmax(0,1fr)] gap-y-1.5">
                            <div class="col-start-2 flex flex-wrap items-center gap-x-2 gap-y-1">
                                {rail.kinds.iter().map(|c| {
                                    let sig = shown[cat_index(c)];
                                    view! {
                                        <Button size=ButtonSize::Sm variant=ButtonVariant::Secondary pressed=Signal::derive(move || sig.get()) on_click=Callback::new(move |_| sig.update(|v| *v = !*v))>
                                            <svg viewBox="0 0 16 16" class="size-3 text-secondary" aria-hidden="true">{marker_shape(c, false)}</svg>
                                            {category_word(c)}
                                        </Button>
                                    }
                                }).collect_view()}
                                {rail.caption.map(|c| view! { <span class="text-caption text-muted">{c}</span> })}
                            </div>
                            <div class="flex items-center pr-2">
                                <Button
                                    size=ButtonSize::Sm
                                    variant=ButtonVariant::Quiet
                                    pressed=any_shown
                                    aria_label=format!("Show or hide all of {}", rail.name)
                                    on_click=Callback::new(move |_| {
                                        let on = !kinds_all.iter().any(|&k| shown[k].get_untracked());
                                        for &k in &kinds_toggle {
                                            shown[k].set(on);
                                        }
                                    })
                                >
                                    <span class="eyebrow">{rail.name}</span>
                                </Button>
                            </div>
                            {move || {
                                let parts = participants.get_value();
                                let mut visible: Vec<(usize, TimelineEvent)> = events
                                    .get_value()
                                    .into_iter()
                                    .enumerate()
                                    .filter(|(_, e)| kinds_track.contains(&cat_index(&e.category)) && shown[cat_index(&e.category)].get())
                                    .collect();
                                visible.sort_by_key(|(i, e)| (e.timestamp_ms, *i));
                                let pcts: Vec<f64> = visible.iter().map(|(_, e)| timeline_pct(e.timestamp_ms, duration)).collect();
                                let lanes = assign_lanes(&pcts);
                                let two = lanes.contains(&1);
                                let track = if two {
                                    "relative h-16 w-full border border-rule bg-ink-1"
                                } else {
                                    "relative h-11 w-full border border-rule bg-ink-1"
                                };
                                let empty = if total == 0 { "None of these in this game." } else { "Hidden. Turn a kind on to show it." };
                                view! {
                                    <div class=track data-timeline-track=true>
                                        <div class="absolute inset-x-0 top-1/2 h-px -translate-y-1/2 bg-rule" aria-hidden="true"></div>
                                        <span class="pointer-events-none absolute inset-y-0 z-10 w-px bg-accent" style=move || format!("left: {:.2}%", playhead_pct()) aria-hidden="true" data-playhead></span>
                                        {visible.is_empty().then(|| view! { <p class="absolute inset-0 flex items-center justify-center text-label text-muted">{empty}</p> })}
                                        {visible.into_iter().zip(pcts).zip(lanes).map(|(((idx, e), left), lane)| {
                                            let label = event_tooltip(&e, &parts);
                                            let (big, side, mine, inferred) = marker_look(&e, user_pid);
                                            let size = if big { "size-4" } else { "size-3" };
                                            let top = match (two, lane) {
                                                (false, _) => 50,
                                                (true, 0) => 30,
                                                (true, _) => 70,
                                            };
                                            let class = format!("absolute grid -translate-x-1/2 -translate-y-1/2 cursor-pointer place-items-center rounded-ctl p-2 md:p-1.5 {side}");
                                            let shape = marker_shape(&e.category, big);
                                            let svg_class = if mine { format!("{size} overflow-visible stroke-accent [stroke-width:1.5]") } else { format!("{size} overflow-visible") };
                                            let at = (e.timestamp_ms.max(0) / 1000) as u32;
                                            view! {
                                                <button
                                                    type="button"
                                                    class=class
                                                    style=format!("left: {left:.2}%; top: {top}%")
                                                    aria-label=format!("{label}{}", if mine { ", you were involved" } else { "" })
                                                    aria-pressed=move || (selected.get() == Some(idx)).to_string()
                                                    tabindex=move || phone.get().then_some("-1")
                                                    data-event-category=category_key(&e.category)
                                                    data-event-idx=idx.to_string()
                                                    data-inferred=inferred.then_some("true")
                                                    on:click=move |_| {
                                                        selected.update(|s| *s = if *s == Some(idx) { None } else { Some(idx) });
                                                        playhead.set(at);
                                                    }
                                                >
                                                    <svg viewBox="0 0 16 16" class=svg_class aria-hidden="true">{shape}</svg>
                                                </button>
                                            }
                                        }).collect_view()}
                                    </div>
                                }
                            }}
                        </div>
                    }
                }).collect_view()}
                // Phones only: the shown events nearest the playhead as 44 px
                // targets (same filter as Previous / Next, same handler as
                // the track markers). From `md` up nothing is added.
                // Keyed, so the pressed button survives the re-centring and
                // keeps keyboard focus.
                <div
                    role="group"
                    aria-label="Events near the playhead"
                    data-near-row
                    class=move || if near.with(|n| n.is_empty()) { "hidden" } else { "flex h-14 items-center gap-2 md:hidden" }
                >
                    <For each=move || near.get() key=|(idx, _)| *idx let:item>
                        {
                            let (idx, ts) = item;
                            let e = events.with_value(|evs| evs[idx].clone());
                            let label = participants.with_value(|parts| event_tooltip(&e, parts));
                            let (big, side, mine, inferred) = marker_look(&e, user_pid);
                            let button_class = if inferred {
                                "flex size-11 shrink-0 cursor-pointer flex-col items-center justify-center gap-0.5 rounded-ctl border border-dashed border-outline bg-transparent hover:bg-ink-3 aria-pressed:border-secondary aria-pressed:bg-ink-3"
                            } else {
                                "flex size-11 shrink-0 cursor-pointer flex-col items-center justify-center gap-0.5 rounded-ctl border border-outline bg-transparent hover:bg-ink-3 aria-pressed:border-secondary aria-pressed:bg-ink-3"
                            };
                            let svg_class = if mine { "size-4 overflow-visible stroke-accent [stroke-width:1.5]" } else { "size-4 overflow-visible" };
                            let at = (ts.max(0) / 1000) as u32;
                            view! {
                                <button
                                    type="button"
                                    class=button_class
                                    aria-label=format!("{label}{}", if mine { ", you were involved" } else { "" })
                                    aria-pressed=move || (selected.get() == Some(idx)).to_string()
                                    data-event-idx=idx.to_string()
                                    data-inferred=inferred.then_some("true")
                                    on:click=move |_| {
                                        selected.update(|s| *s = if *s == Some(idx) { None } else { Some(idx) });
                                        playhead.set(at);
                                    }
                                >
                                    <svg viewBox="0 0 16 16" class=format!("{svg_class} {side}") aria-hidden="true">{marker_shape(&e.category, big)}</svg>
                                    <span class="figures text-caption leading-none text-secondary" aria-hidden="true">{format_duration(at as i32)}</span>
                                </button>
                            }
                        }
                    </For>
                </div>
                <TimelineScrub label="Playhead over the timeline" duration=duration_secs value=playhead moments=moments />
                <p class="text-label text-secondary" aria-live="polite" data-near-playhead>
                    {move || {
                        let at = playhead.get() as i64 * 1000;
                        let parts = participants.get_value();
                        let near: Vec<String> = events.with_value(|evs| {
                            evs.iter()
                                .filter(|e| shown[cat_index(&e.category)].get() && (e.timestamp_ms - at).abs() <= 30_000)
                                .map(|e| event_tooltip(e, &parts))
                                .collect()
                        });
                        if near.is_empty() {
                            format!("Nothing shown within 30 seconds of {}.", format_duration((at / 1000) as i32))
                        } else {
                            format!("Near {}: {}", format_duration((at / 1000) as i32), near.join("; "))
                        }
                    }}
                </p>
            </div>
            <div class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2">
                <Button size=ButtonSize::Touch on_click=Callback::new(move |_| step(false))>"Previous event"</Button>
                <Button size=ButtonSize::Touch on_click=Callback::new(move |_| step(true))>"Next event"</Button>
                <ul class="flex flex-wrap gap-x-4 gap-y-1 text-caption text-muted" aria-label="Timeline legend">
                    <li class="inline-flex items-center gap-1.5"><SideMarker side=DraftSide::Blue text=SideText::Short /></li>
                    <li class="inline-flex items-center gap-1.5"><SideMarker side=DraftSide::Red text=SideText::Short /></li>
                    <li>"Chalk outline: you were involved"</li>
                    <li>"Chalk line: the playhead"</li>
                    {has_purchase_data.then(|| view! { <li>"Dashed outline: inferred"</li> })}
                </ul>
            </div>
            <p class="mt-2 text-caption text-muted">"Map view comes with the Rift Board."</p>
            {move || selected.get().and_then(|idx| events.get_value().get(idx).cloned()).map(|e| {
                let parts = participants.get_value();
                let text = event_tooltip(&e, &parts);
                let names: Vec<String> = e.involved_participants.iter()
                    .filter_map(|id| parts.iter().find(|p| p.participant_id == *id))
                    .map(|p| shown_name(p).to_string())
                    .collect();
                let tag_hint = match e.event_type.as_str() {
                    "ELITE_MONSTER_KILL" | "BUILDING_KILL" => "Objective+Control",
                    "CHAMPION_KILL" => "Teamfighting",
                    _ => "",
                };
                let href = format!(
                    "/personal-learnings/new?champion={}&opponent={}&match_id={}&result={}&event_ts={}&event_name={}&tag_hint={}",
                    user_champion, opponent_champion, match_id, if user_win { "win" } else { "loss" },
                    e.timestamp_ms, text.replace(' ', "+"), tag_hint
                );
                view! {
                    <div class="mt-4 border-t border-rule pt-3" aria-live="polite" data-timeline-detail>
                        <p class="text-body text-primary">{text}</p>
                        {(!names.is_empty()).then(|| view! { <p class="mt-1 text-label text-muted">{format!("Involved: {}", names.join(", "))}</p> })}
                        <div class="mt-2"><Button size=ButtonSize::Sm href=href>"Write a learning about this moment"</Button></div>
                    </div>
                }
            })}
        </section>
    }
}

// ---------------------------------------------------------------------------
// Performance
// ---------------------------------------------------------------------------

fn performance_verdict(user_val: f32, avg: f32) -> &'static str {
    if avg == 0.0 {
        return "Average";
    }
    if user_val > avg * 1.1 {
        "Above average"
    } else if user_val < avg * 0.9 {
        "Below average"
    } else {
        "Average"
    }
}

fn normalize_pct(user_val: f32, avg: f32) -> f32 {
    let max = (user_val).max(avg * 2.0).max(1.0);
    (user_val / max * 100.0).clamp(0.0, 100.0)
}

fn avg_marker_pct(user_val: f32, avg: f32) -> f32 {
    let max = (user_val).max(avg * 2.0).max(1.0);
    (avg / max * 100.0).clamp(0.0, 100.0)
}

#[component]
fn PerformanceBar(
    label: &'static str,
    user_val: f32,
    avg: f32,
    display_val: String,
    against: &'static str,
) -> impl IntoView {
    let fill = normalize_pct(user_val, avg);
    let marker = avg_marker_pct(user_val, avg);
    let verdict = performance_verdict(user_val, avg);
    let verdict_class = match verdict {
        "Above average" => "text-label text-success",
        _ => "text-label text-muted",
    };
    view! {
        <div class="grid grid-cols-[8rem_minmax(0,1fr)_4rem] items-center gap-3 py-1.5 sm:grid-cols-[9rem_minmax(0,1fr)_4rem_8rem]">
            <span class="text-label text-secondary">{label}</span>
            <span class="relative h-3 border border-rule bg-ink-2" role="img" aria-label=format!("{label}: {display_val}, {verdict} against {against}")>
                <span class="block h-full bg-secondary" style=format!("width: {fill:.1}%")></span>
                <span class="absolute top-[-3px] h-[calc(100%+6px)] w-0.5 bg-primary" style=format!("left: {marker:.1}%") aria-hidden="true"></span>
            </span>
            <span class="figures text-right text-label font-semibold text-primary">{display_val.clone()}</span>
            <span class=format!("hidden sm:inline {verdict_class}")>{verdict}</span>
        </div>
    }
}

#[component]
fn PerformanceSection(perf: PerformanceStats) -> impl IntoView {
    let has_lane = perf.lane_opponent_damage.is_some();
    let mode = RwSignal::new("game".to_string());
    let perf = StoredValue::new(perf);
    view! {
        <section aria-labelledby="perf-h" data-performance>
            <SectionHeader
                title="Your performance"
                id="perf-h"
                actions=move || has_lane.then(|| view! {
                    <SegmentedControl id="perf-compare" label="Compare with" options=vec![Segment::new("game", "Game average"), Segment::new("lane", "Lane opponent")] value=mode size=SegmentSize::Sm />
                })
            />
            {(!has_lane).then(|| view! { <p class="mb-3 text-caption text-muted">"Compared with the game average; this game has no lane data for a lane comparison."</p> })}
            {move || perf.with_value(|p| {
                let lane = mode.get() == "lane" && has_lane;
                let against = if lane { "your lane opponent" } else { "the game average" };
                let vision_avg = if lane { p.lane_opponent_vision.unwrap_or(0) as f32 } else { p.vision_score_avg };
                let cs_avg = if lane { p.lane_opponent_cs_per_min.unwrap_or(0.0) } else { p.cs_per_min_avg };
                let gold_avg = if lane { p.lane_opponent_gold.unwrap_or(0) as f32 } else { p.gold_earned_avg };
                view! {
                    <div>
                        <PerformanceBar label="Damage share" user_val=p.damage_share_pct avg=10.0 display_val=format!("{:.1}%", p.damage_share_pct) against="an even share" />
                        <PerformanceBar label="Vision score" user_val=p.vision_score as f32 avg=vision_avg display_val=p.vision_score.to_string() against=against />
                        <PerformanceBar label="CS per minute" user_val=p.cs_per_min avg=cs_avg display_val=format!("{:.1}", p.cs_per_min) against=against />
                        <PerformanceBar label="Gold earned" user_val=p.gold_earned as f32 avg=gold_avg display_val=format_gold(p.gold_earned) against=against />
                    </div>
                }
            })}
            <p class="mt-2 text-caption text-muted">"The bar is your value; the thin line marks the comparison."</p>
        </section>
    }
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

#[component]
pub fn MatchDetailPage() -> impl IntoView {
    use leptos_router::hooks::use_params_map;

    let auth_user = Resource::new(|| (), |_| crate::pages::profile::get_current_user());
    Effect::new(move || {
        if let Some(Ok(None)) = auth_user.get() {
            crate::pages::navigate::redirect_to_login();
        }
    });
    let params = use_params_map();
    let match_id = move || params.read().get("id").unwrap_or_default();
    let detail = Resource::new(match_id, fetch_match_detail);
    // M159: "Write a review" (M165 rename) only for a game the viewer's team played
    // (checked on the server); created before the Suspense (rule 58).
    let team_review = Resource::new(match_id, crate::pages::post_game::team_review_state);

    view! {
        <PageShell attr:data-feedback-label="Match detail">
            <Suspense fallback=|| view! {
                <SkeletonGroup label="Loading the match">
                    <Skeleton width="w-64 max-w-full" size="h-10" />
                    <Skeleton shape=SkeletonShape::Block size="h-80" />
                    <Skeleton shape=SkeletonShape::Block size="h-80" />
                </SkeletonGroup>
            }>
                {move || detail.get().map(|r| match r {
                    Err(e) => view! {
                        <PageHeader title="Match" eyebrow="Match detail" />
                        <Callout
                            tone=CalloutTone::Warning
                            title="This match could not be loaded"
                            action=move || view! { <Button size=ButtonSize::Sm on_click=Callback::new(move |_| detail.refetch())>"Try again"</Button> }
                        >
                            {crate::models::utils::error_text(&e)}
                        </Callout>
                    }.into_any(),
                    Ok(d) => view! { <MatchBody d=d team_review=team_review /> }.into_any(),
                })}
            </Suspense>
        </PageShell>
    }
}

#[component]
fn MatchBody(
    d: MatchDetail,
    team_review: Resource<Result<Option<bool>, ServerFnError>>,
) -> impl IntoView {
    let user = d
        .participants
        .iter()
        .find(|p| p.participant_id == d.user_participant_id)
        .cloned();
    let user_champion = user
        .as_ref()
        .map(|p| p.champion_name.clone())
        .unwrap_or_default();
    let user_position = user
        .as_ref()
        .map(|p| p.team_position.clone())
        .unwrap_or_default();
    let user_team = user.as_ref().map(|p| p.team_id).unwrap_or(100);
    let user_win = user.as_ref().map(|p| p.win).unwrap_or(false);
    let opponent_team = if user_team == 100 { 200 } else { 100 };
    let opponent_champion = if user_position.is_empty() {
        String::new()
    } else {
        d.participants
            .iter()
            .find(|p| p.team_id == opponent_team && p.team_position == user_position)
            .map(|p| p.champion_name.clone())
            .unwrap_or_default()
    };
    let blue: Vec<MatchParticipant> = d
        .participants
        .iter()
        .filter(|p| p.team_id == 100)
        .cloned()
        .collect();
    let red: Vec<MatchParticipant> = d
        .participants
        .iter()
        .filter(|p| p.team_id == 200)
        .cloned()
        .collect();
    let blue_win = blue.first().map(|p| p.win).unwrap_or(false);
    let red_win = red.first().map(|p| p.win).unwrap_or(false);
    let kda = user
        .as_ref()
        .map(|p| kda_text(p.kills, p.deaths, p.assists))
        .unwrap_or_default();
    let hover_row = RwSignal::new(None::<usize>);
    let pinned_row = RwSignal::new(None::<usize>);
    let learning_href = format!(
        "/personal-learnings/new?champion={}&opponent={}&match_id={}&result={}",
        user_champion,
        opponent_champion,
        d.match_id,
        if user_win { "win" } else { "loss" }
    );
    let title = if user_champion.is_empty() {
        "Match".to_string()
    } else {
        user_champion.clone()
    };
    let mode = d.game_mode.clone();
    let dur = format_duration(d.game_duration);
    let mid = d.match_id.clone();
    let review_mid = d.match_id.clone();
    let has_user = user.is_some();
    view! {
        <PageHeader
            title=title
            eyebrow="Match detail"
            meta=move || view! {
                {has_user.then(|| view! { <ResultGlyph result=GameResult::from_win(user_win) word=true /> })}
                {(!kda.is_empty()).then(|| view! { <span class="figures whitespace-nowrap">{kda.clone()}</span> })}
                <span>{format!("{mode} \u{00b7} {dur}")}</span>
                <span class="figures text-muted">{mid.clone()}</span>
            }
            actions=move || view! {
                {team_review.get().and_then(|r| r.ok()).flatten().map(|reviewed| view! {
                    <Button variant=ButtonVariant::Secondary size=ButtonSize::Touch href=format!("/post-game?riot_match_id={}", review_mid.clone()) attr:data-testid="review-as-team">
                        {if reviewed { "Open the review" } else { "Write a review" }}
                    </Button>
                })}
                {has_user.then(|| view! {
                    <Button variant=ButtonVariant::Primary href=learning_href.clone()>"Write a learning"</Button>
                })}
            }
        />
        <div class="flex flex-col gap-12">
            // Blue above red at full width: both tables have the same columns,
            // the same five rows in role order and the same box (M141).
            <div class="flex flex-col gap-8" on:mouseleave=move |_| hover_row.set(None)>
                <TeamScoreboard side=DraftSide::Blue team_win=blue_win participants=blue user_participant_id=d.user_participant_id hover_row=hover_row pinned_row=pinned_row />
                <TeamScoreboard side=DraftSide::Red team_win=red_win participants=red user_participant_id=d.user_participant_id hover_row=hover_row pinned_row=pinned_row />
            </div>
            <Timeline d=d.clone() user_champion=user_champion.clone() opponent_champion=opponent_champion.clone() user_win=user_win />
            {has_user.then(|| view! { <PerformanceSection perf=d.performance.clone() /> })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_window_takes_the_events_nearest_the_playhead() {
        let order: Vec<(usize, i64)> = (0..10).map(|i| (i, i as i64 * 10_000)).collect();
        let idx = |v: Vec<(usize, i64)>| v.into_iter().map(|(i, _)| i).collect::<Vec<_>>();
        // At the start: the first five.
        assert_eq!(idx(near_window(&order, 0, None, 5)), vec![0, 1, 2, 3, 4]);
        // At the end: the last five, in time order.
        assert_eq!(
            idx(near_window(&order, 200_000, None, 5)),
            vec![5, 6, 7, 8, 9]
        );
        // In the middle: centred on the playhead.
        assert_eq!(
            idx(near_window(&order, 50_000, None, 5)),
            vec![3, 4, 5, 6, 7]
        );
        // Fewer events than the row: all of them.
        assert_eq!(idx(near_window(&order[..3], 0, None, 5)), vec![0, 1, 2]);
        assert!(near_window(&[], 0, None, 5).is_empty());
        // Many events in one second: the selected one stays in the row.
        let same: Vec<(usize, i64)> = (0..8).map(|i| (i, 60_000)).collect();
        assert!(idx(near_window(&same, 60_000, Some(7), 5)).contains(&7));
        assert_eq!(near_window(&same, 60_000, Some(7), 5).len(), 5);
    }

    #[test]
    fn verdicts_and_bars() {
        assert_eq!(performance_verdict(12.0, 10.0), "Above average");
        assert_eq!(performance_verdict(8.0, 10.0), "Below average");
        assert_eq!(performance_verdict(10.0, 0.0), "Average");
        assert!((normalize_pct(10.0, 10.0) - 50.0).abs() < 0.01);
        assert_eq!(timeline_pct(900_000, 1800), 50.0);
        assert_eq!(position_role("UTILITY"), Some(Role::Support));
    }

    fn part(id: i32, team: i32, pos: &str) -> MatchParticipant {
        MatchParticipant {
            participant_id: id,
            puuid: String::new(),
            summoner_name: format!("P{id}"),
            champion_name: "Ahri".into(),
            team_id: team,
            team_position: pos.into(),
            kills: 0,
            deaths: 0,
            assists: 0,
            cs: 0,
            vision_score: 0,
            damage: 0,
            gold_earned: 0,
            items: [0; 6],
            win: false,
        }
    }

    #[test]
    fn scoreboard_rows_are_in_role_order_and_padded() {
        let rows = scoreboard_rows(vec![
            part(5, 100, "UTILITY"),
            part(1, 100, "TOP"),
            part(3, 100, "MIDDLE"),
        ]);
        assert_eq!(rows.len(), 5);
        let ids: Vec<Option<i32>> = rows
            .iter()
            .map(|r| r.as_ref().map(|p| p.participant_id))
            .collect();
        assert_eq!(ids, vec![Some(1), Some(3), Some(5), None, None]);
    }

    #[test]
    fn kda_never_breaks() {
        let k = kda_text(12, 10, 24);
        assert_eq!(k, "12\u{a0}/\u{a0}10\u{a0}/\u{a0}24");
        assert!(!k.contains(' '));
    }

    #[test]
    fn crowded_markers_take_the_second_lane() {
        assert_eq!(assign_lanes(&[10.0, 10.5, 11.0, 30.0]), vec![0, 1, 0, 0]);
        assert_eq!(assign_lanes(&[]), Vec::<u8>::new());
    }

    #[test]
    fn recalls_are_drawn_only_from_purchases_and_say_inferred() {
        // A game imported before M149 has no purchases: no recall toggle,
        // and the rail says how to get them.
        let old = rails_for(false);
        assert!(old
            .iter()
            .all(|r| !r.kinds.contains(&EventCategory::Recall)));
        assert_eq!(old[2].caption, Some(NO_PURCHASES_CAPTION));
        assert!(NO_PURCHASES_CAPTION
            .contains("stored without item purchases, so recalls and positions are not drawn."));
        assert!(!NO_PURCHASES_CAPTION.contains("Re-import"));
        let new = rails_for(true);
        assert!(new[2].kinds.contains(&EventCategory::Recall));
        assert!(RECALL_CAPTION.contains(
            "Recalls are inferred from item purchases at the fountain; Riot reports no recall event."
        ));
        assert_eq!(category_word(&EventCategory::Recall), "Recall (inferred)");
        assert_eq!(category_key(&EventCategory::Recall), "Recall");
        // No rail ever draws purchases.
        assert!(old
            .iter()
            .chain(new.iter())
            .all(|r| !r.kinds.contains(&EventCategory::Purchase)));
        assert_eq!(objective_word(Some("BARON_NASHOR")), "Baron");
    }

    #[test]
    fn an_inferred_recall_says_so() {
        let mut e = TimelineEvent {
            timestamp_ms: 402_000,
            event_type: crate::models::match_data::RECALL_EVENT_TYPE.into(),
            category: EventCategory::Recall,
            team_id: Some(100),
            killer_participant_id: None,
            victim_participant_id: None,
            monster_type: None,
            monster_sub_type: None,
            building_type: None,
            is_first_blood: false,
            multi_kill_length: None,
            is_teamfight: false,
            involved_participants: vec![1],
            participant_id: Some(1),
            item_id: None,
            position: None,
        };
        let parts = vec![part(1, 100, "TOP")];
        assert_eq!(
            event_tooltip(&e, &parts),
            "Inferred recall, 6:42 - P1 back to base"
        );
        // Drawn dashed, on the track and in the phone row.
        assert!(marker_look(&e, 1).3);
        e.participant_id = None;
        assert!(event_tooltip(&e, &parts).starts_with("Inferred recall"));
    }
}
