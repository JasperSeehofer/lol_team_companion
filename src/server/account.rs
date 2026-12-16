//! Account export and deletion (M8, done item 8).
//!
//! **Export** ([`export_user_data`]): everything stored about one user as a
//! JSON document: the account, the Riot link, the team membership and join
//! requests, the personal pages (pool, champion notes, learnings, goals),
//! synced games and ranked snapshots, notes and pair notes the user wrote,
//! bug reports with the screenshots attached to them (base64 WebP, M149),
//! votes and survey answers, and a list of the team records the
//! user created (kind, id, name, date; their content is the team's). Nothing
//! about other users: no teammates, no admin notes, no password hash.
//!
//! **Deletion** ([`delete_account`]), one transaction:
//! - Personal rows are deleted: the user, the membership, join requests,
//!   pool, champion notes, learnings, goals, ranked snapshots, synced games,
//!   votes, survey prompts and answers, guidance rows (what they saw or
//!   muted), share links to the user's player card, password reset codes.
//! - Records that belong to the team (drafts, trees, series, plans, reviews,
//!   boards, notes, pair notes, the next match, share links) and the global
//!   records admins wrote (surveys, proposals, ledger months, site texts,
//!   champion traits, invites) stay, but every link to the user points at
//!   the tombstone account [`FORMER_MEMBER_ID`] ("Former member"), stored
//!   copies of the username are replaced, action items assigned to the
//!   username are unassigned and the user leaves every "brief read" list.
//! - Bug reports stay, anonymised (owner's decision, 12 October 2026): their
//!   status, the public title and note and the triage history keep the bug
//!   board and "fixed in" links consistent, but they move to the tombstone
//!   and lose what the reporter wrote or sent ([`BUG_REPORT_AUTHOR_FIELDS`]:
//!   text, pointed element, window size, the reporter's read marker). The
//!   export taken before the deletion still holds them in full.
//! - A team leader whose team has other members must hand leadership over
//!   first ([`DbError::Invalid`]). A leader who is the only member deletes
//!   the team with everything it owns.
//! - Sessions are deleted by the caller (`session_store::delete_for_user`)
//!   right after the transaction.
//!
//! [`USER_LINKS`] lists every `record<user>` field of the schema with what
//! deletion does to it; a unit test fails when the schema gains a user link
//! that is not in the list, and the integration tests check that a deleted
//! user leaves no row behind in any of them.

use serde::Deserialize;
use surrealdb::{
    engine::local::Db,
    types::{RecordId, SurrealValue, Value},
    Surreal,
};

use crate::server::db::{check_tx, invariant_lock, record_key, DbError, DbResult};

/// The tombstone account that inherits authorship of team records.
pub const FORMER_MEMBER_ID: &str = "user:former_member";
/// Shown wherever a deleted user's name was.
pub const FORMER_MEMBER_NAME: &str = "Former member";

/// What deletion does with one `record<user>` field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Treatment {
    /// The row is the user's own and is deleted.
    Delete,
    /// The row stays; the link moves to the tombstone account.
    Tombstone,
    /// The row stays, moved to the tombstone account, and loses everything
    /// its author wrote or sent ([`BUG_REPORT_AUTHOR_FIELDS`]): bug reports
    /// (owner's decision, 12 October 2026: kept, anonymised).
    Anonymise,
    /// An array of users; the user is removed from it.
    RemoveFromArray,
    /// `team.created_by` (the leader): refuse while others are in the team,
    /// else delete the team with everything it owns.
    Leader,
}

