//! My games: the personal layer's game page (it replaces the old solo
//! dashboard). Ranked standing, goals, the latest synced games with links to
//! the match detail, LP history and champion trends with date filters. All
//! from the user's own synced games. Opening the page syncs them when the
//! last sync is more than ten minutes old or did not finish (M311, `components::solo_sync`);
//! the button syncs now. Both go through the shared Riot budget and a
//! one-minute cooldown, and the page says so.

use leptos::prelude::*;
use leptos_router::components::A;

use crate::components::local_time::{LocalTime, TimeStyle};
use crate::components::solo_sync::{follow_sync, SoloSyncNotice, SyncSignal};
use crate::components::ui::{
    AvatarSize, Badge, BadgeTone, Button, ButtonSize, ButtonVariant, Callout, CalloutTone,
    ChampionAvatar, EmptySize, EmptyState, Field, GameResult, GlyphSize, InputKind, PageHeader,
    PageShell, ReadoutSize, ResultGlyph, Role, RoleLabel, SectionHeader, Segment, SegmentSize,
    SegmentedControl, Select, SelectOption, Skeleton, SkeletonGroup, SortDir, SortState,
    SortStatus, SortTh, StatReadout, Switch, Table, Td, TextField, Th, Toast, ToastContext, Tr,
};
use crate::models::match_data::{
    queue_label, ChampionTrend, CoreChampion, GoalProgress, GoalProgressPayload, PlayerMatchStats,
    RankedProfile, RankedSnapshot, SoloSyncState, SoloSyncStatus,
};
use crate::models::user::RankedInfo;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct MyGames {
    pub riot_id: Option<String>,
    pub has_puuid: bool,
    pub riot_configured: bool,
    pub ranked: Option<RankedInfo>,
    /// Ranked Flex is synced too (the player's setting).
    pub sync_flex: bool,
}

#[server]
pub async fn get_my_games() -> Result<MyGames, ServerFnError> {
    use crate::server::{authz, db};
    let ctx = authz::authed().await?;
    let ranked = db::get_latest_ranked_snapshot(&ctx.db, &ctx.user.id, "RANKED_SOLO_5x5")
        .await
        .map_err(authz::server_err)?;
    let sync_flex = db::solo_sync_flex(&ctx.db, &ctx.user.id)
        .await
        .map_err(authz::server_err)?;
    Ok(MyGames {
        riot_id: ctx.user.riot_summoner_name.clone(),
        has_puuid: ctx
            .user
            .riot_puuid
            .as_deref()
            .is_some_and(|p| !p.is_empty()),
        riot_configured: authz::riot().is_ok_and(|r| r.is_configured()),
        ranked,
        sync_flex,
    })
}

/// The user's last 20 games: ranked only, or every queue.
#[server]
pub async fn get_my_recent_games(all: bool) -> Result<Vec<PlayerMatchStats>, ServerFnError> {
    use crate::models::match_data::{QUEUE_FLEX, QUEUE_SOLO};
    use crate::server::{authz, db};
    let ctx = authz::authed().await?;
    let ranked = [QUEUE_SOLO, QUEUE_FLEX];
    let queues = (!all).then_some(ranked.as_slice());
    db::get_solo_matches(&ctx.db, &ctx.user.id, queues, 20)
        .await
        .map_err(authz::server_err)
}

/// Main role and core champions from the stored ranked games (M311).
#[server]
pub async fn get_my_ranked_profile() -> Result<RankedProfile, ServerFnError> {
    use crate::models::match_data::{ranked_profile, PROFILE_GAMES};
    use crate::server::{authz, data_dragon, db};
    let ctx = authz::authed().await?;
    let mut games = db::ranked_games(&ctx.db, &ctx.user.id, PROFILE_GAMES)
        .await
        .map_err(authz::server_err)?;
    // Riot's match data spells a few champions differently from the champion
    // list the pool uses; without the list the names stay as they are.
    if let Ok(champions) = data_dragon::champions().await {
        for g in &mut games {
            if let Some(id) = data_dragon::normalize_champion_name(&g.champion, &champions) {
                g.champion = id;
            }
        }
    }
    let pool: Vec<String> = db::get_champion_pool(&ctx.db, &ctx.user.id)
        .await
        .map_err(authz::server_err)?
        .into_iter()
        .map(|e| e.champion)
        .collect();
    Ok(ranked_profile(&games, &pool))
}

/// Sync Ranked Flex games too, from the next sync on.
#[server]
pub async fn set_my_flex_sync(on: bool) -> Result<(), ServerFnError> {
    use crate::server::{authz, db};
    let ctx = authz::authed().await?;
    db::set_solo_sync_flex(&ctx.db, &ctx.user.id, on)
        .await
        .map_err(authz::server_err)
}

/// Sync the user's games and ranked standing from Riot now (the button).
/// Checked against the shared budget, rate limited per IP, then a one-minute
/// cooldown it shares with the sync on visit. The games are fetched after
/// the answer; `get_solo_sync_status` says how far it is.
#[server]
pub async fn sync_my_games() -> Result<SoloSyncStatus, ServerFnError> {
    use crate::server::{authz, rate_limit::Bucket, riot, solo_sync};

    let ctx = authz::authed().await?;
    let player = solo_sync::player(&ctx.user)
        .ok_or_else(|| ServerFnError::new("Link your Riot account on your profile first."))?;
    let running = solo_sync::status(&ctx.user.id);
    if running.is_running() {
        return Ok(running);
    }
    authz::rate_limit(Bucket::Riot).await?;
    let client = authz::riot()?;
    client
        .ensure_headroom(riot::SYNC_RESERVE + 3)
        .map_err(authz::server_err)?;
    // After the budget check, so "Riot is busy" does not also start the cooldown.
    authz::user_cooldown("solo_sync", &ctx.user, solo_sync::COOLDOWN)?;
    solo_sync::start(&ctx.db.arc(), client, player, true)
        .await
        .map_err(authz::server_err)
}

