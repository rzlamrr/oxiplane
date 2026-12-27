# Modular monolith: one domain name in every layer

Status: proposed. No code has moved yet.

## Decision

Oxiplane stays one app with the current layers
(`telegram` <- `state` <- `connect` <- `ui`) and no rewrite. Inside each
layer, files are grouped into folders that carry the same domain name, so a
feature is found by opening the folder of that name in each layer.

Oxiplane is developed separately from Quill, so keeping upstream merges easy
is no longer a reason to leave files where they are.

Clean Architecture was considered and not chosen: it would add traits and
mapping types between layers and rework much of `connect` and `ui`.

## Target layout

```text
src/
  <domain>/                    core logic of the domain
  telegram/requests/<domain>/  requests
  telegram/envelope/domains/<domain>/   parsing (already this way)
  state/domains/<domain>/      reducers and state (reducers already this way)
  connect/<domain>/            driver
  ui/<domain>/                 views
```

Domains: `agent`, `auth`, `bots`, `calls`, `chat_list`, `chats`,
`communities`, `composer`, `export`, `groups`, `media`, `messages`,
`newsfeed`, `oxi`, `payments`, `platform`, `search`, `settings`, `stickers`,
`stories`, `threads`, `users`.

`app` is not a folder. It marks the shared shell and plumbing, which stays
where it is until a file clearly belongs to a domain.

## Rules

- Layers keep their direction. A lower layer never imports from a higher one.
- A domain folder is created only in the layers that need it.
- A new feature goes into its domain folder, not the root of a layer.

## How to move

1. One domain per pull request, moves and path updates only, no behaviour
   change. Use `git mv` so history follows the file.
2. Start small: `newsfeed`, `communities`, `export`, `search`, `chats`. Leave
   `messages` and `composer` for last.
3. Several scripts and lists under `scripts/` name source paths. Search them
   for every moved path and update it in the same pull request.
4. Moves change module lists and other hotspot files, so add a
   `Hotspot-change:` trailer (see `docs/contributing/structure.md`).
5. Run the checks listed in `AGENTS.md`, plus `cargo clippy` and `cargo test`
   with `--no-default-features`, then build with the UI.

## File map

A first pass, sorted by file name only. The files were not read, so check
each domain's list before moving it. Tests move with their module. A name
ending in `/` is a module with its own folder.

### `src (core modules)`

