-- Baseline schema. Applied on every start; every statement must be
-- idempotent (IF NOT EXISTS). Backfills, type changes and unique constraints
-- that need clean data live in src/server/migrations.rs, which runs right
-- after this file. Where a migration tightened a definition, the line below
-- says so: IF NOT EXISTS keeps the tightened version on existing databases.

-- Applied migrations (src/server/migrations.rs)
DEFINE TABLE IF NOT EXISTS schema_migration SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS version ON schema_migration TYPE int;
DEFINE FIELD IF NOT EXISTS name ON schema_migration TYPE string;
DEFINE FIELD IF NOT EXISTS applied_at ON schema_migration TYPE datetime;
DEFINE INDEX IF NOT EXISTS schema_migration_version ON schema_migration FIELDS version UNIQUE;

-- Users
DEFINE TABLE IF NOT EXISTS user SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS username ON user TYPE string;
DEFINE FIELD IF NOT EXISTS email ON user TYPE string;
DEFINE FIELD IF NOT EXISTS password_hash ON user TYPE string;
DEFINE FIELD IF NOT EXISTS riot_puuid ON user TYPE option<string>;
DEFINE FIELD IF NOT EXISTS riot_summoner_name ON user TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_at ON user TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS email_unique ON user FIELDS email UNIQUE;
DEFINE FIELD IF NOT EXISTS riot_region ON user TYPE option<string>;
DEFINE FIELD IF NOT EXISTS last_solo_sync ON user TYPE option<datetime>;
-- M311: also sync Ranked Flex (off unless the player turns it on).
DEFINE FIELD IF NOT EXISTS solo_sync_flex ON user TYPE option<bool>;
-- M311: ids of the user's ranked games Riot did not deliver; tried again by every sync
DEFINE FIELD IF NOT EXISTS solo_sync_missed ON user TYPE option<array<string>>;
-- user.theme (Demacia/Pandemonium) was removed by migration 7 (drop_user_theme):
-- there is one theme, and nothing reads the field.

-- user.draft_mode, team_dashboard_mode and solo_mode (per-page view
-- preferences of views that no longer exist) were removed by migration 8.
-- user.mode (the old Solo/Team workspace switch) was removed by migration 12
-- (drop_user_mode): nothing has read it since M5.

-- M1: admin flag. option<bool> (NONE = not admin) so users created before
-- this field existed stay valid on UPDATE; ADMIN_EMAILS promotes at login.
-- Migration 3 backfills NONE to false and tightens it to bool DEFAULT false.
DEFINE FIELD IF NOT EXISTS is_admin ON user TYPE option<bool>;
-- M9: set by the promote command (`cargo run --features ssr --bin promote`):
-- an admin that does not depend on an ADMIN_EMAILS listing. NONE = not
-- promoted that way.
DEFINE FIELD IF NOT EXISTS admin_promoted_at ON user TYPE option<datetime>;

-- M6: lowercase username for case-insensitive uniqueness. Migration 2
-- backfills it, tightens it to string and adds the unique index
-- username_lc_unique. Emails are stored lowercase (migration 1), so
-- email_unique is case-insensitive in practice.
DEFINE FIELD IF NOT EXISTS username_lc ON user TYPE option<string>;
DEFINE INDEX IF NOT EXISTS user_riot_puuid ON user FIELDS riot_puuid;
-- M148: when the account's owner ticked "I am 16 or older and accept the
-- Terms and have read the Privacy page" at sign-up. NONE for accounts
-- created before the box existed (and by the seed tool and tests).
DEFINE FIELD IF NOT EXISTS terms_accepted_at ON user TYPE option<datetime>;

-- Teams
DEFINE TABLE IF NOT EXISTS team SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS name ON team TYPE string;
DEFINE FIELD IF NOT EXISTS region ON team TYPE string;
DEFINE FIELD IF NOT EXISTS created_by ON team TYPE record<user>;
DEFINE FIELD IF NOT EXISTS created_at ON team TYPE datetime DEFAULT time::now();

-- Team membership
DEFINE TABLE IF NOT EXISTS team_member SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON team_member TYPE record<team>;
DEFINE FIELD IF NOT EXISTS user ON team_member TYPE record<user>;
DEFINE FIELD IF NOT EXISTS role ON team_member TYPE string;
DEFINE FIELD IF NOT EXISTS roster_type ON team_member TYPE string DEFAULT 'sub';
-- M160: set when the invite link placed the member in an open starter slot
-- automatically; cleared when the leader or a coach keeps or undoes it.
DEFINE FIELD IF NOT EXISTS auto_placed_at ON team_member TYPE option<datetime>;
-- M5: migration 8 (roster_places) mapped the old values and tightened both
-- fields: roster_type is the member's place (starter, substitute, coach,
-- member = not placed yet), role the position they play (top, jungle, mid,
-- bot, support, unassigned).

-- Join requests
DEFINE TABLE IF NOT EXISTS join_request SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON join_request TYPE record<team>;
DEFINE FIELD IF NOT EXISTS user ON join_request TYPE record<user>;
DEFINE FIELD IF NOT EXISTS status ON join_request TYPE string DEFAULT 'pending';
DEFINE FIELD IF NOT EXISTS created_at ON join_request TYPE datetime DEFAULT time::now();

-- Cached match data
DEFINE TABLE IF NOT EXISTS match SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS match_id ON match TYPE string;
DEFINE FIELD IF NOT EXISTS queue_id ON match TYPE int;
DEFINE FIELD IF NOT EXISTS game_duration ON match TYPE int;
DEFINE FIELD IF NOT EXISTS game_end ON match TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS team_id ON match TYPE option<record<team>>;
DEFINE INDEX IF NOT EXISTS match_id_unique ON match FIELDS match_id UNIQUE;
DEFINE FIELD IF NOT EXISTS synced_by ON match TYPE option<record<user>>;

-- Per-player match stats
DEFINE TABLE IF NOT EXISTS player_match SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS match ON player_match TYPE record<match>;
DEFINE FIELD IF NOT EXISTS user ON player_match TYPE record<user>;
DEFINE FIELD IF NOT EXISTS champion ON player_match TYPE string;
DEFINE FIELD IF NOT EXISTS kills ON player_match TYPE int;
DEFINE FIELD IF NOT EXISTS deaths ON player_match TYPE int;
DEFINE FIELD IF NOT EXISTS assists ON player_match TYPE int;
DEFINE FIELD IF NOT EXISTS cs ON player_match TYPE int;
DEFINE FIELD IF NOT EXISTS vision_score ON player_match TYPE int;
DEFINE FIELD IF NOT EXISTS damage ON player_match TYPE int;
DEFINE FIELD IF NOT EXISTS win ON player_match TYPE bool;
-- M311: what a ranked game says about this player beyond the score line,
-- computed once when the game is synced (server::solo_metrics). Champion and
-- position of the lane opponent only, never who they were. derived_from:
-- 'timeline' (complete), 'events' (from a timeline cached before M311, the
-- next sync completes it), 'none' (Riot has no timeline), unset (not computed).
DEFINE FIELD IF NOT EXISTS team_position ON player_match TYPE option<string>;
DEFINE FIELD IF NOT EXISTS side ON player_match TYPE option<string>;
DEFINE FIELD IF NOT EXISTS patch ON player_match TYPE option<string>;
DEFINE FIELD IF NOT EXISTS lane_opponent_champion ON player_match TYPE option<string>;
DEFINE FIELD IF NOT EXISTS deaths_pre10 ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS first_death_ms ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS cs_diff_10 ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS cs_diff_15 ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS gold_diff_10 ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS gold_diff_15 ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS xp_diff_10 ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS xp_diff_15 ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS deaths_while_ahead ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS deaths_enemy_half ON player_match TYPE option<int>;
DEFINE FIELD IF NOT EXISTS derived_from ON player_match TYPE option<string>;