/// The date filters of the LP history and champion trends.
pub const WINDOWS: [(&str, &str); 4] = [
    ("7d", "7 days"),
    ("30d", "30 days"),
    ("90d", "90 days"),
    ("all", "All"),
];

/// The cutoff (RFC 3339) for a window key; `None` is all time.
pub fn window_cutoff(window: &str, now: chrono::DateTime<chrono::Utc>) -> Option<String> {
    let days: i64 = match window {
        "7d" => 7,
        "30d" => 30,
        "90d" => 90,
        _ => return None,
    };
    Some((now - chrono::Duration::days(days)).to_rfc3339())
}

#[server]
pub async fn get_my_lp_history(window: String) -> Result<Vec<RankedSnapshot>, ServerFnError> {
    use crate::server::{authz, db};
    let ctx = authz::authed().await?;
    db::get_lp_history(
        &ctx.db,
        &ctx.user.id,
        window_cutoff(&window, chrono::Utc::now()),
    )
    .await
    .map_err(authz::server_err)
}

#[server]
pub async fn get_my_champion_trends(window: String) -> Result<Vec<ChampionTrend>, ServerFnError> {
    use crate::server::{authz, db};
    let ctx = authz::authed().await?;
    db::get_champion_trends(
        &ctx.db,
        &ctx.user.id,
        window_cutoff(&window, chrono::Utc::now()),
    )
    .await
    .map_err(authz::server_err)
}

#[server]
pub async fn get_my_goals() -> Result<GoalProgressPayload, ServerFnError> {
    use crate::server::{authz, db};
    let ctx = authz::authed().await?;
    db::compute_goal_progress(&ctx.db, &ctx.user.id)
        .await
        .map_err(authz::server_err)
}

const TIERS: [&str; 10] = [
    "IRON",
    "BRONZE",
    "SILVER",
    "GOLD",
    "PLATINUM",
    "EMERALD",
    "DIAMOND",
    "MASTER",
    "GRANDMASTER",
    "CHALLENGER",
];
const DIVISIONS: [&str; 4] = ["IV", "III", "II", "I"];

#[server]
pub async fn set_my_goal(goal_type: String, target_value: String) -> Result<(), ServerFnError> {
    use crate::server::{authz, db};
    let ctx = authz::authed().await?;
    let target = target_value.trim().to_string();
    match goal_type.as_str() {
        "cs_per_min" => {
            let v: f32 = target
                .parse()
                .map_err(|_| ServerFnError::new("CS per minute is a number, like 7.5."))?;
            if !(0.0..=15.0).contains(&v) {
                return Err(ServerFnError::new("CS per minute is between 0 and 15."));
            }
        }
        "deaths_per_game" => {
            let v: i32 = target
                .parse()
                .map_err(|_| ServerFnError::new("Deaths per game is a whole number."))?;
            if !(0..=20).contains(&v) {
                return Err(ServerFnError::new("Deaths per game is between 0 and 20."));
            }
        }
        "rank_target" => {
            let (tier, div) = target.split_once(':').unwrap_or((target.as_str(), ""));
            if !TIERS.contains(&tier) || !(div.is_empty() || DIVISIONS.contains(&div)) {
                return Err(ServerFnError::new("Choose a tier and a division."));
            }
        }
        _ => return Err(ServerFnError::new("Unknown goal")),
    }
    db::upsert_personal_goal(&ctx.db, &ctx.user.id, &goal_type, &target)
        .await
        .map_err(authz::server_err)
}

fn tier_word(t: &str) -> String {
    let mut c = t.to_lowercase();
    if let Some(f) = c.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    c
}

/// "Gold II", "Master".
pub fn rank_words(tier: &str, division: &str) -> String {
    if matches!(tier, "MASTER" | "GRANDMASTER" | "CHALLENGER") || division.is_empty() {
        tier_word(tier)
    } else {
        format!("{} {division}", tier_word(tier))
    }
}