- **agent** (1): `agent/`
- **app** (13): `connect_smoke`, `country_select`, `fast_buttons`, `ids`, `json_access`, `lifecycle`, `limit_steps`, `main_menu`, `quill_assets`, `row_fx`, `scratch/`, `suggest`, `task_hold`
- **auth** (14): `account_data`, `auth`, `credentials`, `locked_intro`, `locks`, `oauth/`, `passcode/`, `passkey_probe`, `passkeys/`, `phone`, `phone_suggestion`, `privacy/`, `signin`, `webauthn/`
- **bots** (9): `bot_invite`, `bot_profile`, `bot_verification`, `force_reply`, `game_share`, `inline_grid`, `invite_to_bot`, `owned_bots`, `web_app/`
- **calls** (7): `call_device_prefs`, `call_link`, `calls/`, `capture_choice`, `chatlist_calls`, `cpal_stream`, `voice_input`
- **chat_list** (18): `archive_mute`, `chat_row_a11y`, `chat_swipe`, `chatlist_archive`, `chatlist_menu`, `chatlist_style`, `chatlist_suggestions`, `folder_archive`, `folder_icons`, `folder_limits`, `folder_order`, `folder_picker`, `folders`, `mute_menu`, `new_chat`, `pin_reorder`, `section_swipe`, `top_people`
- **chats** (3): `chat_bottom_bar`, `chat_header_menu`, `chat_wide`
- **communities** (2): `community_mode`, `community_row`
- **composer** (23): `ai_compose/`, `autoscroll`, `composer/`, `composer_doc/`, `drop_modes`, `forward_drag`, `quote_source`, `reply_options`, `rich/`, `rich_html/`, `schedule`, `send_button`, `send_rights`, `send_to_menu`, `share_box`, `spell_catalog`, `spell_dict`, `spell_download`, `spell_win`, `spellcheck/`, `system_text_replace`, `voice`, `voice_opus`
- **export** (1): `export/`
- **groups** (12): `admin_extras`, `event_log_filter`, `event_log_list`, `group_info_edit`, `group_manage`, `group_type`, `inline_members`, `invite_link_form/`, `moderation`, `moderation_exceptions`, `permissions_box/`, `stat_chart/`
- **media** (26): `album`, `album_pin`, `animation`, `disk_guard/`, `location_picker/`, `media_bubble`, `media_capture`, `media_session/`, `media_spoiler`, `media_timestamp`, `media_tools`, `media_viewer/`, `network_usage`, `playback`, `playlist`, `pull_next/`, `resample`, `storage_limits`, `tone_upload`, `video/`, `video_decode/`, `video_edit`, `video_encoder`, `video_stream`, `video_timeline`, `viewer_extras`
- **messages** (29): `auto_delete`, `bubble_layout`, `checklist`, `clear_history`, `code_language`, `corner_buttons`, `deep_link_inbox`, `deep_link_types/`, `display_text`, `link_handler`, `link_policy`, `message_a11y`, `message_effect_watch`, `message_effects`, `message_effects_picker`, `message_menu/`, `message_menu_origin`, `message_widget/`, `pins`, `poll`, `quick_action`, `quick_replies`, `selection_drag`, `selection_pin`, `service_text/`, `text/`, `text_split`, `translate/`, `view_metrics`
- **newsfeed** (1): `psa_about`
- **payments** (24): `boost_box`, `collectible_info`, `earn/`, `gift_colors`, `gift_manage/`, `gift_market/`, `gift_recipients`, `giveaway/`, `marketplace`, `paid_messages`, `paid_messages_guard`, `paid_messages_trust`, `paid_reaction/`, `payment_card/`, `payment_invoice/`, `premium_hub/`, `premium_limits`, `promotion`, `star_packs`, `stars_gift`, `stars_rating`, `start_files`, `startup_trace`, `ton_wallet/`
- **platform** (38): `child_reap`, `child_timeout`, `cli_shim`, `clock`, `crash_log`, `desktop_app_id`, `dev_cli`, `diagnostics`, `fd_limit`, `ffi_path`, `first_load`, `fs_retry`, `https`, `icon_badge`, `large_alloc`, `launch_lines`, `launch_prewarm`, `local_path`, `local_time`, `native_crash/`, `net_watch/`, `pipe_security`, `platform`, `release_notes`, `screen_reader`, `sealed`, `single_instance/`, `single_instance_wasm`, `tray/`, `tray_mac`, `tray_reveal`, `tray_sni`, `update_install/`, `updater/`, `version`, `wake`, `window_title`, `winreg`
- **search** (3): `go_to_message`, `search_filters`, `search_tabs`
- **settings** (44): `advanced/`, `app_icon/`, `app_theme/`, `autostart`, `battery_saving`, `battery_signal`, `business_bot_bar`, `business_bots`, `business_chat_links`, `business_hours_edit`, `business_info`, `business_settings`, `business_start_page`, `chat_appearance`, `clock_style`, `data_settings`, `density`, `file_prefs`, `font_choice`, `glass`, `glass_tuning`, `lang/`, `layout`, `layout_style`, `notify/`, `notify_accounts/`, `notify_call`, `notify_focus`, `notify_prefs`, `notify_volume`, `power_saving`, `proxy`, `proxy_carrier/`, `proxy_extras`, `proxy_ops`, `proxy_sync/`, `proxy_web`, `settings/`, `settings_account`, `settings_catalog/`, `system_accent`, `system_proxy/`, `theme_colorize`, `wallpaper_raster/`
- **stickers** (22): `animated_emoji/`, `emoji/`, `emoji_animations`, `emoji_catalog`, `emoji_interaction`, `emoji_replace`, `emoji_sets_style/`, `emoji_status_selector`, `emoji_words`, `gif_grid`, `reaction_art`, `reaction_copies`, `reaction_limit`, `reaction_order`, `reaction_photos`, `reaction_who`, `sticker_image`, `sticker_playback/`, `sticker_set_box`, `sticker_suggest`, `sticker_video`, `stickers_manager`
- **stories** (25): `live_story/`, `stories_menu`, `stories_pull`, `stories_strip`, `story_album_picker`, `story_composer`, `story_cover`, `story_drafts`, `story_extras`, `story_header`, `story_music`, `story_page`, `story_post_repost`, `story_preload`, `story_privacy`, `story_repost`, `story_restriction`, `story_ring`, `story_scene/`, `story_sibling_layout`, `story_stealth`, `story_tray_walk`, `story_upload_ring`, `story_video`, `story_viewer`
- **threads** (6): `drop_topic`, `subsection_tabs`, `suggested_posts`, `suggested_posts_text`, `thread_guard`, `topic_info`
- **users** (19): `about`, `add_special`, `contacts_index`, `key_fingerprint`, `peer_badge`, `peer_color`, `peer_qr/`, `personal_channel`, `presence`, `profile_actions`, `profile_cover`, `profile_forms`, `profile_photo_camera`, `profile_photo_gradient`, `profile_photo_sources`, `profile_photo_video`, `profile_tab`, `request_share`, `vcard_import`