-- Draft plans
DEFINE TABLE IF NOT EXISTS draft SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS name ON draft TYPE string;
DEFINE FIELD IF NOT EXISTS team ON draft TYPE record<team>;
DEFINE FIELD IF NOT EXISTS created_by ON draft TYPE record<user>;
DEFINE FIELD IF NOT EXISTS opponent ON draft TYPE option<string>;
DEFINE FIELD IF NOT EXISTS notes ON draft TYPE option<string>;
DEFINE FIELD IF NOT EXISTS comments ON draft TYPE array<string> DEFAULT [];
DEFINE FIELD IF NOT EXISTS rating ON draft TYPE option<string>;
DEFINE FIELD IF NOT EXISTS our_side ON draft TYPE string DEFAULT 'blue';
DEFINE FIELD IF NOT EXISTS tags ON draft TYPE array<string> DEFAULT [];
DEFINE FIELD IF NOT EXISTS win_conditions ON draft TYPE option<string>;
DEFINE FIELD IF NOT EXISTS watch_out ON draft TYPE option<string>;
DEFINE FIELD IF NOT EXISTS series_id ON draft TYPE option<record<series>>;
DEFINE FIELD IF NOT EXISTS game_number ON draft TYPE option<int>;
-- M159: the scheduled match this draft was made for (cleared, with
-- scheduled_match_deleted set, when the match is deleted).
DEFINE FIELD IF NOT EXISTS scheduled_match ON draft TYPE option<record<scheduled_match>>;
DEFINE FIELD IF NOT EXISTS scheduled_match_deleted ON draft TYPE option<bool>;
DEFINE FIELD IF NOT EXISTS created_at ON draft TYPE datetime DEFAULT time::now();

-- Picks/bans in a draft
DEFINE TABLE IF NOT EXISTS draft_action SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS draft ON draft_action TYPE record<draft>;
DEFINE FIELD IF NOT EXISTS phase ON draft_action TYPE string;
DEFINE FIELD IF NOT EXISTS side ON draft_action TYPE string;
DEFINE FIELD IF NOT EXISTS champion ON draft_action TYPE string;
DEFINE FIELD IF NOT EXISTS `order` ON draft_action TYPE int;
DEFINE FIELD IF NOT EXISTS comment ON draft_action TYPE option<string>;
DEFINE FIELD IF NOT EXISTS role ON draft_action TYPE option<string>;
-- M4: the role was guessed, not set by a person (absent on older rows: confirmed).
DEFINE FIELD IF NOT EXISTS role_guessed ON draft_action TYPE option<bool>;

-- Game plans
DEFINE TABLE IF NOT EXISTS game_plan SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS name ON game_plan TYPE string DEFAULT '';
DEFINE FIELD IF NOT EXISTS draft ON game_plan TYPE option<record<draft>>;
DEFINE FIELD IF NOT EXISTS team ON game_plan TYPE record<team>;
DEFINE FIELD IF NOT EXISTS our_champions ON game_plan TYPE array<string> DEFAULT [];
DEFINE FIELD IF NOT EXISTS enemy_champions ON game_plan TYPE array<string> DEFAULT [];
DEFINE FIELD IF NOT EXISTS win_conditions ON game_plan TYPE array<string>;
DEFINE FIELD IF NOT EXISTS objective_priority ON game_plan TYPE array<string>;
DEFINE FIELD IF NOT EXISTS teamfight_strategy ON game_plan TYPE string;
DEFINE FIELD IF NOT EXISTS early_game ON game_plan TYPE option<string>;
DEFINE FIELD IF NOT EXISTS top_strategy ON game_plan TYPE option<string>;
DEFINE FIELD IF NOT EXISTS jungle_strategy ON game_plan TYPE option<string>;
DEFINE FIELD IF NOT EXISTS mid_strategy ON game_plan TYPE option<string>;
DEFINE FIELD IF NOT EXISTS bot_strategy ON game_plan TYPE option<string>;
DEFINE FIELD IF NOT EXISTS support_strategy ON game_plan TYPE option<string>;
DEFINE FIELD IF NOT EXISTS notes ON game_plan TYPE option<string>;
DEFINE FIELD IF NOT EXISTS win_condition_tag ON game_plan TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_by ON game_plan TYPE option<record<user>>;
-- M5: the linked draft was deleted (the link is cleared; the page says so).
DEFINE FIELD IF NOT EXISTS draft_deleted ON game_plan TYPE option<bool>;
-- M159: the scheduled match (and game of its series) this plan was made for;
-- the match being deleted clears the link and sets scheduled_match_deleted.
DEFINE FIELD IF NOT EXISTS scheduled_match ON game_plan TYPE option<record<scheduled_match>>;
DEFINE FIELD IF NOT EXISTS game_number ON game_plan TYPE option<int> ASSERT $value = NONE OR ($value >= 1 AND $value <= 5);
DEFINE FIELD IF NOT EXISTS scheduled_match_deleted ON game_plan TYPE option<bool>;
DEFINE FIELD IF NOT EXISTS created_at ON game_plan TYPE datetime DEFAULT time::now();

-- Post-game learnings
DEFINE TABLE IF NOT EXISTS post_game_learning SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON post_game_learning TYPE record<team>;
DEFINE FIELD IF NOT EXISTS match_riot_id ON post_game_learning TYPE option<string>;
DEFINE FIELD IF NOT EXISTS game_plan_id ON post_game_learning TYPE option<record<game_plan>>;
DEFINE FIELD IF NOT EXISTS draft_id ON post_game_learning TYPE option<record<draft>>;
DEFINE FIELD IF NOT EXISTS what_went_well ON post_game_learning TYPE array<string>;
DEFINE FIELD IF NOT EXISTS improvements ON post_game_learning TYPE array<string>;
DEFINE FIELD IF NOT EXISTS action_items ON post_game_learning TYPE array<string>;
DEFINE FIELD IF NOT EXISTS open_notes ON post_game_learning TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_by ON post_game_learning TYPE record<user>;
DEFINE FIELD IF NOT EXISTS created_at ON post_game_learning TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS win_loss ON post_game_learning TYPE option<string>;
DEFINE FIELD IF NOT EXISTS rating ON post_game_learning TYPE option<int>;
-- M5: the linked draft was deleted (the link is cleared; the page says so).
DEFINE FIELD IF NOT EXISTS draft_deleted ON post_game_learning TYPE option<bool>;
-- M159: the scheduled match, series and game this review is of; the match
-- being deleted clears the link and sets scheduled_match_deleted.
DEFINE FIELD IF NOT EXISTS scheduled_match ON post_game_learning TYPE option<record<scheduled_match>>;
DEFINE FIELD IF NOT EXISTS series ON post_game_learning TYPE option<record<series>>;
DEFINE FIELD IF NOT EXISTS game_number ON post_game_learning TYPE option<int> ASSERT $value = NONE OR ($value >= 1 AND $value <= 5);
DEFINE FIELD IF NOT EXISTS scheduled_match_deleted ON post_game_learning TYPE option<bool>;

-- Champion pool (personal champion pool per role)
DEFINE TABLE IF NOT EXISTS champion_pool SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS user ON champion_pool TYPE record<user>;
DEFINE FIELD IF NOT EXISTS champion ON champion_pool TYPE string;
DEFINE FIELD IF NOT EXISTS role ON champion_pool TYPE string;
DEFINE FIELD IF NOT EXISTS tier ON champion_pool TYPE string DEFAULT 'comfort';
DEFINE FIELD IF NOT EXISTS notes ON champion_pool TYPE option<string>;
DEFINE FIELD IF NOT EXISTS comfort_level ON champion_pool TYPE option<int>;
DEFINE FIELD IF NOT EXISTS meta_tag ON champion_pool TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_at ON champion_pool TYPE datetime DEFAULT time::now();

-- Champion notes (structured knowledge base per champion)
DEFINE TABLE IF NOT EXISTS champion_note SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS user ON champion_note TYPE record<user>;
DEFINE FIELD IF NOT EXISTS champion ON champion_note TYPE string;
DEFINE FIELD IF NOT EXISTS role ON champion_note TYPE string;
DEFINE FIELD IF NOT EXISTS note_type ON champion_note TYPE string;
DEFINE FIELD IF NOT EXISTS title ON champion_note TYPE string;
DEFINE FIELD IF NOT EXISTS content ON champion_note TYPE string DEFAULT '';
DEFINE FIELD IF NOT EXISTS difficulty ON champion_note TYPE option<int>;
DEFINE FIELD IF NOT EXISTS created_at ON champion_note TYPE datetime DEFAULT time::now();

-- Draft trees (branching draft plans)
DEFINE TABLE IF NOT EXISTS draft_tree SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS name ON draft_tree TYPE string;
DEFINE FIELD IF NOT EXISTS team ON draft_tree TYPE record<team>;
DEFINE FIELD IF NOT EXISTS created_by ON draft_tree TYPE record<user>;
DEFINE FIELD IF NOT EXISTS opponent ON draft_tree TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_at ON draft_tree TYPE datetime DEFAULT time::now();

-- Nodes within a draft tree
DEFINE TABLE IF NOT EXISTS draft_tree_node SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS tree ON draft_tree_node TYPE record<draft_tree>;
DEFINE FIELD IF NOT EXISTS parent ON draft_tree_node TYPE option<record<draft_tree_node>>;
DEFINE FIELD IF NOT EXISTS label ON draft_tree_node TYPE string;
DEFINE FIELD IF NOT EXISTS notes ON draft_tree_node TYPE option<string>;
DEFINE FIELD IF NOT EXISTS is_improvised ON draft_tree_node TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS sort_order ON draft_tree_node TYPE int DEFAULT 0;
DEFINE FIELD IF NOT EXISTS created_at ON draft_tree_node TYPE datetime DEFAULT time::now();

