//! Sync on visit (M311): the notice on a player's own pages that says their
//! ranked games are being fetched, and the server functions behind it.
//!
//! Opening the page asks the server once ([`visit_sync`]); the server starts
//! a sync only when the last one is more than ten minutes old. While one
//! runs the notice asks how far it is every two seconds, and the page reloads
//! its data when it has finished.

use leptos::prelude::*;

use crate::models::match_data::SoloSyncStatus;

/// The page was opened by the signed-in player: sync their ranked games when
/// a sync is due. Answers "idle" (and asks Riot nothing) without a linked
/// account, without a Riot key, within ten minutes of the last sync, during
/// the one-minute cooldown and over the per-IP limit.
#[server]
pub async fn visit_sync() -> Result<SoloSyncStatus, ServerFnError> {
    use crate::server::{authz, rate_limit::Bucket, riot, solo_sync};
    let ctx = authz::authed().await?;
    let client = authz::riot()?;
    let Some(player) = solo_sync::player(&ctx.user) else {
        return Ok(SoloSyncStatus::default());
    };
    if !client.is_configured() {
        return Ok(SoloSyncStatus::default());
    }
    let budget = client.clone();
    let allowed = async {
        budget.ensure_headroom(riot::SYNC_RESERVE + 3).is_ok()
            && authz::rate_limit(Bucket::Riot).await.is_ok()
            && authz::user_cooldown("solo_sync", &ctx.user, solo_sync::COOLDOWN).is_ok()
    };
    match solo_sync::visit(&ctx.db.arc(), client, player, allowed).await {
        Ok(status) => Ok(status),
        Err(e) => {
            // Nobody asked for this sync: the page works without it.
            tracing::warn!(user = %ctx.user.id, error = ?e, "sync on visit failed");
            Ok(SoloSyncStatus::default())
        }
    }
}

/// How far the signed-in player's running sync is (memory only, no Riot
/// request).
#[server]
pub async fn get_solo_sync_status() -> Result<SoloSyncStatus, ServerFnError> {
    use crate::server::{authz, solo_sync};
    let user = authz::require_user().await?;
    Ok(solo_sync::status(&user.id))
}

/// The state of a page's sync: `None` until the page has asked.
pub type SyncSignal = RwSignal<Option<SoloSyncStatus>>;

/// Show `status` and, while it runs, ask again every two seconds; `on_done`
/// runs once when a sync that was running has ended. Stops when the page is
/// gone (its signal is disposed).
pub fn follow_sync(signal: SyncSignal, status: SoloSyncStatus, on_done: Callback<()>) {
    let running = status.is_running();
    if signal.try_set(Some(status)).is_some() || !running {
        return;
    }
    poll_later(signal, on_done);
}

#[allow(unused_variables)]
fn poll_later(signal: SyncSignal, on_done: Callback<()>) {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::prelude::*;
        let cb = Closure::once(move || {
            leptos::task::spawn_local(async move {
                // A request that failed (offline, a deploy) is asked again.
                let Ok(status) = get_solo_sync_status().await else {
                    if signal.try_get_untracked().is_some() {
                        poll_later(signal, on_done);
                    }
                    return;
                };
                let running = status.is_running();
                if signal.try_set(Some(status)).is_some() {
                    return;
                }
                if running {
                    poll_later(signal, on_done);
                } else {
                    on_done.run(());
                }
            });
        });
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                2000,
            );
        }
        cb.forget();
    }
}

/// The quiet line under a page's header: "Syncing 3 new games from Riot",
/// then "3 new games synced". Empty when there is nothing to say. `signal`
/// and `on_done` belong to the page, so a part of it that is drawn again
/// does not start over.
///
/// A11y: the sentence is a `role="status"` region that is always mounted;
/// the running count beside it is hidden from it, so it is not read out
/// every two seconds.
#[component]
pub fn SoloSyncNotice(signal: SyncSignal, on_done: Callback<()>) -> impl IntoView {
    Effect::new(move |_| {
        if signal.get_untracked().is_some() {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(status) = visit_sync().await {
                follow_sync(signal, status, on_done);
            }
        });
    });
    let text = move || signal.get().and_then(|s| s.text());
    let count = move || {
        signal
            .get()
            .filter(|s| s.is_running() && s.new_games + s.older_games > 0)
            .map(|s| format!("{} of {} done", s.done, s.new_games + s.older_games))
    };
    view! {
        <div
            class="flex flex-wrap items-baseline gap-x-3 text-label text-secondary"
            class=("mb-6", move || text().is_some())
            data-testid="solo-sync-notice"
        >
            <p role="status">{text}</p>
            {move || count().map(|c| view! { <span class="figures text-caption text-muted" aria-hidden="true">{c}</span> })}
        </div>
    }
}