#[component]
pub fn MyGamesPage() -> impl IntoView {
    let toast = use_context::<ToastContext>().expect("ToastProvider");
    let auth_user = Resource::new(|| (), |_| crate::pages::profile::get_current_user());
    Effect::new(move || {
        if let Some(Ok(None)) = auth_user.get() {
            crate::pages::navigate::redirect_to_login();
        }
    });
    let data = Resource::new(|| (), |_| get_my_games());
    // Every resource is created here, before any Suspense, so the server and
    // the browser register them in the same order.
    let lp_window = RwSignal::new("30d".to_string());
    let trends_window = RwSignal::new("30d".to_string());
    let all_queues = RwSignal::new(false);
    let res = MyResources {
        lp_window,
        history: Resource::new(move || lp_window.get(), get_my_lp_history),
        trends_window,
        trends: Resource::new(move || trends_window.get(), get_my_champion_trends),
        goals: Resource::new(|| (), |_| get_my_goals()),
        all_queues,
        recent: Resource::new(move || all_queues.get(), get_my_recent_games),
        profile: Resource::new(|| (), |_| get_my_ranked_profile()),
    };
    let sync_state: SyncSignal = RwSignal::new(None);
    let refresh = Callback::new(move |_| {
        data.refetch();
        res.recent.refetch();
        res.profile.refetch();
        res.history.refetch();
        res.trends.refetch();
        res.goals.refetch();
    });
    let asking = RwSignal::new(false);
    let syncing =
        Signal::derive(move || asking.get() || sync_state.get().is_some_and(|s| s.is_running()));
    let sync = Callback::new(move |_| {
        asking.set(true);
        leptos::task::spawn_local(async move {
            match sync_my_games().await {
                Ok(status) => {
                    if status.state == SoloSyncState::Done {
                        toast.push.run(Toast::success(
                            "No new games. Your ranked standing is up to date.",
                        ));
                        refresh.run(());
                    }
                    follow_sync(sync_state, status, refresh);
                }
                Err(e) => toast
                    .push
                    .run(Toast::error(crate::models::utils::error_text(&e))),
            }
            asking.set(false);
        });
    });

    view! {
        <PageShell attr:data-feedback-label="My games">
            <PageHeader
                title="My games"
                eyebrow="You"
                meta=move || view! {
                    <Suspense fallback=|| ()>
                        {move || data.get().and_then(|r| r.ok()).map(|d| match d.riot_id {
                            Some(id) => view! { <span>{format!("Riot account {id}")}</span> }.into_any(),
                            None => view! { <span>"No Riot account linked"</span> }.into_any(),
                        })}
                    </Suspense>
                }
                actions=move || view! {
                    // Disabled until there is something to sync with (read in a Suspense).
                    <Suspense fallback=|| ()>
                        {move || data.get().map(|r| {
                            let ready = r.map(|d| d.has_puuid && d.riot_configured).unwrap_or(false);
                            view! { <Button variant=ButtonVariant::Primary on_click=sync loading=syncing disabled=!ready attr:data-testid="sync-my-games">"Sync my games"</Button> }
                        })}
                    </Suspense>
                }
            />
            <p class="-mt-3 mb-6 max-w-prose text-caption text-muted">
                "Your ranked games are synced when you open this page, every ten minutes at most, or sooner when the last sync did not finish: every game since then, and your last 100 the first time. Sync my games does it now and adds your latest games from other queues. The server shares one request budget, so a sync can pause when Riot is busy; it goes on at your next visit."
            </p>
            <SoloSyncNotice signal=sync_state on_done=refresh />
            <Suspense fallback=|| view! { <SkeletonGroup label="Loading your games"><Skeleton lines=6 /></SkeletonGroup> }>
                {move || data.get().map(|r| match r {
                    Err(_) => view! { <Callout tone=CalloutTone::Danger>"Your games did not load. Reload the page in a moment."</Callout> }.into_any(),
                    Ok(d) => view! { <MyGamesBody data=d res=res /> }.into_any(),
                })}
            </Suspense>
        </PageShell>
    }
}

/// The page's resources (see `MyGamesPage`).
#[derive(Clone, Copy)]
struct MyResources {
    lp_window: RwSignal<String>,
    history: Resource<Result<Vec<RankedSnapshot>, ServerFnError>>,
    trends_window: RwSignal<String>,
    trends: Resource<Result<Vec<ChampionTrend>, ServerFnError>>,
    goals: Resource<Result<GoalProgressPayload, ServerFnError>>,
    /// Show every queue in the recent games, not only ranked.
    all_queues: RwSignal<bool>,
    recent: Resource<Result<Vec<PlayerMatchStats>, ServerFnError>>,
    profile: Resource<Result<RankedProfile, ServerFnError>>,
}

#[component]
fn MyGamesBody(data: MyGames, res: MyResources) -> impl IntoView {
    let notice = if !data.riot_configured {
        Some(view! { <Callout tone=CalloutTone::Info title="Riot features are off">"This server has no Riot API key, so games cannot be synced. Games stored earlier still show."</Callout> }.into_any())
    } else if !data.has_puuid {
        Some(view! {
            <Callout tone=CalloutTone::Info title="No Riot account linked" action=move || view! { <Button size=ButtonSize::Sm href="/profile">"Link it on your profile"</Button> }>
                "Link your Riot account to sync your games, ranked standing and LP."
            </Callout>
        }.into_any())
    } else {
        None
    };
    view! {
        {notice.map(|n| view! { <div class="mb-8">{n}</div> })}
        <div class="grid gap-x-12 gap-y-12 lg:grid-cols-[minmax(0,1fr)_22rem]">
            <div class="flex min-w-0 flex-col gap-12">
                <RecentGames show_all=res.all_queues recent=res.recent />
                <LpHistory window=res.lp_window history=res.history />
                <ChampionTrends window=res.trends_window trends=res.trends />
            </div>
            <div class="flex min-w-0 flex-col gap-12">
                <Standing ranked=data.ranked.clone() />
                <Profile profile=res.profile />
                <Goals goals=res.goals />
                <SyncSettings flex=data.sync_flex />
            </div>
        </div>
    }
}

#[component]
fn Standing(ranked: Option<RankedInfo>) -> impl IntoView {
    view! {
        <section aria-labelledby="standing-h" data-standing>
            <SectionHeader title="Ranked standing" id="standing-h" meta="Solo/Duo" />
            {match ranked {
                None => view! { <p class="text-body text-secondary">"Your ranked standing appears after a sync, once you have played ranked Solo/Duo this season."</p> }.into_any(),
                Some(r) => {
                    let games = r.wins + r.losses;
                    let rate = if games > 0 { format!("{:.0}", r.wins as f32 * 100.0 / games as f32) } else { "0".into() };
                    view! {
                        <div class="grid grid-cols-2 gap-x-6 gap-y-5">
                            <StatReadout label="Rank" value=rank_words(&r.tier, &r.division) size=ReadoutSize::Md />
                            <StatReadout label="League points" value=r.lp.to_string() unit="LP" size=ReadoutSize::Md />
                            <StatReadout label="Record" value=format!("{}W {}L", r.wins, r.losses) size=ReadoutSize::Sm />
                            <StatReadout label="Win rate" value=rate unit="%" size=ReadoutSize::Sm />
                        </div>
                    }.into_any()
                }
            }}
        </section>
    }
}

/// "Mid, 34 of 50 games".
fn main_role_text(p: &RankedProfile) -> Option<String> {
    let (position, n) = p.main_role.as_ref()?;
    let role = Role::parse(position)?;
    Some(format!("{}, {n} of {} games", role.label(), p.placed_games))
}