-- Picks/bans within a tree node
DEFINE TABLE IF NOT EXISTS tree_node_action SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS node ON tree_node_action TYPE record<draft_tree_node>;
DEFINE FIELD IF NOT EXISTS phase ON tree_node_action TYPE string;
DEFINE FIELD IF NOT EXISTS side ON tree_node_action TYPE string;
DEFINE FIELD IF NOT EXISTS champion ON tree_node_action TYPE string;
DEFINE FIELD IF NOT EXISTS `order` ON tree_node_action TYPE int;
DEFINE FIELD IF NOT EXISTS comment ON tree_node_action TYPE option<string>;

-- Ban priority list
DEFINE TABLE IF NOT EXISTS ban_priority SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON ban_priority TYPE record<team>;
DEFINE FIELD IF NOT EXISTS champion ON ban_priority TYPE string;
DEFINE FIELD IF NOT EXISTS rank ON ban_priority TYPE int;
DEFINE FIELD IF NOT EXISTS reason ON ban_priority TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_at ON ban_priority TYPE datetime DEFAULT time::now();

-- Opponents
DEFINE TABLE IF NOT EXISTS opponent SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS name ON opponent TYPE string;
DEFINE FIELD IF NOT EXISTS team ON opponent TYPE record<team>;
DEFINE FIELD IF NOT EXISTS notes ON opponent TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_at ON opponent TYPE datetime DEFAULT time::now();

-- Opponent players (5 per opponent)
DEFINE TABLE IF NOT EXISTS opponent_player SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS opponent ON opponent_player TYPE record<opponent>;
DEFINE FIELD IF NOT EXISTS name ON opponent_player TYPE string;
DEFINE FIELD IF NOT EXISTS role ON opponent_player TYPE string;
DEFINE FIELD IF NOT EXISTS riot_puuid ON opponent_player TYPE option<string>;
DEFINE FIELD IF NOT EXISTS riot_summoner_name ON opponent_player TYPE option<string>;
DEFINE FIELD IF NOT EXISTS recent_champions ON opponent_player TYPE array<string> DEFAULT [];
DEFINE FIELD IF NOT EXISTS notes ON opponent_player TYPE option<string>;
DEFINE FIELD IF NOT EXISTS last_fetched ON opponent_player TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS mastery_data_json ON opponent_player TYPE option<string>;
DEFINE FIELD IF NOT EXISTS role_distribution_json ON opponent_player TYPE option<string>;

-- Series (best-of sets)
DEFINE TABLE IF NOT EXISTS series SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS name ON series TYPE string;
DEFINE FIELD IF NOT EXISTS team ON series TYPE record<team>;
DEFINE FIELD IF NOT EXISTS opponent_id ON series TYPE option<record<opponent>>;
DEFINE FIELD IF NOT EXISTS opponent_name ON series TYPE option<string>;
DEFINE FIELD IF NOT EXISTS format ON series TYPE string DEFAULT 'bo1';
DEFINE FIELD IF NOT EXISTS is_fearless ON series TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS notes ON series TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_by ON series TYPE record<user>;
DEFINE FIELD IF NOT EXISTS created_at ON series TYPE datetime DEFAULT time::now();

-- Action items (from post-game reviews)
DEFINE TABLE IF NOT EXISTS action_item SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON action_item TYPE record<team>;
DEFINE FIELD IF NOT EXISTS source_review ON action_item TYPE option<record<post_game_learning>>;
DEFINE FIELD IF NOT EXISTS text ON action_item TYPE string;
DEFINE FIELD IF NOT EXISTS status ON action_item TYPE string DEFAULT 'open';
DEFINE FIELD IF NOT EXISTS assigned_to ON action_item TYPE option<string>;
-- Due date as a calendar day, YYYY-MM-DD (no time zone; checked in db.rs).
DEFINE FIELD IF NOT EXISTS due ON action_item TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_at ON action_item TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS resolved_at ON action_item TYPE option<datetime>;

-- Team notes (shared notebook)
DEFINE TABLE IF NOT EXISTS team_note SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON team_note TYPE record<team>;
DEFINE FIELD IF NOT EXISTS author ON team_note TYPE record<user>;
DEFINE FIELD IF NOT EXISTS author_name ON team_note TYPE string DEFAULT '';
DEFINE FIELD IF NOT EXISTS content ON team_note TYPE string;
DEFINE FIELD IF NOT EXISTS pinned ON team_note TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS created_at ON team_note TYPE datetime DEFAULT time::now();
-- M5: every member edits notes, with Undo. An edit keeps the text it
-- replaced; a delete only marks the row (purged a day later), so both can be
-- undone from any session.
DEFINE FIELD IF NOT EXISTS previous_content ON team_note TYPE option<string>;
DEFINE FIELD IF NOT EXISTS edited_at ON team_note TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS edited_by_name ON team_note TYPE option<string>;
DEFINE FIELD IF NOT EXISTS deleted_at ON team_note TYPE option<datetime>;

-- Checklist templates (reusable per team)
DEFINE TABLE IF NOT EXISTS checklist_template SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON checklist_template TYPE record<team>;
DEFINE FIELD IF NOT EXISTS name ON checklist_template TYPE string;
DEFINE FIELD IF NOT EXISTS items ON checklist_template TYPE array<string> DEFAULT [];
DEFINE FIELD IF NOT EXISTS created_at ON checklist_template TYPE datetime DEFAULT time::now();

-- Checklist instances (per-game)
DEFINE TABLE IF NOT EXISTS checklist_instance SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON checklist_instance TYPE record<team>;
DEFINE FIELD IF NOT EXISTS game_plan_id ON checklist_instance TYPE option<record<game_plan>>;
DEFINE FIELD IF NOT EXISTS template_id ON checklist_instance TYPE option<record<checklist_template>>;
DEFINE FIELD IF NOT EXISTS items ON checklist_instance TYPE array<string> DEFAULT [];
DEFINE FIELD IF NOT EXISTS checked ON checklist_instance TYPE array<bool> DEFAULT [];
DEFINE FIELD IF NOT EXISTS created_at ON checklist_instance TYPE datetime DEFAULT time::now();

-- Sessions (tower-sessions via SurrealSessionStore). `data` is the
-- MessagePack record; `expires_at` (unix seconds) is written on every save
-- so expired rows can be purged without decoding them.
DEFINE TABLE IF NOT EXISTS sessions SCHEMALESS;
DEFINE INDEX IF NOT EXISTS sessions_expires_at ON sessions FIELDS expires_at;

-- Closed-beta invite codes (M1). Registration consumes one use atomically.
DEFINE TABLE IF NOT EXISTS invite SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS code ON invite TYPE string;
DEFINE FIELD IF NOT EXISTS created_by ON invite TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS created_at ON invite TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS max_uses ON invite TYPE int DEFAULT 1 ASSERT $value >= 1;
DEFINE FIELD IF NOT EXISTS uses ON invite TYPE int DEFAULT 0 ASSERT $value >= 0;
DEFINE FIELD IF NOT EXISTS expires_at ON invite TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS disabled ON invite TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS note ON invite TYPE option<string>;
-- Team-bound invites (polish pass, migration 15): registering with such a
-- code puts the account in this team, a member not placed yet, at `position`
-- if set. Deleted with the team.
DEFINE FIELD IF NOT EXISTS team ON invite TYPE option<record<team>>;
DEFINE FIELD IF NOT EXISTS position ON invite TYPE option<string>
  ASSERT $value = NONE OR $value IN ['top', 'jungle', 'mid', 'bot', 'support'];
DEFINE INDEX IF NOT EXISTS invite_code_unique ON invite FIELDS code UNIQUE;
DEFINE INDEX IF NOT EXISTS invite_team ON invite FIELDS team;

-- Ranked snapshots
DEFINE TABLE IF NOT EXISTS ranked_snapshot SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS user ON ranked_snapshot TYPE record<user>;
DEFINE FIELD IF NOT EXISTS queue_type ON ranked_snapshot TYPE string;
DEFINE FIELD IF NOT EXISTS tier ON ranked_snapshot TYPE string;
DEFINE FIELD IF NOT EXISTS division ON ranked_snapshot TYPE string;
DEFINE FIELD IF NOT EXISTS lp ON ranked_snapshot TYPE int;
DEFINE FIELD IF NOT EXISTS wins ON ranked_snapshot TYPE int;
DEFINE FIELD IF NOT EXISTS losses ON ranked_snapshot TYPE int;
DEFINE FIELD IF NOT EXISTS snapshotted_at ON ranked_snapshot TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS ranked_snapshot_user_queue ON ranked_snapshot FIELDS user, queue_type;
-- The nightly retention task (M141) deletes snapshots by this time.
DEFINE INDEX IF NOT EXISTS ranked_snapshot_snapshotted_at ON ranked_snapshot FIELDS snapshotted_at;