/// Every `record<user>` field in `schema.surql`: (table, field, treatment).
pub const USER_LINKS: &[(&str, &str, Treatment)] = &[
    ("team", "created_by", Treatment::Leader),
    ("team_member", "user", Treatment::Delete),
    ("join_request", "user", Treatment::Delete),
    ("match", "synced_by", Treatment::Tombstone),
    ("player_match", "user", Treatment::Delete),
    ("draft", "created_by", Treatment::Tombstone),
    ("game_plan", "created_by", Treatment::Tombstone),
    ("post_game_learning", "created_by", Treatment::Tombstone),
    ("champion_pool", "user", Treatment::Delete),
    ("champion_note", "user", Treatment::Delete),
    ("draft_tree", "created_by", Treatment::Tombstone),
    ("series", "created_by", Treatment::Tombstone),
    ("team_note", "author", Treatment::Tombstone),
    ("invite", "created_by", Treatment::Tombstone),
    ("ranked_snapshot", "user", Treatment::Delete),
    ("personal_learning", "user", Treatment::Delete),
    ("personal_goal", "user", Treatment::Delete),
    // Anonymise: the text and browser details are cleared, and the report's
    // screenshot file (ATTACHMENTS_DIR, M141 H2) is deleted in `delete_account`.
    ("bug_report", "user", Treatment::Anonymise),
    ("board", "created_by", Treatment::Tombstone),
    ("board_version", "author", Treatment::Tombstone),
    ("champion_trait", "edited_by", Treatment::Tombstone),
    ("team_relation", "author", Treatment::Tombstone),
    (
        "scheduled_match",
        "brief_read_by",
        Treatment::RemoveFromArray,
    ),
    ("scheduled_match", "created_by", Treatment::Tombstone),
    ("share_link", "created_by", Treatment::Tombstone),
    ("share_link", "target", Treatment::Delete),
    ("survey", "approved_by", Treatment::Tombstone),
    ("survey", "created_by", Treatment::Tombstone),
    ("survey", "updated_by", Treatment::Tombstone),
    ("survey_prompt", "user", Treatment::Delete),
    ("user_guidance", "user", Treatment::Delete),
    ("proposal", "published_by", Treatment::Tombstone),
    ("proposal", "created_by", Treatment::Tombstone),
    ("proposal", "updated_by", Treatment::Tombstone),
    ("proposal_vote", "user", Treatment::Delete),
    ("bug_report", "triaged_by", Treatment::Tombstone),
    ("ledger_month", "updated_by", Treatment::Tombstone),
    ("site_text", "approved_by", Treatment::Tombstone),
    ("site_text", "updated_by", Treatment::Tombstone),
    ("password_reset", "user", Treatment::Delete),
    ("password_reset", "created_by", Treatment::Tombstone),
    // M165 Review together: cards stay with the team under the tombstone
    // (attributed ones then read "Former member"; anonymous ones never
    // showed an author), the facilitator link likewise; votes are the
    // user's own and go (counts drop by one).
    ("review_session", "facilitator", Treatment::Tombstone),
    ("review_entry", "author", Treatment::Tombstone),
    ("review_vote", "user", Treatment::Delete),
];

/// What deletion clears on the user's bug reports: everything the reporter
/// wrote or sent (the text, the element they pointed at, the window size)
/// and the reporter's own read marker. What stays is the page, the category,
/// the date and what admins wrote (status, public title and note, internal
/// note, "fixed in"), so the bug board and its changelog links keep working.
/// Bug reports have no other author field (no name is stored on them).
/// The page stays, but an id in it is cut off ([`BUG_REPORT_PAGES_WITH_IDS`]):
/// a report sent from one's own player card would otherwise name the user.
pub const BUG_REPORT_AUTHOR_FIELDS: &[&str] = &[
    "description",
    "element_label",
    "viewport_w",
    "viewport_h",
    "reporter_seen_at",
];

/// Routes whose path holds an id (a user's player card, a share token, a
/// game): deletion keeps only this prefix of a report's page.
pub const BUG_REPORT_PAGES_WITH_IDS: &[&str] = &["/team/player/", "/s/", "/match/"];

/// The tombstone row. Its email has no `@` and its username key is longer
/// than registration allows, so no registration can collide with it; its
/// password hash is not a valid hash, so no sign-in can succeed.
const ENSURE_TOMBSTONE: &str = "UPSERT user:former_member SET \
     username = 'Former member', \
     username_lc = 'former member (account deleted, tombstone)', \
     email = 'former-member.invalid', \
     password_hash = '!', \
     is_admin = false;";

/// Delete one team and everything it owns (inside a transaction; `$t` is
/// the team record).
const DELETE_TEAM: &str = "\
    LET $drafts = (SELECT VALUE id FROM draft WHERE team = $t); \
    LET $trees = (SELECT VALUE id FROM draft_tree WHERE team = $t); \
    LET $nodes = (SELECT VALUE id FROM draft_tree_node WHERE tree IN $trees); \
    LET $opponents = (SELECT VALUE id FROM opponent WHERE team = $t); \
    LET $replays = (SELECT VALUE id FROM replay WHERE team = $t); \
    LET $boards = (SELECT VALUE id FROM board WHERE team = $t); \
    DELETE draft_action WHERE draft IN $drafts; \
    DELETE draft WHERE id IN $drafts; \
    DELETE tree_node_action WHERE node IN $nodes; \
    DELETE draft_tree_node WHERE id IN $nodes; \
    DELETE draft_tree WHERE id IN $trees; \
    DELETE opponent_player WHERE opponent IN $opponents; \
    DELETE opponent WHERE id IN $opponents; \
    DELETE replay_frame WHERE replay IN $replays; \
    DELETE replay_event WHERE replay IN $replays; \
    DELETE replay WHERE id IN $replays; \
    DELETE board_version WHERE board IN $boards; \
    DELETE board WHERE id IN $boards; \
    DELETE game_plan WHERE team = $t; \
    DELETE review_vote WHERE team = $t; \
    DELETE review_proposal WHERE team = $t; \
    DELETE review_entry WHERE team = $t; \
    DELETE review_session WHERE team = $t; \
    DELETE post_game_learning WHERE team = $t; \
    DELETE action_item WHERE team = $t; \
    DELETE team_note WHERE team = $t; \
    DELETE team_relation WHERE team = $t; \
    DELETE series WHERE team = $t; \
    DELETE ban_priority WHERE team = $t; \
    DELETE checklist_template WHERE team = $t; \
    DELETE checklist_instance WHERE team = $t; \
    DELETE scheduled_match WHERE team = $t; \
    DELETE share_link WHERE team = $t; \
    DELETE invite WHERE team = $t; \
    UPDATE match SET team_id = NONE WHERE team_id = $t; \
    DELETE join_request WHERE team = $t; \
    DELETE team_member WHERE team = $t; \
    DELETE $t;";

