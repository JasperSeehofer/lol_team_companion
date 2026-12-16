# CI check log, run 49727825300 (b901ae4406d9c1ccc3ba6f47736b15176555aaa5)

Last 300 lines of the Check, lint, unit tests job.

```
test account::export_carries_the_reporters_own_screenshots ... ok
test account::deletion_leaves_no_row_pointing_at_the_user ... ok
test account::the_seed_covers_every_user_link ... ok
test community::a_wording_edit_withdraws_the_approval ... ok
test community::admin_list_filters_by_status_and_names_the_reporter ... ok
test community::answers_count_against_the_wording_that_was_shown ... ok
test community::concurrent_triggers_leave_one_prompt_and_patches_count_once_each ... ok
test community::concurrent_votes_leave_one_row ... ok
test community::delivery_answer_and_weekly_cap ... ok
test community::dismissed_prompts_never_return_and_opt_out_expires_pending ... ok
test community::feedback_export_admin_rule_comes_from_the_user_row ... ok
test community::hidden_and_closed_proposals_refuse_votes ... ok
test community::feedback_export_writes_both_files_and_survives_hostile_text ... ok
test community::imported_agent_proposals_are_unpublished_drafts ... ok
test community::ledger_drafts_stay_private_until_published ... ok
test community::one_vote_per_user_and_withdrawal_is_own_only ... ok
test community::proposal_rules ... ok
test community::only_wishlist_reports_become_proposals ... ok
test community::prompts_are_private_to_their_user ... ok
test community::proposals_with_votes_cannot_be_deleted ... ok
test community::reporters_see_only_their_own_reports ... ok
test community::feedback_export_debounces_and_writes_the_final_state ... ok
test community::site_texts_need_approval_of_the_exact_body ... ok
test community::stale_pending_prompts_expire_and_paused_surveys_stay_silent ... ok
test community::triage_rules_are_enforced ... ok
test community::the_admin_overview_counts ... ok
test community::the_schema_rejects_bad_ledger_values ... ok
test community::unapproved_surveys_never_reach_users ... ok
test community::the_board_shows_only_admin_written_text_of_public_reports ... ok
test data_dragon::snapshots_persist_and_patch_changes_are_recorded ... ok
test datetimes::champion_trend_window_filters_by_game_end ... ok
test datetimes::lp_history_window_filters_by_time ... ok
test datetimes::lists_with_timestamps_return_their_rows ... ok
test db_champion_pool::test_add_champion_duplicate_is_idempotent ... ok
test db_champion_pool::test_get_pool_returns_all_entries ... ok
test db_champion_pool::test_add_champion_to_pool ... ok
test db_champion_pool::test_remove_champion_from_pool ... ok
test db_champion_pool::test_update_champion_tier ... ok
test db_champion_trends::get_champion_trends_aggregates_correctly ... ok
test db_champion_trends::get_champion_trends_empty_returns_empty_vec ... ok
test db_champion_trends::get_champion_trends_excludes_aram ... ok
test db_champion_trends::get_champion_trends_cs_per_min_uses_seconds ... ok
test db_drafts::guessed_roles_round_trip ... ok
test db_drafts::test_delete_draft ... ok
test db_champion_trends::get_champion_trends_includes_solo_and_flex ... ok
test db_drafts::test_list_drafts_aggregates_actions_correctly ... ok
test db_drafts::test_save_draft_with_actions ... ok
test db_game_plan_pipeline::dashboard_counts_follow_record_links ... ok
test db_game_plan_pipeline::test_get_draft_for_prefill_found ... ok
test db_drafts::test_update_draft_replaces_actions ... ok
test db_game_plan_pipeline::test_get_draft_for_prefill_not_found ... ok
test db_game_plan_pipeline::test_get_game_plans_for_draft_found ... ok
test db_game_plan_pipeline::test_get_game_plans_for_draft_empty ... ok
test db_goal_progress::goal_progress_caps_at_twenty_games ... ok
test db_goal_progress::goal_progress_queue_isolation_solo_only ... ok
test db_goal_progress::goal_progress_seven_games_aggregates ... ok
test db_goal_progress::goal_progress_three_games_below_threshold ... ok
test db_goal_progress::goal_progress_takes_the_newest_twenty_games ... ok
test db_goal_progress::goal_progress_zero_games_insufficient ... ok
test db_lp_history::get_lp_history_includes_rank_score ... ok
test db_lp_history::get_lp_history_empty_returns_empty_vec ... ok
test db_lp_history::get_lp_history_sorted_ascending ... ok
test db_opponents::test_create_opponent_with_empty_summoner_names ... ok
test db_opponents::test_create_opponent_with_players ... ok
test db_opponents::test_update_opponent_player_intel ... ok
test db_teams::test_assign_to_slot_bumps_existing_starter ... ok
test db_teams::new_members_are_unplaced_and_the_leader_places_them ... ok
test db_teams::test_create_team_and_get_it ... ok
test db_teams::test_join_request_duplicate_fails ... ok
test db_teams::test_join_request_flow_accept ... ok
test db_teams::test_join_team_already_member_fails ... ok
test db_teams::test_join_request_flow_decline ... ok
test db_teams::test_join_team_success ... ok
test db_teams::test_remove_from_slot ... ok
test db_teams::the_join_list_counts_members_per_team ... ok
test db_tree::test_add_child_node ... ok
test db_tree::test_create_tree_creates_root_node ... ok
test db_tree::test_get_tree_nodes_reconstructs_hierarchy ... ok
test db_tree::test_delete_node_cascades_to_children ... ok
test db_tree::test_tree_sort_order_is_maintained ... ok
test db_users::sign_up_without_the_terms_box_leaves_the_invite_unused ... ok
test db_users::test_create_user_duplicate_email_fails ... ok
test db_users::test_get_nonexistent_user_returns_none ... ok
test db_users::test_create_user_success ... ok
test db_users::the_promote_command_promotes_lists_and_revokes ... ok
test graph::maintainer_edits_survive_sync_and_can_be_reset ... ok
test graph::editing_an_unknown_champion_is_not_found ... ok
test graph::schema_rejects_values_outside_the_vocabulary ... ok
test graph::sync_writes_a_valid_row_for_every_default ... ok
test graph::team_games_group_by_match_for_pair_evidence ... ok
test guidance::hints_read_the_users_own_actions ... ok
test guidance::nudges_read_the_users_team_and_writes ... ok
test guidance::rows_belong_to_one_user_and_writes_are_idempotent ... ok
test guidance::the_switch_and_the_resets_touch_only_the_users_own_rows ... ok
test guidance::the_welcome_shows_once_and_the_checklist_follows_the_users_team ... ok
test guidance::visits_count_for_the_returning_rule ... ok
test match_day::a_new_opponent_or_a_deleted_dossier_resets_the_brief ... ok
test match_day::deleting_a_draft_marks_its_plans_and_reviews ... ok
test match_day::player_cards_show_members_only ... ok
test match_day::prep_facts_follow_the_artefacts ... ok
test match_day::share_links_open_one_artefact_and_stay_in_their_team ... ok
test match_day::team_match_rows_carry_their_match_id ... ok
test match_day::the_next_match_is_team_scoped_and_validated ... ok
test match_thread::a_carried_match_resolves_for_the_team_only ... ok
test match_thread::deleting_a_match_clears_its_stamps_and_keeps_the_work ... ok
test match_thread::a_match_id_from_the_address_falls_back_to_the_next_match ... ok
test match_thread::another_teams_match_or_series_is_not_found ... ok
test match_thread::deleting_a_series_unlinks_reviews_and_matches ... ok
test match_thread::prep_facts_count_only_work_stamped_to_the_match ... ok
test match_thread::stamps_take_the_teams_own_match_series_and_game ... ok
test match_thread::upcoming_matches_are_ordered_bounded_and_team_scoped ... ok
test match_thread::review_candidates_are_team_scoped ... ok
test match_thread::update_draft_rechecks_a_carried_opponent ... ok
test migrations::a_newer_database_is_refused_before_the_baseline_is_applied ... ok
test match_thread::use_for_match_is_team_scoped ... ok
test migrations::a_database_from_a_newer_build_is_refused ... ok
test migrations::bug_report_statuses_are_mapped_to_v2 ... ok
test migrations::community_seed_content_is_inserted_once_and_unapproved ... ok
test migrations::a_failed_surql_migration_rolls_back_and_is_not_recorded ... ok
test migrations::link_keys_parse_only_matching_ids ... ok
test migrations::extra_memberships_are_resolved_before_the_unique_index ... ok
test migrations::legacy_rows_are_backfilled ... ok
test migrations::payment_fees_become_a_cost_line_and_old_labels_need_approval_again ... ok
test migrations::migrations_must_be_in_order ... ok
test migrations::fresh_database_records_every_migration_once ... ok
test migrations::roster_places_roles_and_dead_links_are_migrated ... ok
test migrations::scope_fields_are_indexed ... ok
test migrations::stored_ranked_games_get_their_solo_fields ... ok
test migrations::string_ids_become_record_links ... ok
test migrations::the_user_mode_field_is_dropped ... ok
test migrations::the_user_theme_field_is_dropped ... ok
test password::a_code_for_one_account_cannot_reset_another ... ok
test password::a_new_code_replaces_the_open_one ... ok
test password::a_reset_code_works_once ... ok
test password::a_wrong_or_expired_code_is_refused ... ok
test password::concurrent_redeems_of_one_code_succeed_once ... ok
test password::changing_the_password_ends_the_other_sessions ... ok
test password::deleting_an_account_removes_its_reset_codes ... ok
test password::only_an_admin_can_mint_a_code ... ok
test retention::a_freshly_cached_game_is_kept ... ok
test retention::old_match_caches_are_deleted_in_batches ... ok
test retention::old_ranked_snapshots_are_purged ... ok
test retention::syncs_and_retention_do_not_race ... ok
test review_together::anonymous_cards_and_their_proposals_name_nobody ... ok
test review_together::another_teams_session_and_match_ids_are_not_found ... ok
test review_together::cards_are_sealed_until_the_reveal_and_locked_after_it ... ok
test review_together::closing_writes_a_stamped_review_that_resaves_without_new_items ... ok
test review_together::the_owner_check_refuses_non_members ... ok
test review_together::deletion_and_export_cover_cards_and_votes ... ok
test sand_table::boards_keep_numbered_versions ... ok
test security::action_item_due_dates_are_checked ... ok
test sand_table::imported_timeline_round_trips ... ok
test security::action_item_is_isolated_between_teams ... ok
test security::action_item_source_review_must_belong_to_the_team ... ok
test security::admin_flag_round_trip ... ok
test security::assign_to_slot_protect_leader_never_benches_the_leader ... ok
test security::champion_in_a_synced_game_is_private_to_its_owner ... ok
test security::champion_note_is_private_to_its_owner ... ok
test security::coach_rights_are_scoped_to_their_team_and_never_cover_the_leader ... ok
test security::concurrent_accepts_add_one_membership_mem ... ok
test security::concurrent_board_saves_get_distinct_versions_mem ... ok
test security::concurrent_cross_team_accepts_keep_one_team_mem ... ok
test security::concurrent_accepts_add_one_membership_surrealkv ... ok
test security::concurrent_board_saves_get_distinct_versions_surrealkv ... ok
test security::concurrent_joins_keep_one_team_mem ... ok
test security::concurrent_cross_team_accepts_keep_one_team_surrealkv ... ok
test security::concurrent_registrations_cannot_overuse_an_invite_mem ... ok
test security::concurrent_joins_keep_one_team_surrealkv ... ok
test security::concurrent_signups_take_a_name_once_mem ... ok
test security::concurrent_registrations_cannot_overuse_an_invite_surrealkv ... ok
test security::create_tree_node_treats_ids_as_data_not_query_text ... ok
test security::draft_is_isolated_between_teams ... ok
test security::concurrent_signups_take_a_name_once_surrealkv ... ok
test security::duplicate_email_and_username_are_rejected_case_insensitively ... ok
test security::ensure_invite_is_idempotent_and_codes_are_random ... ok
test security::expired_sessions_are_not_loaded_and_are_purged ... ok
test security::invite_gate_can_only_be_disabled_in_dev ... ok
test security::game_plan_and_checklist_are_isolated_between_teams ... ok
test security::guidance_is_isolated_between_users_and_teams ... ok
test security::hand_over_and_export_stay_inside_the_tenant ... ok
test security::join_request_can_only_be_answered_by_its_team_and_once ... ok
test security::match_stamps_are_isolated_between_teams ... ok
test security::membership_and_leadership_checks ... ok
test security::opponent_and_players_are_isolated_between_teams ... ok
test security::personal_learning_is_private_to_its_owner ... ok
test security::review_is_isolated_between_teams ... ok
test security::sand_table_replays_and_boards_are_isolated_between_teams ... ok
test security::series_is_isolated_between_teams ... ok
test security::store_matches_binds_values ... ok
test security::team_codes_redeem_into_their_own_team_and_visits_stay_per_user ... ok
test security::team_games_and_pools_are_isolated_between_teams ... ok
test security::team_invites_stay_inside_their_team ... ok
test security::team_note_edits_and_deletes_can_be_undone ... ok
test security::team_note_is_isolated_between_teams ... ok
test security::team_relation_is_isolated_between_teams ... ok
test security::tree_and_nodes_are_isolated_between_teams ... ok
test security::unknown_expired_and_disabled_invites_are_rejected ... ok
test security::users_belong_to_at_most_one_team ... ok
test security::valid_invite_is_consumed_until_used_up ... ok
test solo_sync::a_game_not_found_at_first_is_tried_again ... FAILED
test solo_sync::a_failed_oldest_game_is_tried_again ... FAILED
test solo_sync::a_player_card_shows_the_newest_games ... FAILED
test solo_sync::a_game_riot_failed_to_deliver_is_tried_again ... ok
test solo_sync::another_user_sees_and_changes_nothing ... ok
test solo_sync::a_busy_budget_pauses_the_sync_and_the_next_visit_goes_on ... ok
test solo_sync::export_and_deletion_cover_the_new_fields ... ok
test solo_sync::flex_is_fetched_only_when_turned_on ... ok
test solo_sync::games_riot_never_delivers_block_nothing ... FAILED
test solo_sync::nothing_of_the_other_players_is_stored ... ok
test solo_sync::older_rows_are_completed_once ... ok
test solo_sync::a_failed_game_of_the_second_page_is_tried_again ... FAILED
test solo_sync::a_sync_stops_at_a_known_game ... ok
test solo_sync::relinking_resets_the_sync_time ... ok
test solo_sync::team_games_stay_beside_the_members_own_games ... FAILED
test solo_sync::the_backfill_fills_a_cached_game ... ok
test solo_sync::the_button_adds_other_queues_and_the_standing ... ok
test solo_sync::the_profile_reads_the_synced_games ... ok
test team_invites::a_team_code_cannot_be_used_by_someone_already_in_a_team ... ok
test team_invites::a_team_code_registers_the_account_into_the_team ... ok
test team_invites::auto_place_cross_tenant ... ok
test team_invites::auto_place_in_open_starter_slot ... ok
test team_invites::auto_place_via_redeem_team_invite ... ok
test team_invites::auto_place_when_slot_taken ... ok
test team_invites::benching_an_auto_placed_starter_clears_the_mark ... ok
test solo_sync::more_than_a_page_since_the_last_sync_loses_no_game ... ok
test team_invites::clear_auto_placed_undo_and_keep ... ok
test team_invites::deleting_the_team_removes_its_codes ... ok
test team_invites::joining_a_team_deleted_after_the_use_was_taken_is_refused ... ok
test team_invites::stale_auto_place_undo_cannot_demote_the_new_leader ... ok
test team_invites::stale_auto_place_undo_cannot_unmake_a_coach ... ok
test solo_sync::one_visit_completes_a_hundred_games_and_the_next_asks_for_none ... ok
test timeline_reimport::a_failed_replace_keeps_the_old_timeline ... ok
test team_invites::the_leader_and_coaches_manage_invites_members_do_not ... ok
test timeline_reimport::new_fields_are_stored_and_read_back ... ok
test timeline_reimport::the_backfill_selects_only_older_games ... ok
test timeline_reimport::the_retention_purge_removes_reimported_rows ... ok
test timeline_reimport::the_replace_is_whole_and_idempotent ... ok
test transactions::deleting_a_series_unlinks_its_drafts ... ok
test transactions::match_detail_cache_is_written_whole ... ok
test transactions::opponent_and_players_are_created_together ... ok
test transactions::review_and_its_action_items_are_written_together ... ok
test transactions::tree_with_root_is_created_and_deleted_as_a_unit ... ok
test transactions::save_draft_writes_draft_and_actions_together ... ok
test transactions::update_draft_keeps_old_actions_when_the_rewrite_fails ... ok

failures:

---- solo_sync::a_game_not_found_at_first_is_tried_again stdout ----

thread 'solo_sync::a_game_not_found_at_first_is_tried_again' (5260) panicked at tests/integration/solo_sync.rs:253:28:
EUW1_1 is not stored
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- solo_sync::a_failed_oldest_game_is_tried_again stdout ----

thread 'solo_sync::a_failed_oldest_game_is_tried_again' (5248) panicked at tests/integration/solo_sync.rs:800:5:
assertion `left == right` failed
  left: (Done, 1)
 right: (Stopped, 1)

---- solo_sync::a_player_card_shows_the_newest_games stdout ----

thread 'solo_sync::a_player_card_shows_the_newest_games' (5283) panicked at tests/integration/solo_sync.rs:966:5:
assertion `left == right` failed
  left: [false, true, true, true, true]
 right: [true, true, true, true, true]

---- solo_sync::games_riot_never_delivers_block_nothing stdout ----

thread 'solo_sync::games_riot_never_delivers_block_nothing' (5338) panicked at tests/integration/solo_sync.rs:858:5:
assertion `left == right` failed
  left: (Stopped, 0)
 right: (Stopped, 5)

---- solo_sync::a_failed_game_of_the_second_page_is_tried_again stdout ----

thread 'solo_sync::a_failed_game_of_the_second_page_is_tried_again' (5237) panicked at tests/integration/solo_sync.rs:838:5:
assertion `left == right` failed
  left: (Done, 0)
 right: (Done, 1)

---- solo_sync::team_games_stay_beside_the_members_own_games stdout ----

thread 'solo_sync::team_games_stay_beside_the_members_own_games' (5403) panicked at tests/integration/solo_sync.rs:931:5:
assertion `left == right` failed
  left: ["EUW1_2043", "EUW1_2089", "EUW1_2080", "EUW1_2023", "EUW1_2075", "EUW1_2009", "EUW1_2024", "EUW1_2095", "EUW1_2034", "EUW1_2079", "EUW1_2057", "EUW1_2038", "EUW1_2008", "EUW1_2098", "EUW1_2072", "EUW1_2033", "EUW1_2081", "EUW1_2003", "EUW1_2093", "EUW1_2071", "EUW1_2067", "EUW1_2046", "EUW1_2099", "EUW1_2027", "EUW1_1", "EUW1_2000", "EUW1_2042", "EUW1_2049", "EUW1_2032", "EUW1_2066", "EUW1_2076", "EUW1_2083", "EUW1_2022", "EUW1_2092", "EUW1_2021", "EUW1_2026", "EUW1_2047", "EUW1_2036", "EUW1_2029", "EUW1_2050", "EUW1_2061", "EUW1_2059", "EUW1_2014", "EUW1_2044", "EUW1_2040", "EUW1_2063", "EUW1_2048", "EUW1_2054", "EUW1_2097", "EUW1_2060", "EUW1_2084", "EUW1_2035", "EUW1_2077", "EUW1_2091", "EUW1_2055", "EUW1_2045", "EUW1_2070", "EUW1_2051", "EUW1_2025", "EUW1_2007", "EUW1_2096", "EUW1_2016", "EUW1_2052", "EUW1_2020", "EUW1_2037", "EUW1_2073", "EUW1_2015", "EUW1_2090", "EUW1_2041", "EUW1_2011", "EUW1_2069", "EUW1_2094", "EUW1_2004", "EUW1_2013", "EUW1_2005", "EUW1_2053", "EUW1_2086", "EUW1_2078", "EUW1_2068", "EUW1_2082", "EUW1_2030", "EUW1_2017", "EUW1_2058", "EUW1_2", "EUW1_2039", "EUW1_2006", "EUW1_2087", "EUW1_2018", "EUW1_2056", "EUW1_2028", "EUW1_2088", "EUW1_2064", "EUW1_2031", "EUW1_2012", "EUW1_2062", "EUW1_2001", "EUW1_2010", "EUW1_2019", "EUW1_2065", "EUW1_2074", "EUW1_2002", "EUW1_2085", "EUW1_1054", "EUW1_1007", "EUW1_1063", "EUW1_1006", "EUW1_1091", "EUW1_1001", "EUW1_1027", "EUW1_1039", "EUW1_1025", "EUW1_1026", "EUW1_1005", "EUW1_1065", "EUW1_1046", "EUW1_1090", "EUW1_1079", "EUW1_1072", "EUW1_1030", "EUW1_1081", "EUW1_1028", "EUW1_1041", "EUW1_1084", "EUW1_1099", "EUW1_1014", "EUW1_1050", "EUW1_1075", "EUW1_1", "EUW1_1009", "EUW1_1086", "EUW1_1019", "EUW1_1085", "EUW1_1073", "EUW1_1024", "EUW1_1038", "EUW1_1087", "EUW1_1021", "EUW1_1034", "EUW1_1098", "EUW1_1036", "EUW1_1002", "EUW1_1010", "EUW1_1068", "EUW1_1056", "EUW1_1004", "EUW1_1016", "EUW1_1031", "EUW1_1022", "EUW1_1049", "EUW1_1080", "EUW1_1066", "EUW1_1096", "EUW1_1089", "EUW1_2", "EUW1_1052", "EUW1_1035", "EUW1_1023", "EUW1_1060", "EUW1_1078", "EUW1_1074", "EUW1_1037", "EUW1_1058", "EUW1_1047", "EUW1_1045", "EUW1_1093", "EUW1_1062", "EUW1_1003", "EUW1_1092", "EUW1_1082", "EUW1_1077", "EUW1_1044", "EUW1_1070", "EUW1_1011", "EUW1_1029", "EUW1_1018", "EUW1_1097", "EUW1_1042", "EUW1_1053", "EUW1_1094", "EUW1_1076", "EUW1_1043", "EUW1_1012", "EUW1_1033", "EUW1_1083", "EUW1_1051", "EUW1_1055", "EUW1_1064", "EUW1_1088", "EUW1_1057", "EUW1_1017", "EUW1_1020", "EUW1_1048", "EUW1_1015", "EUW1_1059", "EUW1_1000", "EUW1_1013", "EUW1_1069", "EUW1_1061", "EUW1_1095", "EUW1_1067"]
 right: ["EUW1_3099", "EUW1_3098", "EUW1_3097", "EUW1_3096", "EUW1_3095", "EUW1_3094", "EUW1_3093", "EUW1_3092", "EUW1_3091", "EUW1_3090", "EUW1_3089", "EUW1_3088", "EUW1_3087", "EUW1_3086", "EUW1_3085", "EUW1_3084", "EUW1_3083", "EUW1_3082", "EUW1_3081", "EUW1_3080", "EUW1_3079", "EUW1_3078", "EUW1_3077", "EUW1_3076", "EUW1_3075", "EUW1_3074", "EUW1_3073", "EUW1_3072", "EUW1_3071", "EUW1_3070", "EUW1_3069", "EUW1_3068", "EUW1_3067", "EUW1_3066", "EUW1_3065", "EUW1_3064", "EUW1_3063", "EUW1_3062", "EUW1_3061", "EUW1_3060", "EUW1_3059", "EUW1_3058", "EUW1_3057", "EUW1_3056", "EUW1_3055", "EUW1_3054", "EUW1_3053", "EUW1_3052", "EUW1_3051", "EUW1_3050", "EUW1_3049", "EUW1_3048", "EUW1_3047", "EUW1_3046", "EUW1_3045", "EUW1_3044", "EUW1_3043", "EUW1_3042", "EUW1_3041", "EUW1_3040", "EUW1_3039", "EUW1_3038", "EUW1_3037", "EUW1_3036", "EUW1_3035", "EUW1_3034", "EUW1_3033", "EUW1_3032", "EUW1_3031", "EUW1_3030", "EUW1_3029", "EUW1_3028", "EUW1_3027", "EUW1_3026", "EUW1_3025", "EUW1_3024", "EUW1_3023", "EUW1_3022", "EUW1_3021", "EUW1_3020", "EUW1_3019", "EUW1_3018", "EUW1_3017", "EUW1_3016", "EUW1_3015", "EUW1_3014", "EUW1_3013", "EUW1_3012", "EUW1_3011", "EUW1_3010", "EUW1_3009", "EUW1_3008", "EUW1_3007", "EUW1_3006", "EUW1_3005", "EUW1_3004", "EUW1_3003", "EUW1_3002", "EUW1_3001", "EUW1_3000", "EUW1_2099", "EUW1_2098", "EUW1_2097", "EUW1_2096", "EUW1_2095", "EUW1_2094", "EUW1_2093", "EUW1_2092", "EUW1_2091", "EUW1_2090", "EUW1_2089", "EUW1_2088", "EUW1_2087", "EUW1_2086", "EUW1_2085", "EUW1_2084", "EUW1_2083", "EUW1_2082", "EUW1_2081", "EUW1_2080", "EUW1_2079", "EUW1_2078", "EUW1_2077", "EUW1_2076", "EUW1_2075", "EUW1_2074", "EUW1_2073", "EUW1_2072", "EUW1_2071", "EUW1_2070", "EUW1_2069", "EUW1_2068", "EUW1_2067", "EUW1_2066", "EUW1_2065", "EUW1_2064", "EUW1_2063", "EUW1_2062", "EUW1_2061", "EUW1_2060", "EUW1_2059", "EUW1_2058", "EUW1_2057", "EUW1_2056", "EUW1_2055", "EUW1_2054", "EUW1_2053", "EUW1_2052", "EUW1_2051", "EUW1_2050", "EUW1_2049", "EUW1_2048", "EUW1_2047", "EUW1_2046", "EUW1_2045", "EUW1_2044", "EUW1_2043", "EUW1_2042", "EUW1_2041", "EUW1_2040", "EUW1_2039", "EUW1_2038", "EUW1_2037", "EUW1_2036", "EUW1_2035", "EUW1_2034", "EUW1_2033", "EUW1_2032", "EUW1_2031", "EUW1_2030", "EUW1_2029", "EUW1_2028", "EUW1_2027", "EUW1_2026", "EUW1_2025", "EUW1_2024", "EUW1_2023", "EUW1_2022", "EUW1_2021", "EUW1_2020", "EUW1_2019", "EUW1_2018", "EUW1_2017", "EUW1_2016", "EUW1_2015", "EUW1_2014", "EUW1_2013", "EUW1_2012", "EUW1_2011", "EUW1_2010", "EUW1_2009", "EUW1_2008", "EUW1_2007", "EUW1_2006", "EUW1_2005", "EUW1_2004", "EUW1_2003", "EUW1_2002", "EUW1_2001", "EUW1_2000"]


failures:
    solo_sync::a_failed_game_of_the_second_page_is_tried_again
    solo_sync::a_failed_oldest_game_is_tried_again
    solo_sync::a_game_not_found_at_first_is_tried_again
    solo_sync::a_player_card_shows_the_newest_games
    solo_sync::games_riot_never_delivers_block_nothing
    solo_sync::team_games_stay_beside_the_members_own_games

test result: FAILED. 243 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out; finished in 87.55s

error: test failed, to rerun pass `--test integration`
```