-- Match detail cache (full 10-player scoreboard data)
DEFINE TABLE IF NOT EXISTS match_detail SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS match_id ON match_detail TYPE string;
DEFINE FIELD IF NOT EXISTS participants_json ON match_detail TYPE string;
DEFINE FIELD IF NOT EXISTS game_duration ON match_detail TYPE int;
DEFINE FIELD IF NOT EXISTS game_mode ON match_detail TYPE option<string>;
DEFINE FIELD IF NOT EXISTS fetched_at ON match_detail TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS match_detail_match_id ON match_detail FIELDS match_id UNIQUE;
-- The nightly retention task (M11) deletes cached games by this time.
DEFINE INDEX IF NOT EXISTS match_detail_fetched_at ON match_detail FIELDS fetched_at;
-- M149: the importer version that wrote the timeline (NONE = version 1, before
-- positions and purchases were kept), and the version whose admin re-import
-- found the game missing at Riot (not asked for again).
DEFINE FIELD IF NOT EXISTS timeline_version ON match_detail TYPE option<int>;
DEFINE FIELD IF NOT EXISTS timeline_reimport_failed ON match_detail TYPE option<int>;

-- Match timeline events cache
DEFINE TABLE IF NOT EXISTS match_timeline_event SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS match_id ON match_timeline_event TYPE string;
DEFINE FIELD IF NOT EXISTS timestamp_ms ON match_timeline_event TYPE int;
DEFINE FIELD IF NOT EXISTS event_type ON match_timeline_event TYPE string;
DEFINE FIELD IF NOT EXISTS team_id ON match_timeline_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS killer_participant_id ON match_timeline_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS victim_participant_id ON match_timeline_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS monster_type ON match_timeline_event TYPE option<string>;
DEFINE FIELD IF NOT EXISTS monster_sub_type ON match_timeline_event TYPE option<string>;
DEFINE FIELD IF NOT EXISTS building_type ON match_timeline_event TYPE option<string>;
DEFINE FIELD IF NOT EXISTS is_first_blood ON match_timeline_event TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS multi_kill_length ON match_timeline_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS is_teamfight ON match_timeline_event TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS involved_participants ON match_timeline_event TYPE option<string>;
-- M149: the buyer of an ITEM_PURCHASED or the creator of a WARD_PLACED, the
-- purchased item, and Riot's map position (kills, buildings, elite monsters).
DEFINE FIELD IF NOT EXISTS participant_id ON match_timeline_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS item_id ON match_timeline_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS position_x ON match_timeline_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS position_y ON match_timeline_event TYPE option<int>;
DEFINE INDEX IF NOT EXISTS timeline_match_id ON match_timeline_event FIELDS match_id;

-- Personal Learnings (Phase 14) — user-scoped, NOT team-scoped
DEFINE TABLE IF NOT EXISTS personal_learning SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS user ON personal_learning TYPE record<user>;
DEFINE FIELD IF NOT EXISTS title ON personal_learning TYPE string;
DEFINE FIELD IF NOT EXISTS learning_type ON personal_learning TYPE string;
DEFINE FIELD IF NOT EXISTS champion ON personal_learning TYPE option<string>;
DEFINE FIELD IF NOT EXISTS opponent ON personal_learning TYPE option<string>;
DEFINE FIELD IF NOT EXISTS what_happened ON personal_learning TYPE string;
DEFINE FIELD IF NOT EXISTS what_i_learned ON personal_learning TYPE string;
DEFINE FIELD IF NOT EXISTS next_time ON personal_learning TYPE string;
DEFINE FIELD IF NOT EXISTS tags ON personal_learning TYPE array<string> DEFAULT [];
DEFINE FIELD IF NOT EXISTS win_loss ON personal_learning TYPE option<string>;
DEFINE FIELD IF NOT EXISTS match_riot_id ON personal_learning TYPE option<string>;
DEFINE FIELD IF NOT EXISTS game_timestamp_ms ON personal_learning TYPE option<int>;
DEFINE FIELD IF NOT EXISTS event_name ON personal_learning TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_at ON personal_learning TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS personal_learning_user ON personal_learning FIELDS user;

-- Personal Goals (Phase 15) — one active goal per type per user (D-08).
DEFINE TABLE IF NOT EXISTS personal_goal SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS user ON personal_goal TYPE record<user>;
DEFINE FIELD IF NOT EXISTS goal_type ON personal_goal TYPE string;
DEFINE FIELD IF NOT EXISTS target_value ON personal_goal TYPE string;
DEFINE FIELD IF NOT EXISTS created_at ON personal_goal TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS updated_at ON personal_goal TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS personal_goal_user_type ON personal_goal FIELDS user, goal_type UNIQUE;

-- Bug reports (Phase 19 D-02, M7 v2): captured by the widget, triaged on
-- /admin/bugs, exported to docs/inbox/bug-reports.md on server start.
DEFINE TABLE IF NOT EXISTS bug_report SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS user ON bug_report TYPE record<user>;
DEFINE FIELD IF NOT EXISTS page_url ON bug_report TYPE string;
DEFINE FIELD IF NOT EXISTS element_label ON bug_report TYPE string;
DEFINE FIELD IF NOT EXISTS description ON bug_report TYPE string;
DEFINE FIELD IF NOT EXISTS category ON bug_report TYPE string
  ASSERT $value IN ['bug', 'wishlist'];
DEFINE FIELD IF NOT EXISTS viewport_w ON bug_report TYPE option<int>;
DEFINE FIELD IF NOT EXISTS viewport_h ON bug_report TYPE option<int>;
DEFINE FIELD IF NOT EXISTS created_at ON bug_report TYPE datetime DEFAULT time::now();
-- status: tightened to new/triaged/planned/fixed/wont_fix by migration
-- `bug_report_statuses_v2` (M7).
DEFINE FIELD IF NOT EXISTS status ON bug_report TYPE string DEFAULT 'new';
DEFINE INDEX IF NOT EXISTS bug_report_status_created
  ON bug_report FIELDS status, created_at;

-- Data Dragon (M6): the last good copy of the champion list, so a cold
-- start without network still has champion data, and detected patch changes.
DEFINE TABLE IF NOT EXISTS ddragon_cache SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS version ON ddragon_cache TYPE string;
DEFINE FIELD IF NOT EXISTS champions_json ON ddragon_cache TYPE string;
DEFINE FIELD IF NOT EXISTS fetched_at ON ddragon_cache TYPE datetime DEFAULT time::now();
DEFINE TABLE IF NOT EXISTS patch_change SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS old_version ON patch_change TYPE option<string>;
DEFINE FIELD IF NOT EXISTS new_version ON patch_change TYPE string;
DEFINE FIELD IF NOT EXISTS detected_at ON patch_change TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS patch_change_detected_at ON patch_change FIELDS detected_at;

-- Sand Table (M6): storage only, no UI yet. A replay is a team's imported
-- copy of one match timeline (src/server/sand_table.rs); frames hold every
-- participant per minute, events the positioned moments. Boards are saved as
-- numbered versions of a scene document.
DEFINE TABLE IF NOT EXISTS replay SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON replay TYPE record<team>;
DEFINE FIELD IF NOT EXISTS match_id ON replay TYPE string;
DEFINE FIELD IF NOT EXISTS patch ON replay TYPE option<string>;
DEFINE FIELD IF NOT EXISTS imported_at ON replay TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS source ON replay TYPE string ASSERT $value IN ['riot_timeline'];
DEFINE FIELD IF NOT EXISTS frame_interval_ms ON replay TYPE int;
DEFINE FIELD IF NOT EXISTS participants ON replay TYPE array<object> DEFAULT [];
DEFINE FIELD IF NOT EXISTS participants[*].participant_id ON replay TYPE int;
DEFINE FIELD IF NOT EXISTS participants[*].puuid ON replay TYPE option<string>;
DEFINE FIELD IF NOT EXISTS participants[*].team_id ON replay TYPE int;
DEFINE INDEX IF NOT EXISTS replay_team_match ON replay FIELDS team, match_id UNIQUE;

