# CI check log, run 49705919197 (a469e1224d54305a9aa39a9a464d468bab931135)

Last 300 lines of the Check, lint, unit tests job.

```
=== Format check ===
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/models/match_data.rs:261:
 /// The participants as a synced (not opened) game stores them: everyone but
 /// the player it was synced for loses name and PUUID; champion, role, team,
 /// participant number and stats stay (M311, data minimisation).
-pub fn withhold_others(participants: &[MatchParticipant], own_puuid: &str) -> Vec<MatchParticipant> {
+pub fn withhold_others(
+    participants: &[MatchParticipant],
+    own_puuid: &str,
+) -> Vec<MatchParticipant> {
     participants
         .iter()
         .map(|p| {
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/models/match_data.rs:911:
         let p = ranked_profile(&g, &["ahri".to_string()]);
         assert_eq!(p.games, 10);
         assert_eq!(p.main_role, Some(("MIDDLE".into(), 7)));
-        let names: Vec<_> = p.core.iter().map(|c| (c.champion.as_str(), c.in_pool)).collect();
+        let names: Vec<_> = p
+            .core
+            .iter()
+            .map(|c| (c.champion.as_str(), c.in_pool))
+            .collect();
         assert_eq!(names, [("Ahri", true), ("Jinx", false)]);
         assert_eq!(p.core[1].position.as_deref(), Some("BOTTOM"));
     }
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/models/match_data.rs:953:
         s.state = SoloSyncState::Stopped;
         s.done = 1;
         s.message = Some("Riot is busy.".into());
-        assert_eq!(s.text().as_deref(), Some("1 of 3 games synced. Riot is busy."));
+        assert_eq!(
+            s.text().as_deref(),
+            Some("1 of 3 games synced. Riot is busy.")
+        );
         assert_eq!(SoloSyncStatus::default().text(), None);
     }
 
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/pages/me.rs:14:
 use crate::components::ui::{
     AvatarSize, Badge, BadgeTone, Button, ButtonSize, ButtonVariant, Callout, CalloutTone,
     ChampionAvatar, EmptySize, EmptyState, Field, GameResult, GlyphSize, InputKind, PageHeader,
-    PageShell, ReadoutSize, ResultGlyph, Role, SectionHeader, Segment, SegmentSize, SegmentedControl,
-    RoleLabel, Select, SelectOption, Skeleton, SkeletonGroup, SortDir, SortState, SortStatus, SortTh,
-    StatReadout, Switch, Table, Td, TextField, Th, Toast, ToastContext, Tr,
+    PageShell, ReadoutSize, ResultGlyph, Role, RoleLabel, SectionHeader, Segment, SegmentSize,
+    SegmentedControl, Select, SelectOption, Skeleton, SkeletonGroup, SortDir, SortState,
+    SortStatus, SortTh, StatReadout, Switch, Table, Td, TextField, Th, Toast, ToastContext, Tr,
 };
 use crate::models::match_data::{
     queue_label, ChampionTrend, CoreChampion, GoalProgress, GoalProgressPayload, PlayerMatchStats,
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/pages/me.rs:289:
         res.goals.refetch();
     });
     let asking = RwSignal::new(false);
-    let syncing = Signal::derive(move || {
-        asking.get() || sync_state.get().is_some_and(|s| s.is_running())
-    });
+    let syncing =
+        Signal::derive(move || asking.get() || sync_state.get().is_some_and(|s| s.is_running()));
     let sync = Callback::new(move |_| {
         asking.set(true);
         leptos::task::spawn_local(async move {
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/db.rs:1236:
          last_solo_sync = IF riot_puuid = $puuid { last_solo_sync } ELSE { NONE }, \
          riot_puuid = $puuid, riot_summoner_name = $name",
     )
-        .bind(("user_key", user_key))
-        .bind(("puuid", puuid))
-        .bind(("name", summoner_name))
-        .await?
-        .check()?;
+    .bind(("user_key", user_key))
+    .bind(("puuid", puuid))
+    .bind(("name", summoner_name))
+    .await?
+    .check()?;
     Ok(())
 }
 
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/migrations.rs:237:
         };
         let (participants, events, _, _) = cached;
         let puuid = row.puuid.unwrap_or_default();
-        if let Some(stats) =
-            solo_metrics::from_cache(&participants, &events, &puuid, &row.champion)
+        if let Some(stats) = solo_metrics::from_cache(&participants, &events, &puuid, &row.champion)
         {
             store::set_solo_stats(db, &row.user.to_sql(), &match_id, &stats).await?;
             filled += 1;
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/riot.rs:119:
                 riven::RiotApiConfig::with_key(key.trim()).set_base_url(url),
             )),
             (Some(_), None, _) => {
-                tracing::error!("RIOT_API_BASE_URL is not a loopback address; Riot features are off");
+                tracing::error!(
+                    "RIOT_API_BASE_URL is not a loopback address; Riot features are off"
+                );
                 None
             }
             _ => None,
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/solo_metrics.rs:89:
 /// Deaths of a player that happened while they were [`AHEAD_GOLD`] or more
 /// ahead of the lane opponent at the last frame before.
 pub fn deaths_while_ahead(deaths_ms: &[i64], me: &[FrameLine], opponent: &[FrameLine]) -> i32 {
-    let gold_before = |lines: &[FrameLine], t: i64| {
-        lines.iter().rev().find(|l| l.at_ms <= t).map(|l| l.gold)
-    };
+    let gold_before =
+        |lines: &[FrameLine], t: i64| lines.iter().rev().find(|l| l.at_ms <= t).map(|l| l.gold);
     deaths_ms
         .iter()
         .filter(|&&t| {
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/solo_metrics.rs:218:
 
     fn stats_of(puuid: &str) -> SoloStats {
         let (m, t, full) = fixture();
-        from_riot(&m, Some(&t), &full.participants, &full.raw_timeline_events, puuid).unwrap()
+        from_riot(
+            &m,
+            Some(&t),
+            &full.participants,
+            &full.raw_timeline_events,
+            puuid,
+        )
+        .unwrap()
     }
 
     #[test]
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/solo_metrics.rs:260:
     fn a_player_without_deaths_has_zeros_and_no_first_death() {
         let s = stats_of("synthetic-puuid-02");
         assert_eq!((s.deaths_pre10, s.first_death_ms), (Some(0), None));
-        assert_eq!((s.deaths_while_ahead, s.deaths_enemy_half), (Some(0), Some(0)));
+        assert_eq!(
+            (s.deaths_while_ahead, s.deaths_enemy_half),
+            (Some(0), Some(0))
+        );
     }
 
     #[test]
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/solo_metrics.rs:301:
 
     #[test]
     fn minute_marks_take_the_first_frame_after_the_mark() {
-        let l = |at_ms: i64| FrameLine { at_ms, cs: 0, gold: 0, xp: 0 };
+        let l = |at_ms: i64| FrameLine {
+            at_ms,
+            cs: 0,
+            gold: 0,
+            xp: 0,
+        };
         let lines = [l(540_150), l(600_170), l(612_000)];
         assert_eq!(at_minute(&lines, 10), Some(l(600_170)));
         // The game ended at 9:45: its last frame is not the 10-minute mark.
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/solo_metrics.rs:311:
 
     #[test]
     fn ahead_is_measured_before_the_death() {
-        let l = |at_ms: i64, gold: i32| FrameLine { at_ms, cs: 0, gold, xp: 0 };
+        let l = |at_ms: i64, gold: i32| FrameLine {
+            at_ms,
+            cs: 0,
+            gold,
+            xp: 0,
+        };
         let me = [l(0, 500), l(60_000, 1_300), l(120_000, 1_400)];
         let them = [l(0, 500), l(60_000, 1_000), l(120_000, 1_700)];
         assert_eq!(deaths_while_ahead(&[61_000], &me, &them), 1);
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/solo_metrics.rs:348:
         let s = from_cache(&full.participants, ev, "synthetic-puuid-03", "Ahri").unwrap();
         assert_eq!(s.derived_from.as_deref(), Some(DERIVED_EVENTS));
         assert_eq!((s.deaths_pre10, s.deaths_enemy_half), (Some(2), Some(2)));
-        assert_eq!((s.patch, s.cs_diff_10, s.deaths_while_ahead), (None, None, None));
+        assert_eq!(
+            (s.patch, s.cs_diff_10, s.deaths_while_ahead),
+            (None, None, None)
+        );
         // By champion when the PUUID is not in the list, only when unique.
         assert!(from_cache(&full.participants, ev, "", "ahri").is_some());
         assert!(from_cache(&full.participants, ev, "", "Zed").is_none());
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/solo_metrics.rs:378:
                 continue;
             }
             assert!(b.puuid.is_empty() && b.summoner_name.is_empty());
-            assert_eq!((&a.champion_name, &a.team_position, a.cs), (&b.champion_name, &b.team_position, b.cs));
+            assert_eq!(
+                (&a.champion_name, &a.team_position, a.cs),
+                (&b.champion_name, &b.team_position, b.cs)
+            );
         }
         let none = withhold_others(&full.participants, "");
         assert!(none.iter().all(|p| p.puuid.is_empty()));
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/solo_sync.rs:308:
     let platform = riot::platform_from_match_id(match_id).unwrap_or(player.platform);
     if job.score_only {
         let m = client.fetch_match(match_id, platform).await?;
-        let (Some(db), Some(score)) =
-            (db.get(), riot::match_data_for(match_id, &m, &player.puuid))
+        let (Some(db), Some(score)) = (db.get(), riot::match_data_for(match_id, &m, &player.puuid))
         else {
             return Ok(());
         };
Diff in /home/runner/work/lol_team_companion/lol_team_companion/src/server/solo_sync.rs:372:
 }
 
 /// One snapshot of the player's ranked standing (league-v4, one request).
-async fn sync_standing(
-    db: &WeakDb,
-    client: &RiotClient,
-    player: &Player,
-) -> Result<(), SyncError> {
+async fn sync_standing(db: &WeakDb, client: &RiotClient, player: &Player) -> Result<(), SyncError> {
     let entries = client
         .fetch_ranked_data(&player.puuid, player.platform)
         .await?;
Diff in /home/runner/work/lol_team_companion/lol_team_companion/tests/integration/db_goal_progress.rs:174:
         let deaths = if old { 12 } else { 2 };
         insert_match_with_player(&d, &id, &u, 420, 1800, 3, deaths, 3, 200).await;
         let days = if old { 300 + i } else { i };
-        d.query("UPDATE match SET game_end = time::now() - type::duration($ago) WHERE match_id = $mid")
-            .bind(("ago", format!("{days}d")))
-            .bind(("mid", id))
-            .await
-            .unwrap()
-            .check()
-            .unwrap();
+        d.query(
+            "UPDATE match SET game_end = time::now() - type::duration($ago) WHERE match_id = $mid",
+        )
+        .bind(("ago", format!("{days}d")))
+        .bind(("mid", id))
+        .await
+        .unwrap()
+        .check()
+        .unwrap();
     }
     let p = db::compute_goal_progress(&d, &u).await.unwrap();
     let deaths = p.deaths.unwrap();
Diff in /home/runner/work/lol_team_companion/lol_team_companion/tests/integration/solo_sync.rs:527:
     let stub = Stub::with(QUEUE_SOLO, 1..=2);
     stub.lock().unwrap().add(450, [7]);
     let c = client(&serve(&stub).await, plenty());
-    solo_sync::start(&d, c.clone(), p.clone(), true).await.unwrap();
+    solo_sync::start(&d, c.clone(), p.clone(), true)
+        .await
+        .unwrap();
     assert_eq!(finished(&p).await.new_games, 3);
     assert_eq!(
         take_calls(&stub),
Diff in /home/runner/work/lol_team_companion/lol_team_companion/tests/integration/solo_sync.rs:534:
         kinds(&[("ids", 2), ("match", 3), ("timeline", 2), ("league", 1)])
     );
-    let all = db::get_solo_matches(&d, &p.user_id, None, 20).await.unwrap();
+    let all = db::get_solo_matches(&d, &p.user_id, None, 20)
+        .await
+        .unwrap();
     assert_eq!(all.len(), 3);
     assert_eq!(stats(&d, &p, 7).await, SoloStats::default());
 
Diff in /home/runner/work/lol_team_companion/lol_team_companion/tests/integration/solo_sync.rs:612:
         }
         for field in ["puuid", "summonerId", "summonerName", "riotIdGameName"] {
             let v = q[field].as_str().unwrap_or_default();
-            assert!(v.is_empty() || !written.contains(v), "{field} {v} was stored");
+            assert!(
+                v.is_empty() || !written.contains(v),
+                "{field} {v} was stored"
+            );
         }
     }
 }
```