/// Everything the account deletion removes or rewrites for user `$u`
/// (username `$name`), after the team question was settled. The two
/// username copies (`team_note.edited_by_name`, `action_item.assigned_to`)
/// are plain strings, so they are rewritten only inside the user's own team:
/// another team may use the same free-text name for someone else.
const DELETE_USER: &str = "\
    LET $tomb = user:former_member; \
    LET $my_teams = (SELECT VALUE team FROM team_member WHERE user = $u); \
    DELETE team_member WHERE user = $u; \
    DELETE join_request WHERE user = $u; \
    DELETE player_match WHERE user = $u; \
    DELETE champion_pool WHERE user = $u; \
    DELETE champion_note WHERE user = $u; \
    DELETE ranked_snapshot WHERE user = $u; \
    DELETE personal_learning WHERE user = $u; \
    DELETE personal_goal WHERE user = $u; \
    DELETE survey_prompt WHERE user = $u; \
    DELETE user_guidance WHERE user = $u; \
    DELETE proposal_vote WHERE user = $u; \
    DELETE review_vote WHERE user = $u; \
    DELETE password_reset WHERE user = $u; \
    DELETE share_link WHERE target = $u; \
    UPDATE match SET synced_by = $tomb WHERE synced_by = $u; \
    UPDATE draft SET created_by = $tomb WHERE created_by = $u; \
    UPDATE game_plan SET created_by = $tomb WHERE created_by = $u; \
    UPDATE post_game_learning SET created_by = $tomb WHERE created_by = $u; \
    UPDATE draft_tree SET created_by = $tomb WHERE created_by = $u; \
    UPDATE series SET created_by = $tomb WHERE created_by = $u; \
    UPDATE team_note SET author = $tomb, author_name = $former WHERE author = $u; \
    UPDATE team_note SET edited_by_name = $former WHERE team IN $my_teams AND edited_by_name = $name; \
    UPDATE invite SET created_by = $tomb WHERE created_by = $u; \
    UPDATE board SET created_by = $tomb WHERE created_by = $u; \
    UPDATE board_version SET author = $tomb WHERE author = $u; \
    UPDATE champion_trait SET edited_by = $tomb, edited_by_name = $former WHERE edited_by = $u; \
    UPDATE team_relation SET author = $tomb, author_name = $former WHERE author = $u; \
    UPDATE scheduled_match SET brief_read_by = array::complement(brief_read_by, [$u]) WHERE $u IN brief_read_by; \
    UPDATE scheduled_match SET created_by = $tomb WHERE created_by = $u; \
    UPDATE share_link SET created_by = $tomb WHERE created_by = $u; \
    UPDATE survey SET approved_by = $tomb WHERE approved_by = $u; \
    UPDATE survey SET created_by = $tomb WHERE created_by = $u; \
    UPDATE survey SET updated_by = $tomb WHERE updated_by = $u; \
    UPDATE proposal SET published_by = $tomb WHERE published_by = $u; \
    UPDATE proposal SET created_by = $tomb WHERE created_by = $u; \
    UPDATE proposal SET updated_by = $tomb WHERE updated_by = $u; \
    UPDATE bug_report SET triaged_by = $tomb WHERE triaged_by = $u; \
    UPDATE bug_report SET user = $tomb, description = $removed, element_label = '', viewport_w = NONE, viewport_h = NONE, reporter_seen_at = NONE, \
        page_url = IF string::starts_with(page_url, '/team/player/') { '/team/player/' } ELSE IF string::starts_with(page_url, '/s/') { '/s/' } ELSE IF string::starts_with(page_url, '/match/') { '/match/' } ELSE { page_url } WHERE user = $u; \
    UPDATE ledger_month SET updated_by = $tomb WHERE updated_by = $u; \
    UPDATE site_text SET approved_by = $tomb WHERE approved_by = $u; \
    UPDATE site_text SET updated_by = $tomb WHERE updated_by = $u; \
    UPDATE password_reset SET created_by = $tomb WHERE created_by = $u; \
    UPDATE review_session SET facilitator = $tomb WHERE facilitator = $u; \
    UPDATE review_entry SET author = $tomb WHERE author = $u; \
    UPDATE review_proposal SET owner = NONE WHERE team IN $my_teams AND owner = $name; \
    UPDATE action_item SET assigned_to = NONE WHERE team IN $my_teams AND assigned_to = $name; \
    DELETE $u;";