DEFINE TABLE IF NOT EXISTS replay_frame SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS replay ON replay_frame TYPE record<replay>;
DEFINE FIELD IF NOT EXISTS t_ms ON replay_frame TYPE int;
DEFINE FIELD IF NOT EXISTS participants ON replay_frame TYPE array<object> DEFAULT [];
DEFINE FIELD IF NOT EXISTS participants[*].participant_id ON replay_frame TYPE int;
DEFINE FIELD IF NOT EXISTS participants[*].x ON replay_frame TYPE int;
DEFINE FIELD IF NOT EXISTS participants[*].y ON replay_frame TYPE int;
DEFINE FIELD IF NOT EXISTS participants[*].gold ON replay_frame TYPE int;
DEFINE FIELD IF NOT EXISTS participants[*].current_gold ON replay_frame TYPE int;
DEFINE FIELD IF NOT EXISTS participants[*].xp ON replay_frame TYPE int;
DEFINE FIELD IF NOT EXISTS participants[*].cs ON replay_frame TYPE int;
DEFINE FIELD IF NOT EXISTS participants[*].level ON replay_frame TYPE int;
DEFINE FIELD IF NOT EXISTS participants[*].alive ON replay_frame TYPE bool;
DEFINE INDEX IF NOT EXISTS replay_frame_replay ON replay_frame FIELDS replay, t_ms;

DEFINE TABLE IF NOT EXISTS replay_event SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS replay ON replay_event TYPE record<replay>;
DEFINE FIELD IF NOT EXISTS seq ON replay_event TYPE int;
DEFINE FIELD IF NOT EXISTS t_ms ON replay_event TYPE int;
DEFINE FIELD IF NOT EXISTS kind ON replay_event TYPE string;
DEFINE FIELD IF NOT EXISTS x ON replay_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS y ON replay_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS participants ON replay_event TYPE array<int> DEFAULT [];
DEFINE FIELD IF NOT EXISTS team_id ON replay_event TYPE option<int>;
DEFINE FIELD IF NOT EXISTS meta ON replay_event TYPE object FLEXIBLE DEFAULT {};
DEFINE INDEX IF NOT EXISTS replay_event_replay ON replay_event FIELDS replay, seq;

DEFINE TABLE IF NOT EXISTS board SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON board TYPE record<team>;
DEFINE FIELD IF NOT EXISTS name ON board TYPE string;
DEFINE FIELD IF NOT EXISTS created_by ON board TYPE record<user>;
DEFINE FIELD IF NOT EXISTS created_at ON board TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS updated_at ON board TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS board_team ON board FIELDS team;

DEFINE TABLE IF NOT EXISTS board_version SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS board ON board_version TYPE record<board>;
DEFINE FIELD IF NOT EXISTS version ON board_version TYPE int;
DEFINE FIELD IF NOT EXISTS scene ON board_version TYPE object FLEXIBLE;
DEFINE FIELD IF NOT EXISTS author ON board_version TYPE record<user>;
DEFINE FIELD IF NOT EXISTS created_at ON board_version TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS board_version_unique ON board_version FIELDS board, version UNIQUE;

-- Record links (M6). These fields held record IDs as strings before M6;
-- migration 5 converted existing values and tightened the types above.
-- action_item.assigned_to stays a string: it holds the assignee's username as
-- picked on the page, not a record ID.
DEFINE INDEX IF NOT EXISTS draft_series ON draft FIELDS series_id;
DEFINE INDEX IF NOT EXISTS game_plan_draft ON game_plan FIELDS draft;
DEFINE INDEX IF NOT EXISTS post_game_learning_plan ON post_game_learning FIELDS game_plan_id;
DEFINE INDEX IF NOT EXISTS checklist_instance_plan ON checklist_instance FIELDS game_plan_id;
-- M159: match stamps (Match Day counts the work made for a match).
DEFINE INDEX IF NOT EXISTS draft_scheduled_match ON draft FIELDS scheduled_match;
DEFINE INDEX IF NOT EXISTS game_plan_scheduled_match ON game_plan FIELDS scheduled_match;
DEFINE INDEX IF NOT EXISTS post_game_learning_scheduled_match ON post_game_learning FIELDS scheduled_match;

-- Indexes on the scope fields that tenant-scoped reads filter on (M6).
-- Plain (non-unique) indexes are safe to add to an existing database here.
DEFINE INDEX IF NOT EXISTS team_member_team ON team_member FIELDS team;
-- team_member.user has a UNIQUE index (one team per user), added by
-- migration 6 after it resolved legacy multi-memberships.
DEFINE INDEX IF NOT EXISTS join_request_team ON join_request FIELDS team;
DEFINE INDEX IF NOT EXISTS join_request_user ON join_request FIELDS user;
DEFINE INDEX IF NOT EXISTS match_team ON match FIELDS team_id;
DEFINE INDEX IF NOT EXISTS player_match_user ON player_match FIELDS user;
DEFINE INDEX IF NOT EXISTS player_match_match ON player_match FIELDS match;
DEFINE INDEX IF NOT EXISTS draft_team ON draft FIELDS team;
DEFINE INDEX IF NOT EXISTS draft_action_draft ON draft_action FIELDS draft;
DEFINE INDEX IF NOT EXISTS game_plan_team ON game_plan FIELDS team;
DEFINE INDEX IF NOT EXISTS post_game_learning_team ON post_game_learning FIELDS team;
DEFINE INDEX IF NOT EXISTS champion_pool_user ON champion_pool FIELDS user;
DEFINE INDEX IF NOT EXISTS champion_note_user ON champion_note FIELDS user;
DEFINE INDEX IF NOT EXISTS draft_tree_team ON draft_tree FIELDS team;
DEFINE INDEX IF NOT EXISTS draft_tree_node_tree ON draft_tree_node FIELDS tree;
DEFINE INDEX IF NOT EXISTS draft_tree_node_parent ON draft_tree_node FIELDS parent;
DEFINE INDEX IF NOT EXISTS tree_node_action_node ON tree_node_action FIELDS node;
DEFINE INDEX IF NOT EXISTS ban_priority_team ON ban_priority FIELDS team;
DEFINE INDEX IF NOT EXISTS opponent_team ON opponent FIELDS team;
DEFINE INDEX IF NOT EXISTS opponent_player_opponent ON opponent_player FIELDS opponent;
DEFINE INDEX IF NOT EXISTS series_team ON series FIELDS team;
DEFINE INDEX IF NOT EXISTS action_item_team ON action_item FIELDS team;
DEFINE INDEX IF NOT EXISTS team_note_team ON team_note FIELDS team;
DEFINE INDEX IF NOT EXISTS checklist_template_team ON checklist_template FIELDS team;
DEFINE INDEX IF NOT EXISTS checklist_instance_team ON checklist_instance FIELDS team;
DEFINE INDEX IF NOT EXISTS bug_report_user ON bug_report FIELDS user;

-- Draft Graph (M4). The trait table is global (read by every signed-in
-- user, written by admins); one row per Data Dragon champion id, keyed by
-- that id (champion_trait:Ahri). Defaults come from
-- src/server/graph/champion_traits.csv (server::graph::traits::sync); the
-- vocabularies below must match models::graph.
DEFINE TABLE IF NOT EXISTS champion_trait SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS champion ON champion_trait TYPE string;
DEFINE FIELD IF NOT EXISTS roles ON champion_trait TYPE array<string> ASSERT array::len($value) > 0 AND $value ALLINSIDE ['top', 'jungle', 'mid', 'bot', 'support'];
DEFINE FIELD IF NOT EXISTS damage_type ON champion_trait TYPE string ASSERT $value IN ['physical', 'magic', 'mixed', 'true_heavy'];
DEFINE FIELD IF NOT EXISTS damage_profile ON champion_trait TYPE string ASSERT $value IN ['burst', 'sustained', 'poke', 'hybrid'];
DEFINE FIELD IF NOT EXISTS range_class ON champion_trait TYPE string ASSERT $value IN ['melee', 'short', 'long'];
DEFINE FIELD IF NOT EXISTS engage ON champion_trait TYPE string ASSERT $value IN ['none', 'conditional', 'hard'];
DEFINE FIELD IF NOT EXISTS disengage ON champion_trait TYPE string ASSERT $value IN ['none', 'some', 'strong'];
DEFINE FIELD IF NOT EXISTS peel ON champion_trait TYPE string ASSERT $value IN ['none', 'some', 'strong'];
DEFINE FIELD IF NOT EXISTS frontline ON champion_trait TYPE string ASSERT $value IN ['none', 'some', 'strong'];
DEFINE FIELD IF NOT EXISTS cc ON champion_trait TYPE string ASSERT $value IN ['none', 'light', 'medium', 'heavy'];
DEFINE FIELD IF NOT EXISTS wave_clear ON champion_trait TYPE string ASSERT $value IN ['weak', 'ok', 'strong'];
DEFINE FIELD IF NOT EXISTS scaling ON champion_trait TYPE string ASSERT $value IN ['early', 'mid', 'late', 'flat'];
DEFINE FIELD IF NOT EXISTS mobility ON champion_trait TYPE string ASSERT $value IN ['low', 'medium', 'high'];
DEFINE FIELD IF NOT EXISTS styles ON champion_trait TYPE array<string> ASSERT $value ALLINSIDE ['poke', 'dive', 'pick', 'split_push', 'teamfight', 'protect_the_carry', 'skirmish', 'siege', 'front_to_back', 'wombo'];
DEFINE FIELD IF NOT EXISTS confidence ON champion_trait TYPE string ASSERT $value IN ['normal', 'low'];
DEFINE FIELD IF NOT EXISTS source ON champion_trait TYPE string ASSERT $value IN ['default', 'maintainer'];
DEFINE FIELD IF NOT EXISTS edited_by ON champion_trait TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS edited_by_name ON champion_trait TYPE option<string>;
DEFINE FIELD IF NOT EXISTS edited_at ON champion_trait TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS reviewed_for_patch ON champion_trait TYPE option<string>;