### `src/connect`

- **app** (4): `asked`, `core/`, `flood_retry`, `types`
- **auth** (8): `account_hygiene`, `auth`, `closing`, `connect_flow`, `oauth`, `passkeys`, `passkeys_login`, `privacy_data`
- **bots** (8): `attach_bot_icons`, `bot_account`, `bot_verification`, `bots`, `invite_to_bot`, `owned_bots`, `web_apps`, `widgets`
- **calls** (6): `call_audio`, `call_capture`, `call_screen`, `calls/`, `group_calls/`, `live/`
- **chat_list** (2): `chat_list/`, `folder_links`
- **chats** (1): `chat_window`
- **communities** (1): `communities`
- **composer** (4): `composer`, `sender`, `share`, `share_content`
- **groups** (6): `group_admin`, `groups/`, `invite_admin`, `links_boosts`, `moderation/`, `stats`
- **media** (5): `disk_paused`, `location_picker`, `media`, `media_library`, `pull_next`
- **messages** (17): `checklists`, `deep_links`, `link_info`, `message_actions`, `message_effects`, `message_link_at`, `message_menu`, `messages/`, `polls`, `quick_replies`, `replies_block`, `summary`, `ticks`, `translate`, `translate_external`, `typing`, `view_metrics`
- **newsfeed** (1): `newsfeed`
- **payments** (15): `earn`, `gift_manage`, `gift_market`, `gift_value`, `giveaway_members`, `giveaways`, `grams`, `marketplace`, `paid_messages`, `paid_reaction`, `payments`, `premium_hub`, `promotion`, `stars_gift`, `ton_wallet`
- **search** (1): `search/`
- **settings** (10): `backgrounds`, `business_bot_bar`, `business_extra`, `business_settings`, `chat_appearance`, `language`, `proxy`, `proxy_carrier`, `settings/`, `settings_account`
- **stickers** (10): `emoji_interaction`, `emoji_sets`, `gifs`, `masks`, `reaction_art`, `reaction_notices`, `sticker_categories`, `sticker_creator`, `sticker_manager`, `stickers`
- **stories** (2): `stories/`, `story_insights`
- **threads** (5): `direct_messages`, `forum_saved`, `subsection_tabs`, `suggested_posts`, `threads`
- **users** (11): `contacts`, `main_profile_tab`, `peer_color`, `peer_qr`, `private_sharing`, `profile`, `profile_panels`, `profile_photo_sources`, `profile_photos`, `profile_tabs`, `secret_chats`

### `src/ui`