/// What a deletion did, for the log and the confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deleted {
    /// The team was deleted with the account (its only member led it).
    pub team_deleted: bool,
}

/// Delete the account `user_id` (see the module docs for what that means).
pub async fn delete_account(db: &Surreal<Db>, user_id: &str) -> DbResult<Deleted> {
    let user_key = record_key(user_id, "user");
    if format!("user:{user_key}") == FORMER_MEMBER_ID {
        return Err(DbError::NotFound);
    }

    #[derive(Debug, Deserialize, SurrealValue)]
    struct Me {
        username: String,
    }
    #[derive(Debug, Deserialize, SurrealValue)]
    struct Led {
        id: RecordId,
        /// Members other than the user.
        others: i64,
    }

    // The team question and the deletion must not interleave with a join
    // being accepted or a leadership hand-over.
    let _guard = invariant_lock().await;
    let mut r = db
        .query(
            "LET $u = type::record('user', $user_key); \
             SELECT username FROM ONLY $u; \
             SELECT id, count((SELECT id FROM team_member WHERE team = $parent.id AND user != $u)) AS others FROM team WHERE created_by = $u;",
        )
        .bind(("user_key", user_key.clone()))
        .await?;
    let me: Option<Me> = r.take(1)?;
    let Some(me) = me else {
        return Err(DbError::NotFound);
    };
    // An error here must not skip the leader check (the team would keep a
    // deleted leader), so it is propagated.
    let led: Vec<Led> = r.take(2)?;
    if led.iter().any(|t| t.others > 0) {
        return Err(DbError::Invalid(
            "You lead a team with other members. Hand leadership to one of them on the team \
             page first, then delete your account."
                .into(),
        ));
    }
    let team_ids: Vec<RecordId> = led.into_iter().map(|t| t.id).collect();
    let team_deleted = !team_ids.is_empty();
    // Their reports' screenshots (M141 H2) go with the account: the rows
    // stay anonymised, the pictures could show anything.
    let report_ids = crate::server::community::store::user_report_ids(db, user_id).await?;

    let query = format!(
        "BEGIN TRANSACTION; \
         LET $u = type::record('user', $user_key); \
         {ENSURE_TOMBSTONE} \
         FOR $t IN $teams {{ {DELETE_TEAM} }}; \
         {DELETE_USER} \
         COMMIT TRANSACTION;"
    );
    let response = db
        .query(query)
        .bind(("user_key", user_key))
        .bind(("teams", team_ids))
        .bind(("name", me.username))
        .bind(("former", FORMER_MEMBER_NAME))
        .bind((
            "removed",
            "(The reporter deleted their account; their text was removed.)",
        ))
        .await?;
    check_tx(response)?;
    let removed = crate::server::attachments::remove_all(&report_ids);
    if removed > 0 {
        tracing::info!(
            screenshots = removed,
            "deleted account's feedback screenshots"
        );
    }
    Ok(Deleted { team_deleted })
}

/// Make `new_leader_id`, a member of the team, its leader (`team.created_by`
/// is the leader). The caller checked that the signed-in user leads it.
pub async fn hand_over_leadership(
    db: &Surreal<Db>,
    team_id: &str,
    new_leader_id: &str,
) -> DbResult<()> {
    let _guard = invariant_lock().await;
    // One transaction: the THROW aborts the update (outside a transaction
    // the next statement would still run).
    let response = db
        .query(
            "BEGIN TRANSACTION; \
             LET $t = type::record('team', $team_key); \
             LET $n = type::record('user', $user_key); \
             IF (SELECT VALUE id FROM team_member WHERE team = $t AND user = $n) = [] { THROW 'NOT_MEMBER' }; \
             UPDATE $t SET created_by = $n; \
             UPDATE team_member SET auto_placed_at = NONE WHERE team = $t AND user = $n; \
             COMMIT TRANSACTION;",
        )
        .bind(("team_key", record_key(team_id, "team")))
        .bind(("user_key", record_key(new_leader_id, "user")))
        .await?;
    match check_tx(response) {
        Ok(_) => {}
        Err(e) if crate::server::db::thrown_tag(&e).as_deref() == Some("NOT_MEMBER") => {
            return Err(DbError::NotFound)
        }
        Err(e) => return Err(e),
    }
    Ok(())
}