-- What a team knows about a pair of champions (team-scoped). For a counter,
-- a beats b; synergies are stored with a < b.
DEFINE TABLE IF NOT EXISTS team_relation SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON team_relation TYPE record<team>;
DEFINE FIELD IF NOT EXISTS a ON team_relation TYPE string;
DEFINE FIELD IF NOT EXISTS b ON team_relation TYPE string;
DEFINE FIELD IF NOT EXISTS kind ON team_relation TYPE string ASSERT $value IN ['synergy', 'counter'];
DEFINE FIELD IF NOT EXISTS weight ON team_relation TYPE int ASSERT $value >= 1 AND $value <= 3;
DEFINE FIELD IF NOT EXISTS reason ON team_relation TYPE string;
DEFINE FIELD IF NOT EXISTS author ON team_relation TYPE record<user>;
DEFINE FIELD IF NOT EXISTS author_name ON team_relation TYPE string;
DEFINE FIELD IF NOT EXISTS created_at ON team_relation TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS team_relation_team ON team_relation FIELDS team;

-- Match Day (M5): the team's next scrim or match, entered by a member.
-- starts_at is UTC (the browser converts from local time); the brief is
-- marked read per member.
DEFINE TABLE IF NOT EXISTS scheduled_match SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON scheduled_match TYPE record<team>;
DEFINE FIELD IF NOT EXISTS starts_at ON scheduled_match TYPE datetime;
DEFINE FIELD IF NOT EXISTS kind ON scheduled_match TYPE string ASSERT $value IN ['scrim', 'match'];
DEFINE FIELD IF NOT EXISTS format ON scheduled_match TYPE string ASSERT $value IN ['bo1', 'bo3', 'bo5'];
DEFINE FIELD IF NOT EXISTS opponent ON scheduled_match TYPE option<record<opponent>>;
DEFINE FIELD IF NOT EXISTS notes ON scheduled_match TYPE option<string>;
DEFINE FIELD IF NOT EXISTS brief_read_by ON scheduled_match TYPE array<record<user>> DEFAULT [];
DEFINE FIELD IF NOT EXISTS created_by ON scheduled_match TYPE record<user>;
DEFINE FIELD IF NOT EXISTS created_at ON scheduled_match TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS updated_at ON scheduled_match TYPE datetime DEFAULT time::now();
-- M159: the best-of series this match is played as (Bo3/Bo5 only).
DEFINE FIELD IF NOT EXISTS series ON scheduled_match TYPE option<record<series>>;
DEFINE INDEX IF NOT EXISTS scheduled_match_team ON scheduled_match FIELDS team, starts_at;

-- Share links (M5): a read-only link to one game plan, review or player
-- card, readable without signing in while it is neither revoked nor
-- expired. The token is the only secret; the row is team data.
DEFINE TABLE IF NOT EXISTS share_link SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS token ON share_link TYPE string;
DEFINE FIELD IF NOT EXISTS team ON share_link TYPE record<team>;
DEFINE FIELD IF NOT EXISTS kind ON share_link TYPE string ASSERT $value IN ['game_plan', 'review', 'player'];
DEFINE FIELD IF NOT EXISTS target ON share_link TYPE record<game_plan | post_game_learning | user>;
DEFINE FIELD IF NOT EXISTS created_by ON share_link TYPE record<user>;
DEFINE FIELD IF NOT EXISTS created_at ON share_link TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS expires_at ON share_link TYPE datetime;
DEFINE FIELD IF NOT EXISTS revoked ON share_link TYPE bool DEFAULT false;
DEFINE INDEX IF NOT EXISTS share_link_token ON share_link FIELDS token UNIQUE;
DEFINE INDEX IF NOT EXISTS share_link_team ON share_link FIELDS team;

-- ===========================================================================
-- Community loop (M7): bug reports v2, surveys, what-next board, the
-- transparency ledger and admin-approved site texts. All global tables (no
-- team scope); user-scoped rows (survey_prompt, proposal_vote) link the user.
-- Field names avoid SurrealQL words (`on_board`, `choices`, `seed_key`).
-- ===========================================================================

-- Micro-surveys. A survey is one question written by an admin; it can go
-- live only while `approved_hash` equals `wording_hash` (the exact wording
-- an admin approved). A survey_prompt is one user's delivery and answer.
DEFINE TABLE IF NOT EXISTS survey SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS seed_key ON survey TYPE option<string>;
DEFINE FIELD IF NOT EXISTS question ON survey TYPE string
  ASSERT string::len($value) >= 1 AND string::len($value) <= 200;
DEFINE FIELD IF NOT EXISTS kind ON survey TYPE string
  ASSERT $value IN ['single_choice', 'scale', 'short_text'];
DEFINE FIELD IF NOT EXISTS choices ON survey TYPE array<string> DEFAULT []
  ASSERT array::len($value) <= 5;
DEFINE FIELD IF NOT EXISTS scale_low_label ON survey TYPE option<string>;
DEFINE FIELD IF NOT EXISTS scale_high_label ON survey TYPE option<string>;
DEFINE FIELD IF NOT EXISTS trigger ON survey TYPE string
  ASSERT $value IN ['draft_saved_3', 'review_saved', 'patch_changed', 'what_next_visit'];
DEFINE FIELD IF NOT EXISTS status ON survey TYPE string DEFAULT 'draft'
  ASSERT $value IN ['draft', 'approved', 'live', 'paused', 'closed'];
DEFINE FIELD IF NOT EXISTS wording_hash ON survey TYPE string;
DEFINE FIELD IF NOT EXISTS approved_hash ON survey TYPE option<string>;
DEFINE FIELD IF NOT EXISTS approved_by ON survey TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS approved_at ON survey TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS note ON survey TYPE option<string>;
DEFINE FIELD IF NOT EXISTS created_by ON survey TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS created_at ON survey TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS updated_by ON survey TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS updated_at ON survey TYPE option<datetime>;

DEFINE TABLE IF NOT EXISTS survey_prompt SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS user ON survey_prompt TYPE record<user>;
DEFINE FIELD IF NOT EXISTS survey ON survey_prompt TYPE record<survey>;
-- '' for one-time surveys; the patch version for `patch_changed`.
DEFINE FIELD IF NOT EXISTS occurrence ON survey_prompt TYPE string DEFAULT '';
DEFINE FIELD IF NOT EXISTS state ON survey_prompt TYPE string DEFAULT 'pending'
  ASSERT $value IN ['pending', 'shown', 'answered', 'dismissed', 'expired'];
DEFINE FIELD IF NOT EXISTS created_at ON survey_prompt TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS shown_at ON survey_prompt TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS closed_at ON survey_prompt TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS answer_choice ON survey_prompt TYPE option<int>
  ASSERT $value = NONE OR ($value >= 0 AND $value <= 4);
DEFINE FIELD IF NOT EXISTS answer_scale ON survey_prompt TYPE option<int>
  ASSERT $value = NONE OR ($value >= 1 AND $value <= 5);
DEFINE FIELD IF NOT EXISTS answer_text ON survey_prompt TYPE option<string>
  ASSERT $value = NONE OR string::len($value) <= 500;
-- The wording the user was shown (results are grouped by it).
DEFINE FIELD IF NOT EXISTS answer_hash ON survey_prompt TYPE option<string>;

