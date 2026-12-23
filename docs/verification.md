# Preview verification

The first end-to-end pass used Apple Silicon macOS, the release build of SixAdmin and the upstream SixM build 191 server at commit 28f5469c54c106a61714d628d678f08ec5fd928b. The stock headless bot connected over local UDP. The original screenshots used disposable test clients and the default resource set. The beta 4 README gallery uses simulated data in the production frontend.

| Area | Observed |
| --- | --- |
| Browser | Sign in, live updates, process metrics, player activity, console filter and pause, notes, resource controls and moderation. Checked desktop at 1440 × 900 and all five tabs at 390 × 844. |
| Server | Start, stop, delayed and immediate restart, cancellation, recovery after the child was killed. |
| Moderation | Announcement, invitation add/remove, whitelist on/off, kick, ban, rejected reconnect, unban and successful rejoin with the same test key. |
| Resources | 18 discovered. Stopped, started and restarted the stock bug resource. |
| Access | Anonymous events and incorrect password rejected, foreign origin rejected, multiline and unsupported commands rejected, logout invalidates access. |

Run the reproducible integration suite in [tests/live.py](../tests/live.py) after changing the parser or supervisor. Windows and Linux CI also build the pinned upstream server and run the live installer suite before uploading binaries. A successful build alone does not establish interactive support on another OS.

The expanded suite also passed with a stock SixM test server inside a Linux ARM64 container. It checks three separate sessions, filtered event streams, operator actions, rejected moderator and viewer mutations, independent logout, a persisted schedule and activity entries. The browser test set a UTC restart for the next minute, observed the countdown and shutdown, and confirmed the server returned with the following day selected.

A graphical game client, remote players, a Windows desktop session and long-running production load remain outside these tests. No endorsement by the SixM or txAdmin teams is implied.

## Recovery and status preview

On Apple Silicon, the live suite passed with both stock build 191 and the proposed JSON commands at c065fe9. The patched server also passed on Linux ARM64. Each run restored a SQLite fixture, checked the pre-restore recovery point, rejected a modified backup and reconnected a headless client. The JSON commands cover player and resource listings only.

An operator also created, verified and restored a snapshot in Chromium. A local configuration edit disappeared after restore and a pre-restore entry appeared. Restarting showed Native JSON and disabled the backup controls. The recovery page fit a 390-pixel viewport. Power-loss recovery and large datasets remain untested.

## Portable setup, schedules and appearance

The installer suite uses a disposable, initialized folder containing spaces. It checks installation, refusal to overwrite, unchanged configuration, startup of the installed binary, operator preferences, role restrictions, cancellation of a scheduled backup and a second countdown that reaches its actual UTC time. It checks the resulting automatic snapshot, relaunch, verification and restore. The Unix suite also exercises crash recovery.

In Chromium, an operator changed the accent, font and size. A separate viewer received the same accent. At 390 × 844 the appearance editor, backup schedule and overview fit horizontally with monospace at 17 px. An offline scheduled backup produced a verified automatic recovery point and left the server stopped. The screenshots use disposable data.

## 0.3 preview

The installer suite also exercises the offline settings editor, rollback, community field filtering, multiple restart times and backup conflicts, temporary account creation and revocation, restricted Discord invitation requests with fictional bindings, the companion server script, notices, player sessions and the metrics archive. It sets `SIXM_SERVER_UPDATE=off` to verify the complete native update restart and supervisor handoff on exit 75 without replacing the pinned executable.

A local Chromium pass exercised the sign-in language switch, live weather changes and resulting SixM output, permission changes, updating, saving an offline configuration and starting with the new name. All eleven operator sections and the public status page fit at 390 CSS pixels. The Mac update check returned to build 191 because no compatible binary was available. The home recipe and Compose health route were also exercised in a Linux ARM64 test environment.

Run the optional worker tests with `python -m unittest integrations.test_bridge` after installing its requirements. Those tests use mocked interactions and destinations. They do not prove delivery to a live Discord guild or external webhook. Interactive F3 operation, a replacement with a newer signed build and long-term chart accuracy require separate validation.

## 0.4 preview

The native suite ran against Build 192 at `8ec6718187820710f8e29fbfbd236937ed0bab04`. On Apple Silicon a walking bot submitted a report, died and respawned. The test checked the streamed position, report assignment, notes, closure and reopening, role filters, player timeline, saved admin tag and database isolation. The server accepted the configuration. Tests use the locally compiled release source and headless clients.

In Chromium with two local bots, an operator previewed and saved a Staff tag, started the server, selected a player on the zone grid, opened the player timeline and assigned, annotated and closed a report. Stopping the autostart resource `bug` changed health from 20/20 to 19/20 and identified the stopped resource. The new views fit at 390 CSS pixels. In-game rendering of nameplates and chat, interactive gameplay and high player counts remain unverified.

## FasterMP build 199

SixM was renamed FasterMP in December 2026 and moved to [its own Git server](https://git.gtahub.st/FasterMP/FasterMP/src/tag/build-199-source). The commits of builds 191 and 192 named above are no longer public, so CI now builds tag `build-199-source`. The native suite passed against it on Apple Silicon on 23 December 2026. The console format of build 191 is still supported but no longer tested.