/// Whether the user keeps their player card out of share links.
pub async fn share_card_hidden(db: &Surreal<Db>, user_id: &str) -> DbResult<bool> {
    let mut r = db
        .query("SELECT VALUE share_card_hidden FROM ONLY type::record('user', $user_key)")
        .bind(("user_key", record_key(user_id, "user")))
        .await?;
    let v: Option<Option<bool>> = r.take(0)?;
    Ok(v.flatten().unwrap_or(false))
}

/// Keep the user's player card out of share links, or allow it again.
/// Hiding revokes the live links to the card in the same transaction.
pub async fn set_share_card_hidden(db: &Surreal<Db>, user_id: &str, hidden: bool) -> DbResult<()> {
    let response = db
        .query(
            "BEGIN TRANSACTION; \
             LET $u = type::record('user', $user_key); \
             UPDATE $u SET share_card_hidden = $hidden; \
             IF $hidden { UPDATE share_link SET revoked = true WHERE target = $u AND revoked = false }; \
             COMMIT TRANSACTION;",
        )
        .bind(("user_key", record_key(user_id, "user")))
        .bind(("hidden", hidden))
        .await?;
    check_tx(response)?;
    Ok(())
}

/// One statement per export section: (section name, SurrealQL over `$u`).
/// Only the user's own rows, and only fields that are about the user.
const EXPORT_SECTIONS: &[(&str, &str)] = &[
    (
        "account",
        "SELECT id, username, email, created_at, riot_summoner_name, riot_puuid, riot_region, \
         last_solo_sync, solo_sync_flex, solo_sync_missed, is_admin, admin_promoted_at, terms_accepted_at, guidance_enabled, survey_opt_out, share_card_hidden, \
         last_seen_at, prev_seen_at FROM ONLY $u",
    ),
    (
        "team_membership",
        "SELECT team.name AS team, role AS position, roster_type AS place, \
         auto_placed_at, (team.created_by = $u) AS leader FROM team_member WHERE user = $u",
    ),
    (
        "join_requests",
        "SELECT team.name AS team, status, created_at FROM join_request WHERE user = $u",
    ),
    (
        "champion_pool",
        "SELECT champion, role, tier, notes, comfort_level, meta_tag, created_at \
         FROM champion_pool WHERE user = $u",
    ),
    (
        "champion_notes",
        "SELECT champion, role, note_type, title, content, difficulty, created_at \
         FROM champion_note WHERE user = $u",
    ),
    (
        "personal_learnings",
        "SELECT title, learning_type, champion, opponent, what_happened, what_i_learned, \
         next_time, tags, win_loss, match_riot_id, game_timestamp_ms, event_name, created_at \
         FROM personal_learning WHERE user = $u",
    ),
    (
        "personal_goals",
        "SELECT goal_type, target_value, created_at, updated_at FROM personal_goal WHERE user = $u",
    ),
    (
        "ranked_snapshots",
        "SELECT queue_type, tier, division, lp, wins, losses, snapshotted_at \
         FROM ranked_snapshot WHERE user = $u",
    ),
    (
        "synced_games",
        "SELECT match.match_id AS match_id, match.queue_id AS queue_id, \
         match.game_end AS game_end, champion, kills, deaths, assists, cs, vision_score, \
         damage, win, team_position, side, patch, lane_opponent_champion, deaths_pre10, \
         first_death_ms, cs_diff_10, cs_diff_15, gold_diff_10, gold_diff_15, xp_diff_10, \
         xp_diff_15, deaths_while_ahead, deaths_enemy_half, derived_from \
         FROM player_match WHERE user = $u",
    ),
    (
        "team_notes_written",
        "SELECT team.name AS team, content, pinned, created_at, edited_at, deleted_at \
         FROM team_note WHERE author = $u",
    ),
    (
        "pair_notes_written",
        "SELECT team.name AS team, a, b, kind, weight, reason, created_at \
         FROM team_relation WHERE author = $u",
    ),
    (
        "bug_reports",
        "SELECT id, page_url, element_label, description, category, viewport_w, viewport_h, \
         created_at, status, on_board, public_title, public_note, fixed_in, reporter_seen_at \
         FROM bug_report WHERE user = $u",
    ),
    (
        "votes",
        "SELECT proposal.title AS idea, created_at FROM proposal_vote WHERE user = $u",
    ),
    (
        "review_cards_written",
        "SELECT prompt, text, passed, (prompt = 'off_plan') AS anonymous, \
         session.opened_at AS session_date FROM review_entry WHERE author = $u",
    ),
    (
        "review_votes",
        "SELECT kind, created_at FROM review_vote WHERE user = $u",
    ),
    (
        "survey_questions",
        "SELECT survey.question AS question, state, created_at, shown_at, closed_at, \
         answer_choice, answer_scale, answer_text FROM survey_prompt WHERE user = $u",
    ),
    (
        "guidance",
        "SELECT key, seen_at, muted_at FROM user_guidance WHERE user = $u",
    ),
    (
        "password_resets",
        "SELECT created_at, expires_at, used_at FROM password_reset WHERE user = $u",
    ),
    (
        "team_records_created",
        "array::flatten([ \
           (SELECT 'draft' AS kind, id, name, created_at FROM draft WHERE created_by = $u), \
           (SELECT 'draft_tree' AS kind, id, name, created_at FROM draft_tree WHERE created_by = $u), \
           (SELECT 'series' AS kind, id, name, created_at FROM series WHERE created_by = $u), \
           (SELECT 'game_plan' AS kind, id, name, created_at FROM game_plan WHERE created_by = $u), \
           (SELECT 'review' AS kind, id, created_at FROM post_game_learning WHERE created_by = $u), \
           (SELECT 'board' AS kind, id, name, created_at FROM board WHERE created_by = $u), \
           (SELECT 'board_version' AS kind, id, version, created_at FROM board_version WHERE author = $u), \
           (SELECT 'next_match' AS kind, id, starts_at, created_at FROM scheduled_match WHERE created_by = $u), \
           (SELECT 'share_link' AS kind, id, kind AS link_kind, created_at, expires_at, revoked FROM share_link WHERE created_by = $u), \
           (SELECT 'review_session_facilitated' AS kind, id, opened_at AS created_at FROM review_session WHERE facilitator = $u) \
         ])",
    ),
    (
        "briefs_marked_read",
        "SELECT id, starts_at FROM scheduled_match WHERE $u IN brief_read_by",
    ),
];