-- What-next board. Proposals are admin-written and shown to users only
-- once published (and not in `draft`); a vote is one user's vote on one
-- proposal (UNIQUE pair). Counts are computed, never stored.
DEFINE TABLE IF NOT EXISTS proposal SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS seed_key ON proposal TYPE option<string>;
DEFINE FIELD IF NOT EXISTS title ON proposal TYPE string
  ASSERT string::len($value) >= 1 AND string::len($value) <= 100;
DEFINE FIELD IF NOT EXISTS summary ON proposal TYPE string DEFAULT ''
  ASSERT string::len($value) <= 1000;
DEFINE FIELD IF NOT EXISTS status ON proposal TYPE string DEFAULT 'draft'
  ASSERT $value IN ['draft', 'proposed', 'planned', 'building', 'shipped', 'declined'];
DEFINE FIELD IF NOT EXISTS status_note ON proposal TYPE option<string>
  ASSERT $value = NONE OR string::len($value) <= 600;
DEFINE FIELD IF NOT EXISTS shipped_in ON proposal TYPE option<string>;
DEFINE FIELD IF NOT EXISTS source ON proposal TYPE string DEFAULT 'admin'
  ASSERT $value IN ['mission', 'backlog', 'wishlist', 'admin'];
DEFINE FIELD IF NOT EXISTS published ON proposal TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS published_by ON proposal TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS published_at ON proposal TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS created_by ON proposal TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS created_at ON proposal TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS updated_by ON proposal TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS updated_at ON proposal TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS status_changed_at ON proposal TYPE option<datetime>;

DEFINE TABLE IF NOT EXISTS proposal_vote SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS proposal ON proposal_vote TYPE record<proposal>;
DEFINE FIELD IF NOT EXISTS user ON proposal_vote TYPE record<user>;
DEFINE FIELD IF NOT EXISTS created_at ON proposal_vote TYPE datetime DEFAULT time::now();

-- bug_report v2 fields (after `proposal`, which record<proposal> names).
DEFINE FIELD IF NOT EXISTS on_board ON bug_report TYPE option<bool>;
DEFINE FIELD IF NOT EXISTS public_title ON bug_report TYPE option<string>
  ASSERT $value = NONE OR string::len($value) <= 120;
DEFINE FIELD IF NOT EXISTS public_note ON bug_report TYPE option<string>
  ASSERT $value = NONE OR string::len($value) <= 600;
DEFINE FIELD IF NOT EXISTS admin_note ON bug_report TYPE option<string>;
-- Slug of a CHANGELOG.md entry (validated against the running build).
DEFINE FIELD IF NOT EXISTS fixed_in ON bug_report TYPE option<string>;
DEFINE FIELD IF NOT EXISTS status_changed_at ON bug_report TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS triaged_by ON bug_report TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS updated_at ON bug_report TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS reporter_seen_at ON bug_report TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS proposal ON bug_report TYPE option<record<proposal>>;

-- user: true = never ask survey questions (absent = ask).
DEFINE FIELD IF NOT EXISTS survey_opt_out ON user TYPE option<bool>;
-- user: true = the player card cannot be shared by link (M8; absent = it
-- can). Teammates still see the card inside the app.
DEFINE FIELD IF NOT EXISTS share_card_hidden ON user TYPE option<bool>;

-- Transparency ledger: one row per month (record id ledger_month:⟨YYYY-MM⟩
-- plus a UNIQUE index on `month`). Amounts are euro cents; "to the
-- maintainer" is computed, never stored. Nothing is seeded.
DEFINE TABLE IF NOT EXISTS ledger_month SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS month ON ledger_month TYPE string
  ASSERT string::matches($value, '^[0-9]{4}-(0[1-9]|1[0-2])$');
DEFINE FIELD IF NOT EXISTS support_cents ON ledger_month TYPE int DEFAULT 0
  ASSERT $value >= 0 AND $value <= 100000000;
-- Support is recorded gross; the payment platform's fees are a cost line
-- (polish pass; migration 14 backfills 0 and makes it an int).
DEFINE FIELD IF NOT EXISTS payment_fees_cents ON ledger_month TYPE option<int>;
DEFINE FIELD IF NOT EXISTS hosting_cents ON ledger_month TYPE int DEFAULT 0
  ASSERT $value >= 0 AND $value <= 100000000;
DEFINE FIELD IF NOT EXISTS domain_cents ON ledger_month TYPE int DEFAULT 0
  ASSERT $value >= 0 AND $value <= 100000000;
DEFINE FIELD IF NOT EXISTS ai_tokens_cents ON ledger_month TYPE int DEFAULT 0
  ASSERT $value >= 0 AND $value <= 100000000;
DEFINE FIELD IF NOT EXISTS other_cents ON ledger_month TYPE int DEFAULT 0
  ASSERT $value >= 0 AND $value <= 100000000;
DEFINE FIELD IF NOT EXISTS other_label ON ledger_month TYPE option<string>
  ASSERT $value = NONE OR string::len($value) <= 120;
DEFINE FIELD IF NOT EXISTS note ON ledger_month TYPE option<string>
  ASSERT $value = NONE OR string::len($value) <= 600;
DEFINE FIELD IF NOT EXISTS published ON ledger_month TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS published_at ON ledger_month TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS revised_at ON ledger_month TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS updated_by ON ledger_month TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS updated_at ON ledger_month TYPE option<datetime>;

-- Site texts: public wording an admin must approve before it renders (the
-- money policy, ledger labels, the support sentence). Any edit withdraws
-- the approval. Seeded unapproved by migration `community_seed_content`.
DEFINE TABLE IF NOT EXISTS site_text SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS slug ON site_text TYPE string;
DEFINE FIELD IF NOT EXISTS body ON site_text TYPE string
  ASSERT string::len($value) <= 3000;
DEFINE FIELD IF NOT EXISTS approved ON site_text TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS approved_by ON site_text TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS approved_at ON site_text TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS updated_by ON site_text TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS updated_at ON site_text TYPE option<datetime>;

DEFINE INDEX IF NOT EXISTS bug_report_board_status ON bug_report FIELDS on_board, status;
DEFINE INDEX IF NOT EXISTS survey_seed_key_unique ON survey FIELDS seed_key UNIQUE;
DEFINE INDEX IF NOT EXISTS survey_trigger_status ON survey FIELDS trigger, status;
DEFINE INDEX IF NOT EXISTS survey_prompt_user ON survey_prompt FIELDS user;
DEFINE INDEX IF NOT EXISTS survey_prompt_unique ON survey_prompt FIELDS user, survey, occurrence UNIQUE;
DEFINE INDEX IF NOT EXISTS survey_prompt_user_shown ON survey_prompt FIELDS user, shown_at;
DEFINE INDEX IF NOT EXISTS survey_prompt_survey_state ON survey_prompt FIELDS survey, state;
DEFINE INDEX IF NOT EXISTS proposal_seed_key_unique ON proposal FIELDS seed_key UNIQUE;
DEFINE INDEX IF NOT EXISTS proposal_status ON proposal FIELDS published, status;
DEFINE INDEX IF NOT EXISTS proposal_vote_unique ON proposal_vote FIELDS proposal, user UNIQUE;
DEFINE INDEX IF NOT EXISTS proposal_vote_proposal ON proposal_vote FIELDS proposal;
DEFINE INDEX IF NOT EXISTS proposal_vote_user ON proposal_vote FIELDS user;
DEFINE INDEX IF NOT EXISTS ledger_month_unique ON ledger_month FIELDS month UNIQUE;
DEFINE INDEX IF NOT EXISTS ledger_month_published ON ledger_month FIELDS published, month;
DEFINE INDEX IF NOT EXISTS site_text_slug_unique ON site_text FIELDS slug UNIQUE;

-- ===========================================================================
-- Guidance (M9): the welcome, the getting-started checklist, first-use
-- hints, nudges and new-feature introductions. One row per user and key
-- (`welcome`, `checklist`, `hint.*`, `nudge.*`, `intro:<slug>:<route>`):
-- seen_at when the user saw or used it, muted_at when they turned it off.
-- The record id is [user key, key], so a write is an UPSERT that cannot
-- race; the unique index states the rule as well. Personal data: deleted
-- with the account and part of the export.
-- ===========================================================================
DEFINE TABLE IF NOT EXISTS user_guidance SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS user ON user_guidance TYPE record<user>;
DEFINE FIELD IF NOT EXISTS key ON user_guidance TYPE string
  ASSERT string::len($value) > 0 AND string::len($value) <= 160;
DEFINE FIELD IF NOT EXISTS seen_at ON user_guidance TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS muted_at ON user_guidance TYPE option<datetime>;
DEFINE INDEX IF NOT EXISTS user_guidance_unique ON user_guidance FIELDS user, key UNIQUE;

