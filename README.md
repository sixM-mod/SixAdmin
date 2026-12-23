# SixAdmin

Self-hosted local dashboard for SixM servers, now called [FasterMP](https://git.gtahub.st/FasterMP/FasterMP). Start a server, see who is online, act on a report and restart a resource from the same browser window. Independent community project. Tested with build 199. The server program is still called `sixm-server`, and SixM below means FasterMP.

[Download preview installers](https://github.com/sixM-mod/SixAdmin/releases) · [Build from source](#build) · [Run locally](#run) · [Test coverage](docs/verification.md) · [Report an issue](https://github.com/sixM-mod/SixAdmin/issues)

![SixAdmin overview with process metrics, player activity and a streaming console](docs/overview.png)

## Install on Windows or Linux

Use the [latest preview](https://github.com/sixM-mod/SixAdmin/releases) on an initialized, trusted SixM server. SixM is distributed separately. Start with a disposable server. Only one supervisor should control the folder.

| Platform | Download | Start |
| --- | --- | --- |
| Windows x64 | `SixAdmin-Windows-x64.exe` | Double-click the executable. |
| Linux x64 | `SixAdmin-Linux-x64` | Mark executable in Properties and open in a terminal, or run `chmod +x SixAdmin-Linux-x64 && ./SixAdmin-Linux-x64`. |

1. Check the download against `SHA256SUMS` using PowerShell `Get-FileHash` or Linux `sha256sum`. Preview binaries are unsigned.
2. Place the download beside `sixm-server` (Windows uses `sixm-server.exe`) and `server.toml`, then launch it. If launched elsewhere, paste the server folder when prompted. Use a writable local filesystem with hard-link support. No administrator privileges, service installation or package manager required.
3. Choose and confirm a password of at least 12 characters. Sign in as `operator` at [the local dashboard](http://127.0.0.1:34120). Keep the terminal open. SixM stays stopped until you start it from the dashboard.
4. Launch the installed `sixadmin` or `sixadmin.exe` next time. The password lasts for that session. For an unattended launch set `SIXADMIN_PASSWORD` through your secret manager and `SIXADMIN_NO_BROWSER=1`. For installation only, run the download with `--install "/path/to/server"`.

Setup refuses to replace an existing binary. For updates stop SixM, exit SixAdmin, back up the directory and move the old panel executable aside before installing again. To uninstall, remove only the installed panel executable. The SQLite database, snapshots and server files stay in place.

## New in 0.4 preview

Use build 192 or newer for all five features. [Download the current server](https://fastermp.app/download). Back up the entire installation with both processes stopped before upgrading. The panel adds two tables to its own database. For existing companion installations, move the backed-up `resources/sixadmin` folder outside `resources`, then install companion 1.1 from **Server** while SixM is stopped. Merge any local customizations separately. The installer refuses to overwrite an existing folder.

- **Live map** shows players on a scaled coordinate grid per zone. Select a marker or list entry to use player actions. Companion positions arrive about every two seconds and expire after six seconds. The panel keeps them in memory. Running the resource outside SixAdmin can expose coordinates and reports in raw server logs.
- **Reports** accepts `/report <message>` from players, up to 240 bytes every 30 seconds. Operators and moderators can claim a report, add internal notes and reopen closed reports. The owner or an operator can release or close it. The panel shows the oldest 100 open reports, 50 most recently created closed reports and the latest 25 changes per report. Older records remain in the database.
- **Server health** checks panel-managed configuration, resource inventory, inactive chat and autostart discrepancies. Inventory checks cover the default resources directory.
- **Admin tag** on Server previews the server default. Save and restart to apply it. Players may have individual overrides.
- **Player activity** in Players combines sampled joins and departures, submitted moderation actions, reports, deaths and respawns for operators. Refresh to see new activity. Events can be missed before the first roster sample. Short keys may collide.

Positions, report intake and life events require the running companion. Build 191 lacks life events and the native admin tag.

## 0.3 preview

Start with [server recipes, live controls and recovery](docs/operations.md) or set up [Docker, community status, Discord and webhooks](docs/integrations.md). Choose **Deutsch** at sign-in for German navigation and common controls. Some guidance, errors and server output remain in English.

Back up the complete directory while both processes are stopped before upgrading. Version 0.3 adds console output, player sessions and performance history to [SixAdmin's own SQLite file](#database-isolation). No SixM schema changes are required. Public status, hang recovery, profile cleanup and external integrations are opt-in.

## What works

- **Overview** — process CPU, resident memory, uptime, player count and selectable one- and five-minute charts for players, CPU and memory. Operators also see host load, disk space and historical charts for 24 hours, 7 days and 30 days. CPU is per core and can exceed 100%.
- **Server** — edit listing and startup settings offline or with a 30-second restart and rollback, change live time, weather, traffic, pedestrians and reach, install the F3 companion and save traffic and pedestrian density for startup.
- **Updates** — compare installed and published builds without restarting, opt into hourly checks, schedule weekly updates and inspect the update log.
- **Admins** — review saved game administrators, grant access and revoke listed keys.
- **Chat** — search recent live messages and confirm moderation actions against the current roster.
- **Server control** — start, stop, restart immediately or after a delay up to 24 hours, cancel a timer and retry unexpected nonzero exits up to three times. A minute of uptime resets the retry counter.
- **Console** — live output, pause, resume, filter and clear the local view. Recall commands with Up and Down. Operators can search the persistent archive. The supervisor retains the latest 200 lines in memory, truncated to 640 characters each.
- **Players** — inspect current players and session durations, kick, ban, invite, search saved profiles, review sessions, add private notes and change in-game admin rights. The companion adds private messages and recorded warnings. Playtime is sampled. Short keys may change or collide and are unsuitable for identity verification.
- **Moderation** — announcements, ban lists, unban by record number, whitelist controls, invitations and recent refusals. Enabling the whitelist invites everyone currently connected.
- **Resources** — list installed resources, toggle manifest autostart, start, stop and restart individual resources. See versions and Luau memory reported by SixM.
- **Operations** — schedule up to 12 daily restarts in UTC, optionally install signed SixM updates, see the next run in local time and filter the latest 100 activity records by account, action or outcome.
- **Appearance** — preview custom accent colors, four typefaces and five text sizes for your team.
- **Backups** — schedule daily snapshots with optional rotation, create and verify offline snapshots, restore server data or return to the automatic pre-restore copy.
- **Team access** — sign in as an operator, moderator or read-only viewer. Each login gets an independent session. Operators can add temporary accounts and grant individual permissions.
- **Claim server** — expand your public listing on [SixM.cc](https://sixm.cc/servers/), choose **Claim server** and generate a five-minute code. In **Community**, the main operator can check the account and sign after comparing the SixM ID. Use only a code from your own account. The default server key stays local. Select the separate story listing only for a split server. Release the claim under **Account → My servers** before handing over a server.
- **Community** — optional, read-only page with custom links, logo upload or URL, build, join information and a switch for publishing player names with session durations.

## Screenshots

The screenshots show the current dashboard with simulated server activity and fictional players. Select a screenshot to see it at full resolution.

| Live console | Connected players |
| --- | --- |
| [![Live output and console controls](docs/console.png)](docs/console.png) | [![Player list and moderation actions](docs/players.png)](docs/players.png) |
| **Moderation** | **Resources** |
| [![Announcements, bans and invitations](docs/moderation.png)](docs/moderation.png) | [![Resource status, memory and controls](docs/resources.png)](docs/resources.png) |
| **Server settings** | **Operations** |
| [![Live world controls and server settings](docs/server.png)](docs/server.png) | [![Restart schedule and activity history](docs/operations.png)](docs/operations.png) |

<details>
<summary>Mobile layout at 390 px</summary>

<img src="docs/mobile.png" alt="SixAdmin in a narrow browser window" width="320">

</details>

## Dashboard appearance

Operators can open **Appearance**, pick a preset or custom color and preview the typeface and size. Save to apply the theme to all signed-in sessions. The panel rejects dark accents that would make controls hard to read. Choose **Defaults** and save to return to Inter at 14 px and cyan (`#A4DEFB`).

![Dashboard appearance editor and live preview](docs/appearance.png)

## Automatic backups

In **Backups**, pick a daily UTC time and confirm the restart and retention policy. The next run appears in local time. Use a different time from the daily restart. Leave enough time between the two jobs.

- A running server gets a chat warning up to 60 seconds ahead. SixAdmin stops it, waits for a clean exit, takes and verifies a local snapshot, then starts it again. A stopped server stays stopped. The panel must stay open. Missed runs are not replayed.
- Cancel the countdown to skip today's run. An overlapping restart or unclean shutdown can skip a backup. Check **Operations** for the outcome. A failed backup does not prevent a planned relaunch.
- **Keep all** is the default. Optionally keep the latest 7, 14 or 30 automatic snapshots. Rotation runs after a verified snapshot and leaves manual and pre-restore snapshots alone. Monitor free space and keep separate off-device copies.

![Daily backup settings and verified automatic snapshot](docs/backups.png)

## Offline recovery

1. Stop SixM in the panel. Ensure no other processes are writing to this instance. Sign in as an operator and open **Backups**.
2. Choose **Create snapshot**, then **Verify**. Keep enough free space for a staged copy and a full safety snapshot during restore.
3. Confirm **Restore** to replace the covered files and directories, including removing later additions inside them. SixAdmin verifies the staged data and saves the current state first. Check the configuration before starting. To undo, restore the **Pre-restore** entry.

The default layout includes `server.toml`, `admins.txt`, `names.txt`, `bans.json`, `whitelist.json`, `whitelist-enabled.json`, `sixm-server.character-names.json`, `resources/` and `data/`. Linked files and custom resource or key paths are unsupported. Back up server identity keys, certificates, the executable, external databases and the panel database separately.

Snapshots in `.sixadmin-backups/` can contain private data and executable resources. Protect them and keep a separate off-device copy. SHA-256 checks detect differences from the manifest. They cannot authenticate the manifest itself. Only restore trusted snapshots. Manual and pre-restore copies require manual retention.

Replacement happens one path at a time. If interrupted, SixAdmin blocks startup when it sees `.sixadmin-backups/restore-in-progress`. Keep the server stopped, copy the entire directory including hidden files elsewhere, and use the marker to locate the safety snapshot and staged originals. Recover the covered paths from a verified consistent copy and check them against the manifest before clearing the marker.

## Build

Install Node.js 24, pnpm 12.29.0 and stable Rust with a C toolchain for bundled SQLite. On Windows use the MSVC Rust toolchain with Visual Studio C++ Build Tools. Run from this repository.

```sh
pnpm install --frozen-lockfile
pnpm build
cargo build --locked --release
```

Build the UI before Cargo. The release executable embeds the UI. Rebuild both after frontend changes. For development, keep the working directory at the repository root and use the debug binary after building the UI.

## Run

1. Use a dedicated test folder with a trusted SixM server executable. Run `sixm-server init` in that folder and review `server.toml`. For a private local test set `who = "home"`, `bind = "127.0.0.1:30120"` and `open_port = false`. Leave the stock chat and moderation resources enabled.
2. Stop any previous instance and disable competing process managers for this server. SixAdmin owns the child process. It cannot attach to a running service.
3. Set a unique operator password of at least 12 characters. Start SixAdmin with the path to the executable beside the config.

Bash on Linux or macOS:

```bash
read -rsp 'Operator password: ' SIXADMIN_PASSWORD
echo
SIXADMIN_PASSWORD="$SIXADMIN_PASSWORD" ./target/release/sixadmin /path/to/sixm-server
unset SIXADMIN_PASSWORD
```

PowerShell 7 on Windows:

```powershell
$env:SIXADMIN_PASSWORD = Read-Host "Operator password" -MaskInput
try { .\target\release\sixadmin.exe C:\SixM\sixm-server.exe }
finally { Remove-Item Env:SIXADMIN_PASSWORD }
```

4. Open **http://127.0.0.1:34120**, sign in and choose **Start server**. Use **Stop** before closing the supervisor. Signing out leaves SixM running. Ctrl+C in the supervisor requests shutdown. Allow up to 20 seconds for flushing before forced exit.

## Team access

### Optional SixM.cc sign-in

Sign in to [SixM.cc](https://sixm.cc), open **Account → SixM ID** and copy your ID. In the corresponding permanent named account in `SIXADMIN_TEAM`, add a `sixm_id` string alongside `role` and `password`. Verify the ID with its owner before assigning a role. Restart SixAdmin and choose **Sign in with SixM** on the same computer. Confirm the request on SixM.cc. This requires HTTPS access to sixm.cc and a local panel at `http://127.0.0.1:34120/`.

The panel checks the returned ID against the configured team. A mapping can be used once per team and is unavailable for temporary users, the built-in operator or a bridge. A named operator can use it. Password login remains available. The website and panel have independent sessions. Sign out of both on a shared device. Remove the mapping and restart the panel to revoke this login method.

### Local sign-in

By default, sign in as `operator` with `SIXADMIN_PASSWORD`. To add named accounts, provide `SIXADMIN_TEAM` at process startup through your local secret manager. It takes a JSON object keyed by username. Each entry has a `role` and a unique `password` of at least 12 characters. Use 1–32 ASCII letters, numbers, underscores or hyphens for names. The names `operator` and `system` are reserved.

| Role | Server data and actions |
| --- | --- |
| `operator` | All panel functions including process control, resource actions, whitelist, player notes, console and operations. Treat this as privileged server access. |
| `moderator` | Online roster, live map, reports, moderation feed, announcements, kick, ban, ban list and unban. Private notices and warnings with the companion. Operators can separately grant restart, resource, world and online invitation access. |
| `bridge` | Service account for the optional integration worker. Online roster, status and invitation requests only. |
| `viewer` | Metrics, player count and resource status. No player identities, notes, activity log, console or actions. |

For a temporary local test with one moderator, start from the repository root with Python 3 installed. The launcher prompts for both passwords without echoing them.

```bash
python3 - <<'PYTHON'
import getpass, json, os
os.environ["SIXADMIN_PASSWORD"] = getpass.getpass("Operator password: ")
os.environ["SIXADMIN_TEAM"] = json.dumps({
    "staff": {"role": "moderator", "password": getpass.getpass("Staff password: ")}
})
os.execl("./target/release/sixadmin", "sixadmin", "/path/to/sixm-server")
PYTHON
```

Sign in with separate browser profiles for simultaneous accounts. Tabs sharing a cookie use the same session. Sessions expire after eight hours. The supervisor keeps up to 64 sessions and retires the oldest when full. Signing out revokes the current session. Restart SixAdmin to change permanent accounts. Additional permissions persist by username for configured moderators. Review them before reusing a name. Temporary accounts and their permissions are kept in memory. Both environment variables are removed before launching SixM.

## Operations

Enter comma-separated UTC times in **Operations**, for example `04:00,16:00`. The next occurrence is shown in browser-local time. A running server gets staged warnings through stock chat starting up to 30 minutes ahead. The cancellable daily countdown starts in the final minute. Cancelling an active daily countdown skips that occurrence. Disable the schedule to stop future runs. Offline occurrences are skipped. A manual countdown takes precedence if already active. The daily setting persists across supervisor restarts.

### Automatic SixM updates

As an operator, enable **Operations → Install signed SixM updates at daily restarts** and set a daily restart time. This option defaults to off and stays saved when you disable the schedule. It never starts an offline server. Manual timers, crash recovery and backup restarts keep the installed build.

SixAdmin hands the last 30 seconds to SixM. Use **Cancel update** during that countdown to skip this occurrence. SixM restarts even if the build is current. Check **Operations** for the request and **Console** for the actual result. A compatible signed release, a writable installation and native updates enabled in SixM are required. See [update and rollback details](docs/operations.md).

The activity log records operator requests processed by the supervisor and lifecycle events. It excludes passwords, note contents, announcement text and moderation reasons. An accepted command can still be refused by SixM. The log does not cover every server event or denied HTTP request. Anyone with database access can change it.

## Operating boundaries

Use a trusted, single-user host and local browser. The native HTTP listener binds to IPv4 loopback. The Compose example publishes the panel to host loopback. Keep all administration routes private. See the [public route allowlist](docs/integrations.md#public-status) before configuring a proxy. Cookies are host-scoped across ports. Only run trusted local services, server binaries and resources. Use separate browser profiles and avoid sharing accounts.

SixAdmin launches SixM in its own directory, reads stdout/stderr and sends allowlisted commands over stdin. Status is streamed over server-sent events. A command acknowledgement means it was sent. Check the console for the actual SixM result. On build 192 and newer, **Native JSON** indicates that SixAdmin reads structured player and resource reports from the console. Stock build 191 uses English console output, which can change across builds. Both modes poll and may lag. Player selection checks the most recent ID and short key, but SixM can change between sampling and execution. Check the current target. Ordinary restarts relaunch the same executable. The SixM updater runs on **Check and restart** and on eligible weekly or daily restarts with automatic updates enabled. Scheduled messages use the chat resource. One-off timers live only in memory.

The console accepts `help`, `rules`, `world`, `who`, `check`, `refresh`, `admin`, `say`, `announce`, `bans [after]`, `unban <number>`, `whitelist [on|off|refused|<after>|remove <number>]` and `start|stop|restart|ensure <resource>`. Use Players for kicks, bans and invitations. The panel answers `players` and `resources` from its latest snapshot. Use the dedicated Players and Server controls for admin grants and updates. Shell commands and direct database operations are unavailable.

## Database isolation

SixAdmin stores its tables in `sixadmin.sqlite3` beside `sixm-server` and `server.toml`. It never adds tables to SixM's databases. SixM and its resources can use the same table names in their own files.

| SixAdmin tables | Contents |
| --- | --- |
| `profiles`, `visits` | Player history, notes and sessions |
| `journal`, `metrics` | Console output, player activity and performance samples |
| `reports`, `report_events` | Reports, assignments, notes and status changes |
| `operations`, `daily`, `preferences` | Activity log, restart schedule and panel settings |

Server snapshots include `data/` and exclude `sixadmin.sqlite3`. Back up the panel file separately with SixAdmin stopped. Protect it and plan your own retention policy. The console may contain private messages, addresses and identifiers. Review output before sharing. SixM remains authoritative for bans and invitations.

## Verify

```sh
pnpm lint
pnpm build
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

For the live test, install Python 3 and (on macOS or Linux) pgrep, stop any local SixAdmin instance and free TCP 34120 and UDP 39148. Build [FasterMP 199](https://git.gtahub.st/FasterMP/FasterMP/src/tag/build-199-source) with `cargo build --locked -p sixm-server` in the upstream checkout. Run this from SixAdmin:

```sh
python3 tests/live.py /path/to/sixm/target/debug/sixm-server --native
```

The test copies the supplied executable into a disposable directory, creates a fresh configuration, connects SixM headless clients, exercises moderation and resource controls, checks scheduled backup and restore, and on Unix kills the test child to verify recovery. It never uses the original server directory for data.

## Roadmap

Interactive Windows validation and upstream review are pending. See [verification notes](docs/verification.md) for tested scope.

## Contributing

Try a disposable server first. In a bug report, include your OS, SixM build, SixAdmin revision, steps to reproduce and the result you expected. Redact logs, addresses and player identifiers. Never attach server keys, operator credentials, databases or an entire server directory.

GPL-3.0-only. SixM is distributed separately. See [frontend notices](docs/frontend-notices.txt) for bundled UI dependencies.