/// Section names of the export, in order (tests check completeness).
pub fn export_section_names() -> Vec<&'static str> {
    EXPORT_SECTIONS.iter().map(|(n, _)| *n).collect()
}

/// Most screenshot bytes one export carries (before base64). Each stored
/// file is at most `attachments::MAX_STORED_BYTES` (1 MB); past this budget
/// the rest are counted in `bug_report_screenshots_omitted`, never dropped
/// silently.
pub const EXPORT_SCREENSHOT_BUDGET: usize = 32 * 1024 * 1024;

/// One exported screenshot: `{report_id, content_type, data_base64}`. The
/// stored file is always the server's re-encoded WebP.
pub fn screenshot_entry(report_id: &str, webp: &[u8]) -> serde_json::Value {
    use base64::Engine;
    serde_json::json!({
        "report_id": report_id,
        "content_type": "image/webp",
        "data_base64": base64::engine::general_purpose::STANDARD.encode(webp),
    })
}

/// The stored screenshots of the user's own bug reports under `dir`
/// (M149 B): the report ids come from the database, filtered by the user,
/// and each path from `attachments::path_in` (never from the client).
/// Returns the entries and how many were left out over the budget.
async fn export_screenshots(
    db: &Surreal<Db>,
    user_id: &str,
    dir: Option<&std::path::Path>,
) -> DbResult<(Vec<serde_json::Value>, usize)> {
    use crate::server::attachments;
    let Some(dir) = dir else {
        return Ok((Vec::new(), 0));
    };
    let mut ids = crate::server::community::store::user_report_ids(db, user_id).await?;
    ids.sort();
    let (mut entries, mut omitted, mut used) = (Vec::new(), 0usize, 0usize);
    for id in ids {
        let Some(path) = attachments::path_in(dir, &id) else {
            continue;
        };
        let bytes = match tokio::fs::read(&path).await {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                tracing::error!(report = %id, "could not read screenshot for export: {e}");
                omitted += 1;
                continue;
            }
        };
        if bytes.len() > attachments::MAX_STORED_BYTES
            || used + bytes.len() > EXPORT_SCREENSHOT_BUDGET
        {
            omitted += 1;
            continue;
        }
        used += bytes.len();
        entries.push(screenshot_entry(&id, &bytes));
    }
    Ok((entries, omitted))
}