-- The one switch for all guidance (profile, "Guidance"). option<bool> here
-- (NONE = on); migration 13 (user_guidance) backfills true and tightens it
-- to bool DEFAULT true.
DEFINE FIELD IF NOT EXISTS guidance_enabled ON user TYPE option<bool>;
-- When the user was last here, to the hour (polish pass, migration 16): any
-- signed-in request writes last_seen_at at most once an hour and moves the
-- previous value to prev_seen_at, so Match Day can tell a returning visit
-- ("Picking up again?") from a reader who comes every day.
DEFINE FIELD IF NOT EXISTS last_seen_at ON user TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS prev_seen_at ON user TYPE option<datetime>;

-- ===========================================================================
-- Password reset codes (M137 item 5). There is no mailer: an admin mints a
-- one-time code on /admin/resets (or with the `reset-password` command) and
-- hands it to the player, who sets a new password on /auth/reset. Only the
-- SHA-256 hash of the code is stored; a code works once (used_at) and for 15
-- minutes (expires_at). created_by is the admin (NONE for the command).
-- Rows of a deleted account are deleted with it; the admin link moves to the
-- tombstone. Rows expired 30 days ago are purged hourly.
-- ===========================================================================
DEFINE TABLE IF NOT EXISTS password_reset SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS user ON password_reset TYPE record<user>;
DEFINE FIELD IF NOT EXISTS code_hash ON password_reset TYPE string
  ASSERT string::len($value) = 64;
DEFINE FIELD IF NOT EXISTS created_by ON password_reset TYPE option<record<user>>;
DEFINE FIELD IF NOT EXISTS created_at ON password_reset TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS expires_at ON password_reset TYPE datetime;
DEFINE FIELD IF NOT EXISTS used_at ON password_reset TYPE option<datetime>;
DEFINE INDEX IF NOT EXISTS password_reset_user ON password_reset FIELDS user;
DEFINE INDEX IF NOT EXISTS password_reset_code_unique ON password_reset FIELDS code_hash UNIQUE;

-- ===========================================================================
-- Review together (M165): a team reviews one game of a scheduled match in a
-- session. Each member answers four prompts alone, sealed until the reveal;
-- the reveal shows every card at once; the team +1s cards, turns some into
-- proposals, votes, and the facilitator accepts at most three, which close
-- the session into a generated review with owned action items.
-- Ids are SurrealDB's random ids (never ulid(): a time-ordered id would leak
-- write order). Phases past the deadline are computed at read time and the
-- reveal is written lazily (order keys, entries locked), so restarts lose
-- nothing; presence is in memory only and never stored.
-- review_entry.author is stored for every card, the anonymous prompt
-- (off_plan) included, only so the author can export and delete their own
-- words; no team view returns it for off_plan cards.
-- ===========================================================================
DEFINE TABLE IF NOT EXISTS review_session SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS team ON review_session TYPE record<team>;
DEFINE FIELD IF NOT EXISTS scheduled_match ON review_session TYPE option<record<scheduled_match>>;
DEFINE FIELD IF NOT EXISTS series ON review_session TYPE option<record<series>>;
-- Always set (1 for a Bo1), so one session per game is unique.
DEFINE FIELD IF NOT EXISTS game_number ON review_session TYPE int ASSERT $value >= 1 AND $value <= 5;
DEFINE FIELD IF NOT EXISTS match_riot_id ON review_session TYPE option<string>;
DEFINE FIELD IF NOT EXISTS facilitator ON review_session TYPE record<user>;
DEFINE FIELD IF NOT EXISTS phase ON review_session TYPE string DEFAULT 'writing'
  ASSERT $value IN ['writing', 'revealed', 'deciding', 'closed'];
-- When writing ends: 24 h after the match start (or after opening, when that
-- has passed); a timed round moves it earlier, never later than async_closes_at.
DEFINE FIELD IF NOT EXISTS writing_closes_at ON review_session TYPE datetime;
DEFINE FIELD IF NOT EXISTS async_closes_at ON review_session TYPE datetime;
DEFINE FIELD IF NOT EXISTS round_started_at ON review_session TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS opened_at ON review_session TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS revealed_at ON review_session TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS closed_at ON review_session TYPE option<datetime>;
DEFINE FIELD IF NOT EXISTS review ON review_session TYPE option<record<post_game_learning>>;
-- Written at close, team-level only: members with a card, of current members.
DEFINE FIELD IF NOT EXISTS voices ON review_session TYPE option<int>;
DEFINE FIELD IF NOT EXISTS members ON review_session TYPE option<int>;
-- Bumped on every write that changes what a member sees (the poll compares it).
DEFINE FIELD IF NOT EXISTS rev ON review_session TYPE int DEFAULT 0;
DEFINE FIELD IF NOT EXISTS scheduled_match_deleted ON review_session TYPE option<bool>;
DEFINE INDEX IF NOT EXISTS review_session_team ON review_session FIELDS team;
DEFINE INDEX IF NOT EXISTS review_session_review ON review_session FIELDS review;
DEFINE INDEX IF NOT EXISTS review_session_game_unique ON review_session FIELDS scheduled_match, game_number UNIQUE;

DEFINE TABLE IF NOT EXISTS review_entry SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS session ON review_entry TYPE record<review_session>;
DEFINE FIELD IF NOT EXISTS team ON review_entry TYPE record<team>;
DEFINE FIELD IF NOT EXISTS author ON review_entry TYPE record<user>;
DEFINE FIELD IF NOT EXISTS prompt ON review_entry TYPE string
  ASSERT $value IN ['decided', 'to_plan', 'off_plan', 'next_time'];
-- NONE for a pass; otherwise 1 to 280 characters, trimmed (untrusted text).
DEFINE FIELD IF NOT EXISTS text ON review_entry TYPE option<string>
  ASSERT $value = NONE OR (string::len($value) >= 1 AND string::len($value) <= 280);
DEFINE FIELD IF NOT EXISTS passed ON review_entry TYPE bool DEFAULT false;
DEFINE FIELD IF NOT EXISTS cluster ON review_entry TYPE option<record<review_entry>>;
-- Random, written at the reveal: the only order cards are shown in.
DEFINE FIELD IF NOT EXISTS order_key ON review_entry TYPE option<int>;
DEFINE FIELD IF NOT EXISTS updated_at ON review_entry TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS review_entry_session ON review_entry FIELDS session;
DEFINE INDEX IF NOT EXISTS review_entry_team ON review_entry FIELDS team;
DEFINE INDEX IF NOT EXISTS review_entry_author ON review_entry FIELDS author;

DEFINE TABLE IF NOT EXISTS review_proposal SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS session ON review_proposal TYPE record<review_session>;
DEFINE FIELD IF NOT EXISTS team ON review_proposal TYPE record<team>;
DEFINE FIELD IF NOT EXISTS text ON review_proposal TYPE string
  ASSERT string::len($value) >= 1 AND string::len($value) <= 280;
-- The card it was made from; there is deliberately no proposer field.
DEFINE FIELD IF NOT EXISTS source ON review_proposal TYPE option<record<review_entry>>;
DEFINE FIELD IF NOT EXISTS accepted ON review_proposal TYPE bool DEFAULT false;
-- A current member's username, as action_item.assigned_to.
DEFINE FIELD IF NOT EXISTS owner ON review_proposal TYPE option<string>;
DEFINE INDEX IF NOT EXISTS review_proposal_session ON review_proposal FIELDS session;
DEFINE INDEX IF NOT EXISTS review_proposal_team ON review_proposal FIELDS team;

-- +1 on a card and decide votes on proposals. Others see only counts.
DEFINE TABLE IF NOT EXISTS review_vote SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS session ON review_vote TYPE record<review_session>;
DEFINE FIELD IF NOT EXISTS team ON review_vote TYPE record<team>;
DEFINE FIELD IF NOT EXISTS target ON review_vote TYPE record<review_entry | review_proposal>;
DEFINE FIELD IF NOT EXISTS user ON review_vote TYPE record<user>;
DEFINE FIELD IF NOT EXISTS kind ON review_vote TYPE string ASSERT $value IN ['plus_one', 'decide'];
DEFINE FIELD IF NOT EXISTS created_at ON review_vote TYPE datetime DEFAULT time::now();
DEFINE INDEX IF NOT EXISTS review_vote_session ON review_vote FIELDS session;
DEFINE INDEX IF NOT EXISTS review_vote_team ON review_vote FIELDS team;
DEFINE INDEX IF NOT EXISTS review_vote_user ON review_vote FIELDS user;
DEFINE INDEX IF NOT EXISTS review_vote_unique ON review_vote FIELDS target, user, kind UNIQUE;
