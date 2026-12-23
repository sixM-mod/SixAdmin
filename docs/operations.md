# Server operations

## Create a server from a recipe

Supply a trusted SixM server executable for your platform. The destination must be new. You can still install the panel beside an existing initialized server with `--install`.

```sh
./SixAdmin-Linux-x64 --recipe home ./sixm-server ./my-server
```

```powershell
.\SixAdmin-Windows-x64.exe --recipe home .\sixm-server.exe .\my-server
```

The installer copies SixM, runs its built-in initializer, applies the selected defaults and installs the companion and SixAdmin. Inspect `server.toml`, then start the installed panel. SixM stays stopped until you start it.

| Recipe | Discovery | Slots | Traffic cap |
| --- | --- | ---: | ---: |
| `home` | Local discovery | 8 | 30% |
| `friends` | Remote invitations without a public listing | 16 | 50% |
| `everyone` | Public listing | 64 | 60% |

Discovery is separate from the whitelist. Check router, bind and whitelist settings before using remote modes. The recipes use local files and fixed settings. They never run downloaded recipe scripts.

## Edit settings

Open **Server**. When running, saving queues a 30-second restart. Cancelling discards the queued edit. SixAdmin validates the revision again at the deadline before writing. Change the listing, welcome, tags, slots, visibility and initial world. Templates change visibility, slots and world defaults. When stopped, save and start to verify. The editor preserves unrelated configuration fields and checks that the source file has not changed since it was loaded.

The previous file is stored as `.sixadmin-<sha256>.toml` alongside `.sixadmin-pending`. These copies can contain confidential settings. Protect and retain them separately. **Roll back** restores the pending change while stopped. After a save, an unexpected exit before a valid player response or a 90-second startup timeout triggers rollback and a retry. Startup verification requires a live process and a readable player list. This cannot detect every resource failure. Rollback refuses to overwrite conflicting external edits. If it fails, stop both programs, back up the directory including hidden files and compare the files manually.

**Live world** initially shows startup defaults. Apply sends all five values. Live changes last until restart unless you choose to save traffic and pedestrian density. This also applies the other values for this run. Changing **Who can join** asks SixM to save that choice immediately. Check Console for the result, including any save failure.

## Resources, admins and chat

**Resources** scans the resources folder at startup and every 30 seconds. Autostart writes a native resource.toml and sends the corresponding live command. Lua-only manifests are listed without this switch. Check the reported running state separately. Resource and density edits keep hidden .sixadmin-*.bak copies beside the originals.

**Admins** lists saved public keys and Fluxer IDs in admins.txt. Changes use the running server. **Chat** retains the last 200 chat lines in memory. Confirm names and player numbers before moderating. The chat resource supplies names without verified identities. The console archive remains searchable.

## Updates and scheduled operations

In **Updates**, check the release manifest on fastermp.app without disconnecting players. The installed build is read from the SixM executable’s help output. The release comparison is informational. SixM verifies the signature before installation. Hourly notifications and weekly updates are opt-in. The weekly plan uses UTC, checks every five minutes after the chosen time and requests at most one restart per selected day when a newer platform package exists. The empty-server option requires a recent empty roster at handoff. New connections during the countdown are still possible. The window ends at midnight UTC. Custom update sources and disabled native updates skip the weekly handoff. Existing daily restarts are independent. Disable their update option if you only want weekly updates.

**Check and restart** asks SixM to check for a signed, compatible server build during its 30-second restart. Expect a disconnect even when no build is available. Follow Console for the actual result. SixAdmin uses `SIXM_RESTART=exit` and relaunches after exit 75. Ordinary restarts use the installed build. For automatic updates, enable **Install signed SixM updates at daily restarts** in **Operations**. The operator setting persists separately from the UTC schedule. SixAdmin sends the same native command about 30 seconds before a daily restart. **Cancel update** skips that occurrence. If the handoff window is missed, startup is unconfirmed or another restart or backup is due within two minutes of handoff, the scheduled restart proceeds on the installed build. A request or exit 75 alone does not confirm a new build. Check Console for the result. Setting `SIXM_SERVER_UPDATE=off` prevents native downloads. See [SixM's update procedure](https://git.gtahub.st/FasterMP/FasterMP/src/tag/build-199-source/docs/hosting/updates.md) for platform availability and binary rollback.

Use distinct UTC times for restarts and backups. Leave time for the previous job to finish. A daily restart can warn at 30, 15, 10, 5, 4, 3, 2 and 1 minutes and 30, 10 and 5 seconds. Late starts skip missed announcements. The optional watchdog treats 90 seconds without a recognized console status response as a possible hang. It attempts up to three restarts. Protocol changes or slow hosts can cause false positives. A process that responds to status can still have a stalled resource.

## Team and player tools

Use **Team** to create temporary viewers and moderators, revoke their sessions or delegate additional actions. The permanent accounts are set through `SIXADMIN_TEAM` at launch. The extra moderator permissions cover whole-server restarts, individual resources, live world settings and invitations for online players. Grant resource control carefully because it includes stopping resources.

In **Players**, check the ID and short key before issuing a command. Admin grants and revocations use the stock server commands and can persist in SixM. Use `admin` in Console to check. The panel samples sessions and keeps the latest observed time. Short sessions may be missed. Short keys are not unique identifiers.

On an existing server, stop SixM and choose **Server → Install companion**. The embedded resource uses the default `resources/sixadmin` directory and refuses to overwrite it. For custom directories, install the [companion folder](../companion) manually under the name `sixadmin`. Start the server, verify the resource is running and reconnect the client.

- Open **F3 → SixAdmin** for player IDs, Go To, Bring and vehicle commands. Reopen after a selection. Bring invites the other player. Stock moderation, car and car-tools permissions still apply.
- From the web panel, **Message** sends a private notice. **Warn** also records the request in the player history. SixM does not return a client read receipt.
- Server resources can listen for `sixadmin:warning` with the player ID and `sixadmin:restart` with seconds remaining at warning stages. These notifications are advisory.
- The build 191 scripting API lacks supported controls for spectating, freeze, health changes, god mode and no-clip. The menu omits them.

## Data and retention

The panel stores records in `sixadmin.sqlite3`. Use **Console** to search recent stored output and **Players → Record** to see visits and warnings. Log sampling and truncation can omit output during bursts. The live buffer holds 200 lines of up to 640 characters. Console, command and chat rows age out after about 50,000 newer journal entries. Treat archives as private. They may contain player identifiers, addresses, chat and resource logs.

Historical charts use minute samples during operation and aggregate peak players and memory plus average process CPU. They cover up to 30 days. CPU is per core. Host metrics inside containers depend on the runtime. Thread-level game timing is unavailable through stock status responses.

Optional cleanup runs when stopped, at most once per UTC day per supervisor process. It removes profiles inactive for 180 days and their visits and associated journal events. Profiles with notes or warnings are protected. Before removing data the panel creates a checked `.sixadmin-before-cleanup-*.sqlite3` copy. Keep adequate disk space and manage those copies manually. To recover, stop both programs, back up the current directory, then restore the entire panel database from a trusted copy. Server snapshots exclude the panel database and server identity.