- **agent** (17): `agent_dialogs`, `agent_dialogs_demo`, `agent_driver`, `agent_driver_input`, `agent_driver_send`, `agent_driver_shot`, `agent_driver_shot_demo`, `agent_driver_surface`, `agent_driver_tree`, `agent_labels`, `agent_presence`, `agent_presence_demo`, `agent_state`, `agent_takeover`, `agent_takeover_demo`, `agent_takeover_glow`, `agent_takeover_state`
- **app** (77): `actions`, `activity_indicator`, `anim_layer`, `anim_layer_effects`, `anim_layer_occluder`, `app`, `app_demo`, `app_render/`, `app_slice/`, `autoscroll_ui`, `bar_report`, `bidi_line`, `chat_ui_state`, `chrome/`, `confirm_boxes`, `connect_ui`, `context_menu_keys`, `country_box/`, `demo/`, `demo_state`, `demo_stream`, `demos/`, `device_layer`, `dialog_focus`, `dialogs/`, `dialogs_state`, `dismiss_layer`, `display_events`, `driver_fixture`, `edit_media_tools`, `empty_state`, `empty_state_demo`, `esc_stack`, `format_helpers`, `glyph_sweep`, `index_sliders`, `keyboard_home`, `layer_defer`, `layer_draws`, `lean_buttons`, `main_menu_extras`, `main_menu_list`, `menu_aim`, `menu_states`, `menu_surface`, `motion`, `navigation`, `nested_click`, `new_contact`, `on_screen`, `ownership`, `page_cross`, `panel_reveal`, `paragraph_cache`, `pickers_state`, `pressable`, `reduce_motion_probe`, `rounded_mask_demo`, `screenshot_demo`, `screenshot_demo_input`, `secret_codes_ui`, `select_check`, `shell`, `shell_layout/`, `showcase_demo`, `showcase_lists_demo`, `showcase_polls_demo`, `sidebar_reveal`, `snapshot_demo`, `status_note`, `surface_reveal`, `synthetic`, `tdlib_parity_slice1_demo`, `toast_queue`, `tooltip_timing`, `wall_clock`, `wasm_demo_hooks`
- **auth** (31): `account_job`, `account_lifecycle`, `account_shortcuts`, `account_state`, `accounts`, `accounts_demo`, `auth_recovery`, `auth_registration`, `auth_state`, `auth_ui`, `background_accounts/`, `device_qr`, `early_connect`, `first_run_demo`, `first_run_state`, `first_run_style`, `first_run_ui`, `onboarding`, `passcode/`, `privacy/`, `privacy_extra`, `privacy_layer`, `privacy_state`, `security/`, `security_recovery`, `sessions_extra`, `sign_in_exit`, `signin_clock`, `signin_ui`, `system_unlock`, `twofa_state`
- **bots** (32): `attach_bots`, `bot_about`, `bot_alert`, `bot_create_dialog`, `bot_edit_dialog`, `bot_pending`, `bot_permissions`, `bot_stream`, `bot_stream_appear`, `bot_stream_demo`, `bot_verify_dialog`, `bot_verify_icon`, `bots`, `bots_box_send`, `bots_extras`, `bottom_action`, `custom_keyboard`, `force_reply`, `inline_bot_state`, `inline_grid`, `inline_mode`, `inline_return`, `inline_stage`, `invite_to_bot_box`, `signin_bot`, `web_app_tab`, `web_app_ui/`, `widget_bubble`, `widget_consent`, `widget_runtime/`, `widgets_state`, `widgets_ui`
- **calls** (41): `call_add_people`, `call_audio_ui`, `call_conference_ui`, `call_device_prefs_ui`, `call_link_ui`, `call_panel`, `call_panel_backdrop`, `call_panel_button`, `call_panel_devices`, `call_panel_notices`, `call_sounds`, `call_sounds_wasm`, `call_tones`, `call_ui`, `call_window_sync`, `calls/`, `calls_clear`, `calls_state`, `group_call_extras`, `group_call_members`, `group_call_members_view`, `group_call_panel`, `group_call_settings`, `group_call_share`, `group_call_speaker`, `group_call_stage_volume`, `group_call_state`, `group_call_stream_boxes`, `group_call_stream_demo`, `group_call_stream_join`, `group_call_stream_layout`, `group_call_stream_photo`, `group_call_tiles`, `group_call_ui`, `group_call_window`, `group_calls`, `ptt_delay`, `screen_chooser`, `screen_chooser_demo`, `screen_chooser_window`, `screen_share_state`
- **chat_list** (28): `archive_hint`, `archive_mute_suggestion`, `archive_row`, `chat_list/`, `chat_list_a11y`, `chat_list_keys`, `chat_list_pick`, `chat_list_state`, `chat_palette`, `chat_row/`, `chat_swipe_ui`, `chatlist_style`, `folder_extras`, `folder_glyphs`, `folder_picker_ui`, `folder_rail_indicator`, `folder_read`, `folder_saves`, `folder_share/`, `folder_slots`, `folder_tabs`, `folder_tabs_drag`, `folder_tabs_fit`, `folder_tabs_underline`, `folders/`, `folders_state`, `new_chat/`, `section_swipe_ui`
- **chats** (5): `chat`, `chat_bars/`, `chat_header_menu_ui`, `chat_wide_ui`, `chat_window/`
- **communities** (1): `communities/`
- **composer** (73): `ai_compose/`, `ai_compose_state`, `box_submits`, `checklist_box`, `clipboard_files`, `composer/`, `composer_boxes`, `composer_date`, `composer_enter`, `composer_events`, `composer_field`, `composer_rtl`, `composer_sends`, `composer_shortcuts`, `composer_state`, `composer_suggest`, `composer_system_replace`, `composer_targets`, `composer_thumb`, `composer_ui/`, `composer_unicode`, `draft_timer`, `drafts`, `drop_zones`, `edit_mode`, `forward`, `forward_box`, `forward_box_demo`, `forward_drag_source`, `forward_preview`, `forward_stage`, `record_wake`, `recording`, `recording_leave`, `recording_send`, `recording_state`, `reply_elsewhere_box`, `reply_options_ui`, `reply_pattern`, `rich_draft/`, `schedule_repeat`, `scheduled`, `scheduled_box`, `send_as_ui`, `send_box_media_check`, `send_box_options`, `send_box_state`, `send_box_thumbnails`, `send_button_ui`, `send_card/`, `send_confirm`, `send_effects/`, `send_fly`, `send_limits`, `send_prep`, `share_box_ui`, `share_content_ui`, `share_state`, `shared_media`, `shared_media_grid`, `shared_media_grid_state`, `shared_media_list`, `shared_media_profile`, `shared_media_row`, `shared_media_search`, `shared_media_search_state`, `shared_media_select`, `shared_media_upkeep`, `spell_dictionaries`, `spell_state`, `spellcheck_mac`, `spellcheck_ui`, `suggestions_block`
- **export** (6): `account_export_box`, `account_export_progress`, `export_box`, `export_progress`, `export_quit`, `export_state`
- **groups** (33): `admin_boxes`, `admin_state`, `event_log`, `event_log_demo`, `event_log_filter_box`, `event_log_rows`, `event_log_text`, `group_admin_panels/`, `group_admin_settings`, `group_edit_box/`, `group_links_boosts_ui`, `group_members`, `group_moderation/`, `group_panels/`, `group_type_box/`, `groups/`, `groups_forum/`, `groups_welcome`, `inline_members`, `inline_members_state`, `inline_members_view`, `invite_admin_more_ui`, `invite_admin_ui`, `invite_link_box/`, `member_moderation`, `restricted_exceptions`, `stat_chart/`, `statistics`, `statistics_demo`, `statistics_export`, `statistics_fixture`, `statistics_graph`, `statistics_posts`
- **media** (51): `album_select`, `audio/`, `audio_playback`, `audio_wasm`, `dialog_image_cache`, `disk_state`, `downloads`, `downloads_controls`, `editor_art`, `hdr_image/`, `image_budget/`, `image_decode/`, `image_open`, `inline_playback`, `inline_players/`, `inline_video`, `live_location_tick`, `location_picker/`, `lru`, `media_panel/`, `media_viewer/`, `mini_image`, `owned_image`, `photo_edit`, `photo_editor`, `photo_editor_items`, `photo_editor_profile`, `photo_editor_save`, `photo_editor_set`, `play_intent`, `playback`, `playback_state`, `player_bar/`, `players_state`, `playlist_manage`, `playlist_source`, `pull_next_ui`, `render_decode`, `round_record`, `round_seek`, `round_speed`, `video_avatar`, `video_editor`, `video_editor_controls`, `video_editor_set`, `video_editor_stage`, `video_editor_timeline/`, `video_editor_tools`, `video_player/`, `viewer_parts`, `viewer_state`
- **messages** (57): `bubble_header`, `bubble_ink`, `bubble_theme`, `checklists`, `code_highlight`, `conversation/`, `deep_link_routes`, `deep_links`, `entity_links`, `fact_check`, `fragment_link`, `fragment_password`, `history/`, `history_a11y`, `history_anchor`, `history_fx`, `history_holds`, `history_row`, `history_state`, `jump_buttons`, `jump_upkeep`, `link_inbox`, `link_info_boxes`, `links_state`, `message_actions/`, `message_checklist`, `message_effect_badge`, `message_effect_play`, `message_games`, `message_media/`, `message_menu_state`, `message_menu_ui/`, `message_payments`, `message_poll`, `message_state`, `message_text/`, `message_tools/`, `pin_box`, `pinned_messages/`, `polls/`, `quick_action_ui`, `quick_replies/`, `scroll_load`, `selectable_text/`, `selection_bar`, `selection_drag`, `selection_html`, `selection_html_demo`, `selection_live`, `selection_mode/`, `service_row`, `spoiler_fx`, `summary_ui`, `text_reveal`, `text_rows`, `translate_ui/`, `vanish/`
- **newsfeed** (7): `newsfeed/`, `newsfeed_state`, `psa_about_ui`, `similar_strip`, `sponsored`, `sponsored_about`, `sponsored_spots`
- **oxi** (4): `oxi`, `oxi_filters`, `oxi_filters_demo`, `oxi_look`
- **payments** (57): `boost_box_ui`, `boosts_overview`, `collectible_info_ui`, `earn/`, `earn_state`, `gift_auction_bid`, `gift_auction_ui`, `gift_craft_demo`, `gift_craft_select`, `gift_craft_ui`, `gift_delete_demo`, `gift_manage_ui`, `gift_market_demo`, `gift_market_state`, `gift_market_ui`, `gift_owner_actions`, `gift_recipients_demo`, `gift_recipients_ui`, `gift_resale_buy`, `gift_resale_ui`, `gift_send_ui`, `gift_transfer_demo`, `gift_transfer_ui`, `gift_transfer_view`, `gift_value_demo`, `gift_value_ui`, `giveaway_boosts_ui`, `giveaway_create_ui`, `giveaway_info_ui`, `giveaway_pick_ui`, `giveaway_state`, `invoice_checkout`, `marketplace`, `marketplace_box`, `paid_messages_channel`, `paid_messages_privacy`, `paid_messages_send`, `paid_messages_state`, `paid_reaction_chip`, `paid_reaction_state`, `paid_reaction_ui`, `payments/`, `payments_state`, `premium_mark`, `premium_preview_state`, `premium_sticker_effect`, `premium_sticker_gate`, `premium_ui/`, `stars_gift_ui`, `start_files_state`, `start_files_ui`, `startup_failure/`, `ton_wallet_details`, `ton_wallet_money`, `ton_wallet_ui`, `wallet_notice`, `wallet_notice_demo`
- **platform** (30): `capture_access`, `capture_block`, `connection_state`, `crash_notice`, `frame_clips`, `frame_clock`, `frame_grid`, `frame_profile`, `frame_state`, `frame_trace`, `free_heap`, `host_os`, `main_title_bar`, `os_menus/`, `os_open`, `platform_cursor`, `touch_bar/`, `tray_lock`, `tray_settings`, `update_pill`, `updates`, `updates_sync_ui`, `wake_wait`, `whats_new`, `whats_new_demo`, `window_actions`, `window_chrome`, `window_control`, `window_frame`, `window_keys`
- **search** (7): `chatlist_global`, `jump_date`, `recent_hashtags_state`, `search_field_motion`, `search_fields`, `search_state`, `search_ui/`
- **settings** (42): `advanced_state`, `advanced_ui`, `app_theme/`, `appearance/`, `appearance_power`, `battery_watch`, `business/`, `business_bot_bar_ui`, `chat_appearance_dialog`, `chat_appearance_extras`, `chat_look_ui/`, `chat_setting_dialogs`, `chat_setting_dialogs_demo`, `chat_theme`, `command_shortcuts`, `glass/`, `glass_demo`, `interface_zoom/`, `keybindings/`, `language_demo`, `language_state`, `language_ui`, `mount`, `notification_settings/`, `notifications/`, `notify_delivery_state`, `notify_state`, `notify_windows/`, `proxy/`, `settings_account_ui`, `settings_phone_suggestion`, `settings_state`, `settings_ui`, `settings_window/`, `shortcut_pack`, `shortcuts`, `wallpaper`, `wallpaper_board`, `wallpaper_cache`, `wallpaper_preview`, `wallpaper_rotation`, `wallpaper_source`
- **stickers** (23): `animated_emoji`, `custom_emoji_card`, `emoji_bar`, `emoji_effect`, `emoji_sets`, `emoji_sprites`, `emoji_style_demo`, `emoji_style_ui`, `emoji_words_demo`, `emoji_words_menu`, `emoji_words_ui`, `gif_clip/`, `gifs_ui`, `hover_reaction`, `hover_reaction_geometry`, `masks_ui`, `reaction_strip`, `reactions`, `status_emoji`, `sticker_player/`, `sticker_set_box/`, `stickers_manager/`, `stickers_ui`
- **stories** (21): `stories_menu_ui`, `stories_pull_ui`, `stories_state`, `stories_strip_ui`, `story_albums/`, `story_composer`, `story_composer_music`, `story_composer_stage`, `story_editor/`, `story_insights_ui`, `story_more`, `story_page`, `story_posting`, `story_posting_boxes`, `story_posting_demo`, `story_ring`, `story_sheet/`, `story_stealth_ui`, `story_upload_strip`, `story_video_state`, `story_viewer/`
- **threads** (16): `direct_messages_admin`, `direct_messages_chat`, `direct_messages_state`, `direct_messages_tabs`, `forum_extras`, `saved_sublists`, `saved_sublists_moves`, `subsection_tabs`, `subsection_tabs_fit`, `suggested_posts_boxes`, `suggested_posts_decide`, `suggested_posts_demo`, `suggested_posts_state`, `suggested_posts_ui`, `threads`, `threads_demo`
- **users** (18): `contacts`, `contacts_import`, `peer_color_dialog`, `peer_qr/`, `presence`, `profile`, `profile_business`, `profile_cover/`, `profile_edit_save/`, `profile_modal`, `profile_panels/`, `profile_photo_sources/`, `request_share`, `secret_chats`, `sharing_request_demo`, `user_error`, `userpic_video_rows`, `userpic_videos`