/// Main role and core pool, worked out from the last ranked games (M311),
/// with the offer to add a core champion to the champion pool. Adding is
/// always the player's own click.
#[component]
fn Profile(profile: Resource<Result<RankedProfile, ServerFnError>>) -> impl IntoView {
    let toast = use_context::<ToastContext>().expect("ToastProvider");
    let add = Callback::new(move |(champion, role): (String, &'static str)| {
        leptos::task::spawn_local(async move {
            match crate::pages::champion_pool::add_to_pool(champion.clone(), role.to_string()).await
            {
                Ok(()) => {
                    toast.push.run(Toast::success(format!(
                        "{champion} added to your champion pool"
                    )));
                    profile.refetch();
                }
                Err(e) => toast
                    .push
                    .run(Toast::error(crate::models::utils::error_text(&e))),
            }
        });
    });
    let row = move |c: CoreChampion| {
        let role = c.position.as_deref().and_then(Role::parse);
        let name = c.champion.clone();
        let games = if c.games == 1 {
            "1 game".to_string()
        } else {
            format!("{} games", c.games)
        };
        let offer = match (c.in_pool, role) {
            (true, _) => {
                view! { <span class="text-caption text-muted">"In your pool"</span> }.into_any()
            }
            // Without a known position there is no role to add it to.
            (false, None) => ().into_any(),
            (false, Some(role)) => {
                let champion = name.clone();
                view! {
                    <Button
                        size=ButtonSize::Touch
                        on_click=Callback::new(move |_| add.run((champion.clone(), role.key())))
                        attr:data-testid="add-core-champion"
                        aria_label=format!("Add {name} to your champion pool as {}", role.label())
                    >
                        "Add to pool"
                    </Button>
                }
                .into_any()
            }
        };
        view! {
            <li class="flex min-h-11 items-center gap-2 border-t border-rule py-1.5 last:border-b" data-core-champion=c.champion.clone()>
                <ChampionAvatar name=c.champion.clone() size=AvatarSize::Xs decorative=true />
                <span class="min-w-0 flex-1">
                    <span class="block truncate text-body text-primary">{c.champion.clone()}</span>
                    <span class="flex items-center gap-2 text-caption text-muted">
                        {role.map(|role| view! { <RoleLabel role=role /> })}
                        {games}
                    </span>
                </span>
                {offer}
            </li>
        }
    };
    view! {
        <section aria-labelledby="profile-h" data-ranked-profile>
            <SectionHeader title="Role and core pool" id="profile-h" meta="Your last 50 ranked games" />
            <Suspense fallback=|| view! { <SkeletonGroup label="Loading your role and core pool"><Skeleton lines=3 /></SkeletonGroup> }>
                {move || profile.get().map(|r| {
                    let p = r.unwrap_or_default();
                    if p.games == 0 {
                        return view! { <p class="text-body text-secondary">"Your main role and the champions you play most appear here once ranked games are synced."</p> }.into_any();
                    }
                    let main = main_role_text(&p).unwrap_or_else(|| "Not known yet: the stored games carry no position.".to_string());
                    view! {
                        <dl class="mb-4">
                            <dt class="text-caption text-muted">"Main role"</dt>
                            <dd class="text-body text-primary" data-testid="main-role">{main}</dd>
                        </dl>
                        <h3 class="text-caption text-muted">"Core pool: the champions behind 80% of those games, five at most"</h3>
                        <ul class="mt-2">{p.core.into_iter().map(row).collect_view()}</ul>
                    }.into_any()
                })}
            </Suspense>
        </section>
    }
}

/// What the sync fetches besides Ranked Solo/Duo.
#[component]
fn SyncSettings(flex: bool) -> impl IntoView {
    let toast = use_context::<ToastContext>().expect("ToastProvider");
    let checked = RwSignal::new(flex);
    let on_change = Callback::new(move |on: bool| {
        leptos::task::spawn_local(async move {
            match set_my_flex_sync(on).await {
                Ok(()) => toast.push.run(Toast::success(if on {
                    "Flex games join the next sync"
                } else {
                    "Flex games are no longer synced"
                })),
                Err(e) => {
                    checked.set(!on);
                    toast
                        .push
                        .run(Toast::error(crate::models::utils::error_text(&e)));
                }
            }
        });
    });
    view! {
        <section aria-labelledby="sync-h" data-sync-settings>
            <SectionHeader title="Sync" id="sync-h" />
            <Switch label="Sync Ranked Flex games too" checked=checked on_change=on_change />
            <p class="mt-2 text-caption text-muted">"Ranked Solo/Duo games are always synced. Turning this off keeps the Flex games stored so far."</p>
        </section>
    }
}

/// Sort keys of the recent games table.
const RECENT_SORT: &[(&str, &str)] = &[
    ("result", "Result"),
    ("champion", "Champion"),
    ("queue", "Queue"),
    ("kda", "K / D / A"),
    ("cs", "CS"),
    ("damage", "Damage"),
];

/// (K + A) / max(D, 1): the order of a K/D/A column.
fn kda_ratio(kills: i32, deaths: i32, assists: i32) -> f32 {
    (kills + assists) as f32 / deaths.max(1) as f32
}

/// Recent games in the table's order; unsorted is the incoming order,
/// newest first.
fn sort_recent(rows: &mut [PlayerMatchStats], sort: SortState) {
    let Some(key) = sort.key else { return };
    crate::components::ui::sort_rows(rows, sort.dir, |a, b| match key {
        "result" => a.win.cmp(&b.win),
        "champion" => a.champion.to_lowercase().cmp(&b.champion.to_lowercase()),
        "queue" => queue_label(a.queue_id).cmp(queue_label(b.queue_id)),
        "kda" => kda_ratio(a.kills, a.deaths, a.assists)
            .total_cmp(&kda_ratio(b.kills, b.deaths, b.assists)),
        "cs" => a.cs.cmp(&b.cs),
        "damage" => a.damage.cmp(&b.damage),
        _ => std::cmp::Ordering::Equal,
    });
}

