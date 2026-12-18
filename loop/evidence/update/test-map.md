# Updater regression map

At f8eef60, tests/test_updater.py defines 28 test functions. Four parameterized functions expand to 37 cases. Names below are relative to update::tests. The native helper records outcomes in last-update.json. The old Python helper's numeric exit codes are no longer an application interface.

| Python test | Rust coverage or boundary |
| --- | --- |
| test_main_channel_finds_each_change_on_main | main_changes verifies label, notes, target, branch, unchanged checkout and current status after advancement. |
| test_releases_channel_ignores_main_until_a_release | releases_only checks metadata absence, release notes and the fetched tag commit. |
| test_a_folder_ahead_of_the_release_is_up_to_date | ahead |
| test_modified_copies_are_only_told | edited, diverged, feature, unconfigured exercise all four reasons and check the working file and HEAD. |
| test_a_fork_without_changes_updates_from_the_original | fork changes origin to an unusable remote while fetching the configured original. |
| test_off_never_checks | off |
| test_zip_download_gets_a_link | zip_link checks both new and old tags for an unmanaged copy. Installer-managed releases can now update without Git. |
| test_a_version_that_failed_is_not_tried_again | skip_bad checks rejection and the next commit. final-rust.log covers release tags. |
| test_helper_installs_and_starts_the_new_version | starts_new, daily_build |
| test_helper_goes_back_when_the_new_version_fails | selfcheck_failure and crash check failure reason, restored pointer and HEAD, old executable launch and bad-version record. |
| test_helper_installs_dependencies_when_they_change | No pip in the native distribution. bridge-proof.log exercises the original helper installing changed Python dependencies. |
| test_helper_skips_dependencies_when_they_did_not_change | Python only. Native updates stage whole packages. The bridge always changes dependencies and does not exercise unchanged pip inputs. |
| test_helper_goes_back_when_dependencies_fail_to_install | Python only. The bridge exercises reinstall during rollback after a failed self-check. It does not inject pip failure. Native staging errors occur before activation. |
| test_helper_never_touches_a_folder_edited_after_the_check | late_edit |
| test_helper_moves_a_detached_release_checkout | detached tests a detached source checkout. Installed release updates switch executable directories. |
| test_update_never_begins_while_yappr_is_in_use | busy_always_defers covers the shared App::busy signal for recording, paste, meeting, notes and reading. Individual desktop signal wiring belongs to the integrated host. |
| test_once_an_update_begins_nothing_new_starts | handoff_exclusion checks the updater holds the host gate during launch and releases it on failure. Host enforcement on hotkeys and meetings requires integrated testing. |
| test_check_now_answers_even_while_a_background_check_runs | manual_during_background blocks discovery, submits check_now and waits for the ready notification. |
| test_first_automatic_check_runs_soon_after_boot | initial_check, final-rust.log |
| test_helper_ends_a_new_version_that_hangs_and_goes_back | hang checks the actual fixture PID has exited, reason, rollback and restart. |
| test_tray_has_check_for_updates_now | The tray is outside the module and absent on this skeleton. manual_during_background tests its public callback. Exact menu text and binding remain an integration check. |
| test_helper_never_undoes_a_commit_made_after_the_check | late_commit, rollback_keeps_later_commit |
| test_a_commit_or_branch_switch_after_the_check_is_left_alone | commit_before_staging, late_commit, late_branch |
| test_going_forward_is_only_ever_a_fast_forward | fast_forward_only presents a plan whose recorded HEAD matches a divergent checkout. |
| test_the_real_selfcheck_loads_every_module | Python module imports do not apply. starts_new and selfcheck_failure exercise real subprocesses. The skeleton lacks an integrated self-check. bridge-proof.log includes the restored Python self-check. |
| test_helper_leaves_a_yappr_started_meanwhile_running | already_running uses a real named Windows mutex before switching. |
| test_helper_keeps_a_yappr_started_during_the_install | started_during_install creates a mutex after switching and verifies the trial succeeds without a second launch. |
| test_version_numbers_compare_by_leading_digits | versions |