/// Everything stored about `user_id`, as one JSON document, with the
/// screenshots in the installed attachments directory.
pub async fn export_user_data(db: &Surreal<Db>, user_id: &str) -> DbResult<serde_json::Value> {
    export_user_data_in(db, user_id, crate::server::attachments::dir()).await
}

/// [`export_user_data`] with the screenshots read from `attachments_dir`
/// (`None`: no screenshots; tests pass a temporary directory).
pub async fn export_user_data_in(
    db: &Surreal<Db>,
    user_id: &str,
    attachments_dir: Option<&std::path::Path>,
) -> DbResult<serde_json::Value> {
    let mut query = String::from("LET $u = type::record('user', $user_key); ");
    for (_, q) in EXPORT_SECTIONS {
        query.push_str(q);
        query.push_str("; ");
    }
    let mut r = db
        .query(query)
        .bind(("user_key", record_key(user_id, "user")))
        .await?;
    let mut sections = serde_json::Map::new();
    for (i, (name, _)) in EXPORT_SECTIONS.iter().enumerate() {
        let v: Value = r.take(i + 1)?;
        sections.insert((*name).to_string(), v.into_json_value());
    }
    if sections
        .get("account")
        .is_none_or(|a| a.is_null() || a.as_array().is_some_and(|a| a.is_empty()))
    {
        return Err(DbError::NotFound);
    }
    let (shots, omitted) = export_screenshots(db, user_id, attachments_dir).await?;
    sections.insert(
        "bug_report_screenshots".to_string(),
        serde_json::Value::Array(shots),
    );
    if omitted > 0 {
        sections.insert(
            "bug_report_screenshots_omitted".to_string(),
            serde_json::json!(omitted),
        );
    }
    Ok(serde_json::json!({
        "format": "companion-export-1",
        "exported_at": chrono::Utc::now().to_rfc3339(),
        "about": "Everything Team Companion stores about your account. Team records you created are listed by kind, id, name and date; their content belongs to the team and is not part of this file. Screenshots you attached to your feedback are in bug_report_screenshots as base64-encoded WebP images, matched to bug_reports by report_id.",
        "not_included": [
            "Your password: only an Argon2 hash is stored, and it is never exported.",
            "Other people's data: teammates, their pages, admin notes on your bug reports.",
            "Server logs: the reverse proxy's access log (client addresses shortened) is rotated and not tied to accounts.",
            "Backups: encrypted copies of the whole database, kept for 30 days."
        ],
        "data": serde_json::Value::Object(sections),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `record<user>` field of the schema: (table, field).
    fn schema_user_links() -> Vec<(String, String)> {
        include_str!("../../schema.surql")
            .lines()
            .filter(|l| l.contains("record<user>") || l.contains("| user>"))
            .filter_map(|l| {
                let rest = l.trim().strip_prefix("DEFINE FIELD IF NOT EXISTS ")?;
                let mut words = rest.split_whitespace();
                let field = words.next()?.to_string();
                let _on = words.next()?;
                let table = words.next()?.to_string();
                Some((table, field))
            })
            .collect()
    }

    #[test]
    fn every_user_link_has_a_treatment() {
        let schema = schema_user_links();
        assert!(schema.len() > 20, "{schema:?}");
        for (t, f) in &schema {
            assert!(
                USER_LINKS.iter().any(|(lt, lf, _)| lt == t && lf == f),
                "{t}.{f} links a user but account deletion does not handle it (USER_LINKS)"
            );
        }
        for (t, f, _) in USER_LINKS {
            assert!(
                schema.iter().any(|(st, sf)| st == t && sf == f),
                "USER_LINKS names {t}.{f}, which is not a user link in the schema"
            );
        }
    }

    /// The deletion query touches every listed field.
    #[test]
    fn the_deletion_query_covers_every_link() {
        let all = format!("{DELETE_TEAM} {DELETE_USER}");
        for (t, f, treatment) in USER_LINKS {
            let needle = match treatment {
                Treatment::Delete => format!("DELETE {t} WHERE {f} = $u"),
                Treatment::Tombstone | Treatment::Anonymise => {
                    format!("UPDATE {t} SET {f} = $tomb")
                }
                Treatment::RemoveFromArray => format!("WHERE $u IN {f}"),
                Treatment::Leader => continue,
            };
            assert!(all.contains(&needle), "{t}.{f}: expected `{needle}`");
        }
    }

    /// An anonymised link clears every author field in the same statement
    /// that moves the row to the tombstone, and those are all the free-text
    /// or browser fields the reporter fills in.
    #[test]
    fn anonymised_rows_lose_what_their_author_wrote() {
        let anonymised: Vec<_> = USER_LINKS
            .iter()
            .filter(|(_, _, t)| *t == Treatment::Anonymise)
            .collect();
        assert_eq!(anonymised.len(), 1, "only bug reports are anonymised");
        for (t, f, _) in anonymised {
            let stmt = DELETE_USER
                .split("; ")
                .find(|s| {
                    s.trim_start()
                        .starts_with(&format!("UPDATE {t} SET {f} = $tomb"))
                })
                .expect("the anonymising statement");
            for field in BUG_REPORT_AUTHOR_FIELDS {
                assert!(
                    stmt.contains(&format!("{field} = ")),
                    "{t}: {field} is not cleared in `{stmt}`"
                );
            }
            for prefix in BUG_REPORT_PAGES_WITH_IDS {
                assert!(
                    stmt.contains(&format!(
                        "string::starts_with(page_url, '{prefix}') {{ '{prefix}' }}"
                    )),
                    "{t}: an id after {prefix} is not cut off in `{stmt}`"
                );
            }
        }
        // Every bug_report field the reporter's browser sends is cleared;
        // the schema has no name field to forget.
        let schema = include_str!("../../schema.surql");
        let fields: Vec<&str> = schema
            .lines()
            .filter_map(|l| l.trim().strip_prefix("DEFINE FIELD IF NOT EXISTS "))
            .filter(|rest| rest.contains(" ON bug_report "))
            .filter_map(|rest| rest.split_whitespace().next())
            .collect();
        assert!(fields.contains(&"description"), "{fields:?}");
        for f in &fields {
            assert!(
                !f.contains("name") && !f.contains("author"),
                "bug_report.{f} looks like an author field; clear it on deletion"
            );
        }
    }

    /// Every route with a parameter (an id in the path) is cut to its
    /// prefix when a deleted user's bug reports are anonymised.
    #[test]
    fn every_route_with_an_id_is_cut_from_anonymised_reports() {
        let app = include_str!("../app.rs");
        let mut found = 0;
        for chunk in app.split("path!(\"").skip(1) {
            let route = chunk.split('"').next().unwrap_or_default();
            if let Some((prefix, _)) = route.split_once(':') {
                found += 1;
                assert!(
                    BUG_REPORT_PAGES_WITH_IDS.contains(&prefix),
                    "{route}: add {prefix} to BUG_REPORT_PAGES_WITH_IDS"
                );
            }
        }
        assert_eq!(found, BUG_REPORT_PAGES_WITH_IDS.len());
    }

    /// Deleting a team removes (or unlinks) every row that points at it
    /// through a `record<team>` field, so no row is left with a dangling
    /// team (team-bound invites included).
    #[test]
    fn deleting_a_team_covers_every_team_link() {
        let links: Vec<(String, String)> = include_str!("../../schema.surql")
            .lines()
            .filter(|l| l.contains("record<team>"))
            .filter_map(|l| {
                let rest = l.trim().strip_prefix("DEFINE FIELD IF NOT EXISTS ")?;
                let mut words = rest.split_whitespace();
                let field = words.next()?.to_string();
                let _on = words.next()?;
                Some((words.next()?.to_string(), field))
            })
            .collect();
        assert!(links.iter().any(|(t, f)| t == "invite" && f == "team"));
        for (t, f) in &links {
            let deleted = DELETE_TEAM.contains(&format!("DELETE {t} WHERE {f} = $t"))
                || DELETE_TEAM.contains(&format!("DELETE {t} WHERE id IN $"));
            let unlinked =
                DELETE_TEAM.contains(&format!("UPDATE {t} SET {f} = NONE WHERE {f} = $t"));
            assert!(
                deleted || unlinked,
                "{t}.{f} links a team but DELETE_TEAM leaves it"
            );
        }
    }

    /// M149 B: an exported screenshot names its report, says it is WebP and
    /// carries the stored bytes as standard base64.
    #[test]
    fn a_screenshot_entry_is_base64_webp() {
        use base64::Engine;
        let bytes = b"RIFF\x10\0\0\0WEBPVP8 hello";
        let e = screenshot_entry("bug_report:abc", bytes);
        assert_eq!(e["report_id"], "bug_report:abc");
        assert_eq!(e["content_type"], "image/webp");
        let data = e["data_base64"].as_str().unwrap();
        let back = base64::engine::general_purpose::STANDARD
            .decode(data)
            .unwrap();
        assert_eq!(back, bytes);
        assert_eq!(screenshot_entry("x", b"hello")["data_base64"], "aGVsbG8=");
        let keys: Vec<&String> = e.as_object().unwrap().keys().collect();
        assert_eq!(keys.len(), 3, "{keys:?}");
    }
}