#[component]
fn RecentGames(
    show_all: RwSignal<bool>,
    recent: Resource<Result<Vec<PlayerMatchStats>, ServerFnError>>,
) -> impl IntoView {
    let sort = RwSignal::new(SortState::none());
    view! {
        <section aria-labelledby="recent-h" data-my-recent>
            <SectionHeader
                title="Recent games"
                id="recent-h"
                meta="Your last 20 synced games, newest first"
                actions=move || view! {
                    {move || sort.get().key.is_some().then(|| view! {
                        <Button size=ButtonSize::Sm variant=ButtonVariant::Quiet on_click=Callback::new(move |_| sort.set(SortState::none()))>"Newest first"</Button>
                    })}
                }
            />
            <div class="mb-3" data-testid="show-all-queues">
                <Switch label="Show games from every queue" checked=show_all />
            </div>
            <SortStatus sort=sort labels=RECENT_SORT />
            <Suspense fallback=|| view! { <SkeletonGroup label="Loading your recent games"><Skeleton lines=6 /></SkeletonGroup> }>
                {move || recent.get().map(|r| match r {
                    Err(_) => view! { <Callout tone=CalloutTone::Danger>"Your games did not load. Reload the page in a moment."</Callout> }.into_any(),
                    Ok(list) if list.is_empty() => {
                        let message = if show_all.get_untracked() {
                            "No games synced yet. Once your Riot account is linked, your games appear here, each with its full scoreboard."
                        } else {
                            "No ranked games synced yet. Once your Riot account is linked, they appear here, each with its full scoreboard. Games from other queues show with the switch above."
                        };
                        view! { <EmptyState size=EmptySize::Compact message=message /> }.into_any()
                    }
                    Ok(list) => view! { <RecentTable rows=list sort=sort /> }.into_any(),
                })}
            </Suspense>
        </section>
    }
}

#[component]
fn RecentTable(rows: Vec<PlayerMatchStats>, sort: RwSignal<SortState>) -> impl IntoView {
    let rows = StoredValue::new(rows);
    view! {
        <Table caption="Your recent games" caption_hidden=true>
            <thead>
                <tr>
                    <SortTh label="Result" key="result" sort=sort />
                    <SortTh label="Champion" key="champion" sort=sort />
                    <SortTh label="Queue" key="queue" sort=sort class="hidden sm:table-cell" />
                    <SortTh label="K / D / A" key="kda" sort=sort numeric=true />
                    // Phones drop CS and damage so the table fits without a
                    // hidden right edge (M141); the match page has them. The
                    // queue moves under the champion there (M311).
                    <SortTh label="CS" key="cs" sort=sort numeric=true class="hidden md:table-cell" />
                    <SortTh label="Damage" key="damage" sort=sort numeric=true class="hidden md:table-cell" />
                    <Th>"Game"</Th>
                </tr>
            </thead>
            <tbody>
                {move || {
                    let mut list = rows.get_value();
                    sort_recent(&mut list, sort.get());
                    list.into_iter().map(|m| {
                        let href = format!("/match/{}", m.match_id);
                        let queue = queue_label(m.queue_id);
                        view! {
                            <Tr>
                                <Td><ResultGlyph result=GameResult::from_win(m.win) size=GlyphSize::Sm /></Td>
                                <Td>
                                    <span class="flex items-center gap-2">
                                        <ChampionAvatar name=m.champion.clone() size=AvatarSize::Xs decorative=true />
                                        <span class="min-w-0">
                                            {m.champion.clone()}
                                            <span class="block text-caption text-muted sm:hidden">{queue}</span>
                                        </span>
                                    </span>
                                </Td>
                                <Td class="hidden sm:table-cell"><span data-queue>{queue}</span></Td>
                                <Td numeric=true>{crate::pages::match_detail::kda_text(m.kills, m.deaths, m.assists)}</Td>
                                <Td numeric=true class="hidden md:table-cell">{m.cs}</Td>
                                <Td numeric=true class="hidden md:table-cell">{format!("{:.1}k", m.damage as f32 / 1000.0)}</Td>
                                <Td><A href=href attr:class="text-primary underline decoration-outline underline-offset-4 hover:decoration-accent">"Details"</A></Td>
                            </Tr>
                        }
                    }).collect_view()
                }}
            </tbody>
        </Table>
    }
}

/// Points for the LP chart in a 600 x 160 box (x by time, y by rank score).
pub fn lp_points(snaps: &[RankedSnapshot]) -> Vec<(f32, f32)> {
    let times: Vec<i64> = snaps
        .iter()
        .map(|s| {
            crate::components::local_time::parse_utc(&s.snapshotted_at)
                .map(|t| t.timestamp())
                .unwrap_or(0)
        })
        .collect();
    let (t0, t1) = (
        times.iter().copied().min().unwrap_or(0),
        times.iter().copied().max().unwrap_or(0),
    );
    let (s0, s1) = (
        snaps.iter().map(|s| s.rank_score).min().unwrap_or(0),
        snaps.iter().map(|s| s.rank_score).max().unwrap_or(0),
    );
    let span_t = (t1 - t0).max(1) as f32;
    let span_s = (s1 - s0).max(1) as f32;
    snaps
        .iter()
        .zip(times)
        .map(|(s, t)| {
            let x = if t1 == t0 {
                300.0
            } else {
                (t - t0) as f32 / span_t * 600.0
            };
            let y = if s1 == s0 {
                80.0
            } else {
                150.0 - (s.rank_score - s0) as f32 / span_s * 140.0
            };
            (x, y)
        })
        .collect()
}

/// The LP history's source line (M141, report ux89riwg): where the points
/// come from and what is not drawn.
pub fn lp_source_text(points: usize) -> String {
    let n = match points {
        1 => "1 point".to_string(),
        n => format!("{n} points"),
    };
    format!(
        "Source: one point per sync that found a new game, and each time you press Sync my games (your Solo/Duo standing at that moment). {n} in this period. Riot's game data carries no LP, so nothing is drawn before your first sync or between syncs."
    )
}