### `src/telegram/requests`

- **app** (3): `edit_media_cover`, `misc`, `resend`
- **auth** (2): `auth`, `privacy`
- **bots** (3): `bots`, `web_apps`, `widgets`
- **calls** (2): `calls`, `group_calls`
- **chat_list** (2): `chat_list`, `folders`
- **chats** (1): `chats`
- **communities** (1): `communities`
- **composer** (4): `send_as`, `send_media_options`, `send_options_json`, `share_content`
- **groups** (3): `group_admin`, `groups/`, `invite_admin`
- **media** (1): `media`
- **messages** (7): `checklists`, `link_info`, `message_menu`, `messages/`, `poll_extras`, `polls`, `translate`
- **newsfeed** (1): `newsfeed`
- **payments** (6): `boosts_usernames`, `gift_market`, `giveaways`, `paid_reaction`, `payments`, `ton_wallet`
- **search** (1): `search_tabs`
- **settings** (3): `backgrounds`, `language`, `proxy`
- **stickers** (3): `masks`, `sticker_creator`, `stickers`
- **stories** (4): `live_stories`, `stories`, `story_music`, `story_reply_media`
- **threads** (3): `direct_messages`, `forum_saved`, `suggested_posts`
- **users** (6): `contacts`, `main_profile_tab`, `profile_panels`, `profile_tabs`, `secret_chats`, `users`