#[component]
fn LpHistory(
    window: RwSignal<String>,
    history: Resource<Result<Vec<RankedSnapshot>, ServerFnError>>,
) -> impl IntoView {
    view! {
        <section aria-labelledby="lp-h" data-lp-history>
            <SectionHeader
                title="LP history"
                id="lp-h"
                actions=move || view! {
                    <SegmentedControl id="lp-window" label="LP history period" options=WINDOWS.iter().map(|(k, l)| Segment::new(*k, *l)).collect() value=window size=SegmentSize::Sm />
                }
            />
            <Suspense fallback=|| view! { <SkeletonGroup label="Loading LP history"><Skeleton lines=3 /></SkeletonGroup> }>
                {move || history.get().map(|r| {
                    let snaps = r.unwrap_or_default();
                    if snaps.is_empty() {
                        let msg = if window.get_untracked() == "all" {
                            "No ranked standing stored yet. Each sync with a new game, and each press of Sync my games, stores your Solo/Duo standing as one point; the line starts from your first sync."
                        } else {
                            "No point in this period. Each sync with a new game stores your Solo/Duo standing as one point; choose All to see every point so far."
                        };
                        return view! { <EmptyState size=EmptySize::Compact message=msg /> }.into_any();
                    }
                    let pts = lp_points(&snaps);
                    let path = pts.iter().enumerate().map(|(i, (x, y))| format!("{}{x:.1},{y:.1}", if i == 0 { "M" } else { " L" })).collect::<String>();
                    let first = snaps[0].clone();
                    let last = snaps[snaps.len() - 1].clone();
                    let single = snaps.len() == 1;
                    let summary = if single {
                        format!("LP history, 1 point: {} {} LP", rank_words(&first.tier, &first.division), first.lp)
                    } else {
                        format!(
                            "LP history, {} points: from {} {} LP to {} {} LP",
                            snaps.len(),
                            rank_words(&first.tier, &first.division), first.lp,
                            rank_words(&last.tier, &last.division), last.lp,
                        )
                    };
                    let source = lp_source_text(snaps.len());
                    view! {
                        <figure>
                            <svg viewBox="-8 -8 616 176" class="h-auto w-full text-secondary" role="img" aria-label=summary.clone()>
                                <line x1="0" y1="158" x2="600" y2="158" class="stroke-rule" stroke-width="1" />
                                {(!single).then(|| view! { <path d=path.clone() fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" /> })}
                                {pts.iter().zip(snaps.iter()).map(|((x, y), s)| view! {
                                    <circle cx=format!("{x:.1}") cy=format!("{y:.1}") r="4" class="fill-ink-1" stroke="currentColor" stroke-width="2">
                                        <title>{format!("{} {} LP", rank_words(&s.tier, &s.division), s.lp)}</title>
                                    </circle>
                                }).collect_view()}
                            </svg>
                            <figcaption class="mt-2 flex flex-col gap-1 text-caption text-muted">
                                {if single {
                                    view! {
                                        <span><LocalTime iso=first.snapshotted_at.clone() style=TimeStyle::DayMonth />{format!(": {} {} LP. A second sync draws the line.", rank_words(&first.tier, &first.division), first.lp)}</span>
                                    }.into_any()
                                } else {
                                    view! {
                                        <span class="flex flex-wrap justify-between gap-x-3">
                                            <span>"First sync "<LocalTime iso=first.snapshotted_at.clone() style=TimeStyle::DayMonth />{format!(": {} {} LP", rank_words(&first.tier, &first.division), first.lp)}</span>
                                            <span>"Last sync "<LocalTime iso=last.snapshotted_at.clone() style=TimeStyle::DayMonth />{format!(": {} {} LP", rank_words(&last.tier, &last.division), last.lp)}</span>
                                        </span>
                                    }.into_any()
                                }}
                                <span data-lp-source>{source}</span>
                            </figcaption>
                            <details class="mt-2 text-label text-secondary">
                                <summary class="cursor-pointer text-muted">"All points as a table"</summary>
                                <Table caption="LP history points, one per sync" caption_hidden=true>
                                    <thead><tr><Th>"Synced"</Th><Th>"Rank"</Th><Th numeric=true>"LP"</Th></tr></thead>
                                    <tbody>
                                        {snaps.clone().into_iter().map(|s| view! {
                                            <Tr>
                                                <Td><LocalTime iso=s.snapshotted_at.clone() /></Td>
                                                <Td>{rank_words(&s.tier, &s.division)}</Td>
                                                <Td numeric=true>{s.lp}</Td>
                                            </Tr>
                                        }).collect_view()}
                                    </tbody>
                                </Table>
                            </details>
                        </figure>
                    }.into_any()
                })}
            </Suspense>
        </section>
    }
}

/// Sort keys of the champion trends table.
const TRENDS_SORT: &[(&str, &str)] = &[
    ("champion", "Champion"),
    ("games", "Games"),
    ("winrate", "Win rate"),
    ("kda", "KDA"),
    ("cs", "CS per minute"),
    ("damage", "Damage"),
];

fn win_rate(t: &ChampionTrend) -> f32 {
    t.wins as f32 / t.games.max(1) as f32
}

/// Champion trends in the table's order (stable: ties keep the incoming
/// order, most games first).
pub fn sort_trends(rows: &mut [ChampionTrend], sort: SortState) {
    let Some(key) = sort.key else { return };
    crate::components::ui::sort_rows(rows, sort.dir, |a, b| match key {
        "champion" => a.champion.to_lowercase().cmp(&b.champion.to_lowercase()),
        "games" => a.games.cmp(&b.games),
        "winrate" => win_rate(a).total_cmp(&win_rate(b)),
        "kda" => a.avg_kda.total_cmp(&b.avg_kda),
        "cs" => a.cs_per_min.total_cmp(&b.cs_per_min),
        "damage" => a.avg_damage.cmp(&b.avg_damage),
        _ => std::cmp::Ordering::Equal,
    });
}

#[component]
fn ChampionTrends(
    window: RwSignal<String>,
    trends: Resource<Result<Vec<ChampionTrend>, ServerFnError>>,
) -> impl IntoView {
    let sort = RwSignal::new(SortState::by("games", SortDir::Descending));
    view! {
        <section aria-labelledby="trends-h" data-champion-trends>
            <SectionHeader
                title="Champion trends"
                id="trends-h"
                actions=move || view! {
                    <SegmentedControl id="trends-window" label="Champion trends period" options=WINDOWS.iter().map(|(k, l)| Segment::new(*k, *l)).collect() value=window size=SegmentSize::Sm />
                }
            />
            <SortStatus sort=sort labels=TRENDS_SORT />
            <Suspense fallback=|| view! { <SkeletonGroup label="Loading champion trends"><Skeleton lines=3 /></SkeletonGroup> }>
                {move || trends.get().map(|r| {
                    let list = r.unwrap_or_default();
                    if list.is_empty() {
                        return view! { <EmptyState size=EmptySize::Compact message="No synced games in this period. Your champions appear here with games, win rate, KDA, CS per minute and damage." /> }.into_any();
                    }
                    // The header is outside the sorted closure: re-sorting
                    // re-renders only the rows, so focus stays on the header.
                    view! {
                        <Table caption="Champion trends" caption_hidden=true>
                            <thead>
                                <tr>
                                    <SortTh label="Champion" key="champion" sort=sort />
                                    <SortTh label="Games" key="games" sort=sort numeric=true />
                                    <SortTh label="Win rate" key="winrate" sort=sort numeric=true />
                                    // Phones keep champion, games and win rate; KDA returns
                                    // from `sm`, CS and damage from `md` (M141).
                                    <SortTh label="KDA" key="kda" sort=sort numeric=true class="hidden sm:table-cell" />
                                    <SortTh label="CS / min" key="cs" sort=sort numeric=true class="hidden md:table-cell" />
                                    <SortTh label="Damage" key="damage" sort=sort numeric=true class="hidden md:table-cell" />
                                </tr>
                            </thead>
                            <tbody>
                                {move || {
                                    let mut rows = list.clone();
                                    sort_trends(&mut rows, sort.get());
                                    rows.into_iter().map(|t| {
                                        let rate = format!("{:.0}%", win_rate(&t) * 100.0);
                                        view! {
                                        <Tr>
                                            <Td>
                                                <span class="flex items-center gap-2">
                                                    <ChampionAvatar name=t.champion.clone() size=AvatarSize::Xs decorative=true />
                                                    {t.champion.clone()}
                                                </span>
                                            </Td>
                                            <Td numeric=true>{t.games}</Td>
                                            <Td numeric=true>{rate}</Td>
                                            <Td numeric=true class="hidden sm:table-cell">{format!("{:.1}", t.avg_kda)}</Td>
                                            <Td numeric=true class="hidden md:table-cell">{format!("{:.1}", t.cs_per_min)}</Td>
                                            <Td numeric=true class="hidden md:table-cell">{format!("{:.1}k", t.avg_damage as f32 / 1000.0)}</Td>
                                        </Tr>
                                    }}).collect_view()
                                }}
                            </tbody>
                        </Table>
                    }.into_any()
                })}
            </Suspense>
        </section>
    }
}

/// Personal goals: a rank to reach, CS per minute and deaths per game, each
/// measured over the last ranked Solo/Duo games (from five games on).
#[component]
fn Goals(goals: Resource<Result<GoalProgressPayload, ServerFnError>>) -> impl IntoView {
    let toast = use_context::<ToastContext>().expect("ToastProvider");
    let tier_options: Vec<SelectOption> = TIERS
        .iter()
        .map(|t| SelectOption::new(*t, tier_word(t)))
        .collect();
    let division_options: Vec<SelectOption> = DIVISIONS
        .iter()
        .map(|d| SelectOption::new(*d, *d))
        .collect();
    let tier_options = StoredValue::new(tier_options);
    let division_options = StoredValue::new(division_options);
    let tier = RwSignal::new("GOLD".to_string());
    let division = RwSignal::new("IV".to_string());
    let cs = RwSignal::new(String::new());
    let deaths = RwSignal::new(String::new());
    let save = Callback::new(move |(kind, value): (&'static str, String)| {
        leptos::task::spawn_local(async move {
            match set_my_goal(kind.to_string(), value).await {
                Ok(()) => {
                    toast.push.run(Toast::success("Goal saved"));
                    goals.refetch();
                }
                Err(e) => toast
                    .push
                    .run(Toast::error(crate::models::utils::error_text(&e))),
            }
        });
    });
    let progress_line = |g: &Option<GoalProgress>, fmt: fn(f32) -> String| -> AnyView {
        match g {
            None => view! { <p class="text-label text-muted">"No goal set."</p> }.into_any(),
            Some(p) => {
                let target = p.goal.target_value.replace(':', " ");
                let now = match p.current_value {
                    Some(v) => format!("Now {} over your last {} games.", fmt(v), p.game_count),
                    None => format!("Needs 5 ranked Solo/Duo games ({} so far).", p.game_count),
                };
                view! {
                    <p class="flex flex-wrap items-center gap-2 text-label text-secondary">
                        <span>{format!("Target {target}.")}</span>
                        <span>{now}</span>
                        {p.achieved.then(|| view! { <Badge tone=BadgeTone::Success>"Reached"</Badge> })}
                    </p>
                }.into_any()
            }
        }
    };
    view! {
        <section aria-labelledby="goals-h" data-goals>
            <SectionHeader title="Goals" id="goals-h" />
            <Suspense fallback=|| view! { <SkeletonGroup label="Loading goals"><Skeleton lines=3 /></SkeletonGroup> }>
                {move || goals.get().map(|r| {
                    let g = r.unwrap_or(GoalProgressPayload { rank: None, cs: None, deaths: None, current_rank: None });
                    let current = g.current_rank.as_ref().map(|c| rank_words(&c.tier, &c.division));
                    view! {
                        <div class="flex flex-col gap-6">
                            <div class="border-t border-rule pt-3">
                                <h3 class="font-medium text-primary">"Rank"</h3>
                                {progress_line(&g.rank, |_| String::new())}
                                {current.map(|c| view! { <p class="text-caption text-muted">{format!("Current: {c}")}</p> })}
                                <div class="mt-2 flex flex-wrap items-end gap-2">
                                    <Field id="goal-tier" label="Tier">
                                        <Select value=tier options=tier_options.get_value() />
                                    </Field>
                                    <Field id="goal-division" label="Division">
                                        <Select value=division options=division_options.get_value() />
                                    </Field>
                                    <Button size=ButtonSize::Sm on_click=Callback::new(move |_| save.run(("rank_target", format!("{}:{}", tier.get_untracked(), division.get_untracked()))))>"Set rank goal"</Button>
                                </div>
                            </div>
                            <div class="border-t border-rule pt-3">
                                <h3 class="font-medium text-primary">"CS per minute"</h3>
                                {progress_line(&g.cs, |v| format!("{v:.1}"))}
                                <div class="mt-2 flex flex-wrap items-end gap-2">
                                    <Field id="goal-cs" label="Target">
                                        <TextField value=cs kind=InputKind::Number placeholder="7.5" size=crate::components::ui::FieldSize::Sm on_keydown=crate::components::ui::enter_submits(Callback::new(move |_| save.run(("cs_per_min", cs.get_untracked())))) />
                                    </Field>
                                    <Button size=ButtonSize::Sm on_click=Callback::new(move |_| save.run(("cs_per_min", cs.get_untracked())))>"Set CS goal"</Button>
                                </div>
                            </div>
                            <div class="border-t border-rule pt-3">
                                <h3 class="font-medium text-primary">"Deaths per game"</h3>
                                {progress_line(&g.deaths, |v| format!("{v:.1}"))}
                                <div class="mt-2 flex flex-wrap items-end gap-2">
                                    <Field id="goal-deaths" label="At most">
                                        <TextField value=deaths kind=InputKind::Number placeholder="4" size=crate::components::ui::FieldSize::Sm on_keydown=crate::components::ui::enter_submits(Callback::new(move |_| save.run(("deaths_per_game", deaths.get_untracked())))) />
                                    </Field>
                                    <Button size=ButtonSize::Sm on_click=Callback::new(move |_| save.run(("deaths_per_game", deaths.get_untracked())))>"Set deaths goal"</Button>
                                </div>
                            </div>
                        </div>
                    }
                })}
            </Suspense>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_cut_off_where_they_say() {
        let now = chrono::Utc::now();
        let c = window_cutoff("7d", now).unwrap();
        let t = crate::components::local_time::parse_utc(&c).unwrap();
        assert_eq!((now - t).num_days(), 7);
        assert!(window_cutoff("all", now).is_none());
        assert!(window_cutoff("bogus", now).is_none());
    }

    #[test]
    fn ranks_read_as_words() {
        assert_eq!(rank_words("GOLD", "II"), "Gold II");
        assert_eq!(rank_words("MASTER", "I"), "Master");
    }

    #[test]
    fn lp_source_says_where_points_come_from() {
        let t = lp_source_text(1);
        assert!(t.contains("1 point in this period"));
        assert!(t.contains("Sync my games"));
        assert!(t.contains("nothing is drawn before your first sync"));
        assert!(lp_source_text(3).contains("3 points"));
    }

    #[test]
    fn the_main_role_names_its_games() {
        let p = RankedProfile {
            games: 50,
            main_role: Some(("MIDDLE".into(), 34)),
            placed_games: 48,
            core: vec![],
        };
        assert_eq!(main_role_text(&p).as_deref(), Some("Mid, 34 of 48 games"));
        assert_eq!(main_role_text(&RankedProfile::default()), None);
    }

    #[test]
    fn trends_sort_by_any_column_stably() {
        let t = |c: &str, games: i32, wins: i32| ChampionTrend {
            champion: c.into(),
            games,
            wins,
            avg_kda: 2.0,
            cs_per_min: 7.0,
            avg_damage: 20_000,
        };
        let mut rows = vec![t("Ahri", 5, 1), t("Zed", 2, 2), t("Lux", 5, 4)];
        sort_trends(&mut rows, SortState::by("winrate", SortDir::Descending));
        let names: Vec<&str> = rows.iter().map(|r| r.champion.as_str()).collect();
        assert_eq!(names, vec!["Zed", "Lux", "Ahri"]);
        sort_trends(&mut rows, SortState::by("games", SortDir::Descending));
        let names: Vec<&str> = rows.iter().map(|r| r.champion.as_str()).collect();
        // Ties (Lux, Ahri: 5 games) keep the order they came in.
        assert_eq!(names, vec!["Lux", "Ahri", "Zed"]);
        sort_trends(&mut rows, SortState::by("champion", SortDir::Ascending));
        assert_eq!(rows[0].champion, "Ahri");
    }

    #[test]
    fn lp_points_span_the_box() {
        let s = |t: &str, score: i32| RankedSnapshot {
            id: None,
            tier: "GOLD".into(),
            division: "II".into(),
            lp: 0,
            snapshotted_at: t.into(),
            rank_score: score,
        };
        let pts = lp_points(&[
            s("2026-10-01T00:00:00Z", 100),
            s("2026-10-11T00:00:00Z", 200),
        ]);
        assert_eq!(pts[0], (0.0, 150.0));
        assert_eq!(pts[1], (600.0, 10.0));
    }
}