### `src/state (flat files)`

- **app** (43): `acks`, `answers`, `chat_order`, `chat_search_types`, `debounce`, `fetch`, `held`, `info_types`, `login_url`, `logout_notes`, `map_thumbs`, `open_view`, `optimistic`, `ownership_types`, `paged`, `paging`, `redraw`, `request_correlation`, `request_errors`, `request_kind/`, `request_purpose`, `request_rollback`, `requests`, `saved_types`, `saves`, `session_chat_caps`, `session_chat_search`, `session_date_jump`, `session_files`, `session_filters`, `session_first_unread`, `session_live_group_calls`, `session_members`, `session_outcomes`, `session_requests`, `session_saved`, `session_unread_mark`, `session_views`, `shown_history`, `submit`, `supergroup_facts`, `unread_revision`, `view_book`
- **auth** (2): `account_notices`, `session_privacy_data`
- **bots** (4): `bot_stop`, `session_bot_account`, `session_web_apps`, `web_app_types`
- **calls** (9): `call_progress`, `call_rejoin`, `call_transport`, `call_types`, `conference`, `conference_add_people`, `conference_invite`, `group_call_stage`, `session_calls`
- **chat_list** (2): `folder_order_cache`, `session_chatlist`
- **chats** (3): `chat_activity`, `chat_types`, `session_apply_chats`
- **composer** (17): `composer_link_preview`, `composer_targets`, `forwards`, `session_attach_icons`, `session_composer_topic`, `session_drafts`, `session_forward`, `session_reply`, `session_reply_keyboard`, `session_share`, `shared_media_meta`, `shared_media_months`, `shared_media_profile`, `shared_media_rows`, `shared_media_search`, `shared_media_select`, `shared_media_types`
- **groups** (8): `member_fetch_types`, `member_list`, `session_group_admin`, `session_group_edit`, `session_group_manage`, `session_links_boosts`, `session_permissions_box`, `stats_pages`
- **media** (4): `media_library`, `photo_gallery`, `session_media_scope`, `session_video_chat_caps`
- **messages** (14): `history_calendar`, `history_prune`, `history_retention`, `history_trim`, `history_types`, `scroll_memory`, `session_apply_messages`, `session_history_window`, `session_jump`, `session_message_menu`, `session_message_story`, `session_service`, `session_summary`, `session_translate`
- **newsfeed** (4): `session_similar`, `session_sponsored`, `sponsored_state`, `sponsored_types`
- **payments** (1): `session_boost_settings`
- **platform** (4): `session_connection`, `session_updates`, `session_window_chats`, `updates_sync`
- **search** (3): `search_tabs_state`, `search_types`, `session_search`
- **settings** (5): `business_bot_bar`, `notify_shown`, `session_chat_look`, `session_notifications`, `session_proxy`
- **stickers** (4): `session_reaction_notices`, `session_stickers`, `sticker_gif_types`, `sticker_paging`
- **stories** (4): `session_stories`, `story_insights`, `story_types`, `story_uploads`
- **threads** (9): `session_direct_messages`, `session_forum`, `session_subsection_tabs`, `session_thread`, `session_topic_load`, `session_topic_pins`, `thread_types`, `topic_history`, `topic_window`
- **users** (5): `profile_music`, `session_apply_users`, `session_main_profile_tab`, `session_peer_color`, `session_profile_panels`

### `src/telegram (flat files)`

- **app** (2): `envelope_interaction`, `name_accent`
- **auth** (1): `requests_privacy`
- **calls** (1): `group_call_crypto`
- **groups** (2): `requests_group_stickers`, `requests_statistics`
- **payments** (4): `requests_gifts`, `requests_paid_messages`, `requests_payments`, `requests_premium`
- **settings** (2): `requests_chat_appearance`, `requests_data_settings`
- **stickers** (2): `envelope_emoji`, `requests_emoji`
- **stories** (4): `envelope_story`, `requests_story`, `requests_story_insights`, `story_areas`
- **users** (1): `profile_accent`

