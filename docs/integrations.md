# Optional integrations

All integrations are off by default. SixAdmin works locally without Discord, Python, a public proxy or Docker.

## Public status

Set your community details in **Community**. Upload a PNG, JPEG or WebP up to 5 MB. The browser resizes it to at most 112 pixels and saves a PNG in the panel preferences. Alternatively use an HTTPS URL you control. Add up to twelve custom HTTPS links. Enable the page and visit [the local status page](http://127.0.0.1:34120/status). The page polls every ten seconds. Check [the JSON response](http://127.0.0.1:34120/api/status) before publishing. The API returns 404 while disabled. The page shell can still load.

- The name, description, player count, capacity, state, uptime, detected build and configured branding become public.
- Publishing names with sampled session durations and publishing the invite code are separate choices. The code requires compatible discovery settings. A configured public join address or published invite also shares the certificate fingerprint while running. Only publish access details intended for everyone. A visible fingerprint can be used to derive the invite code.
- A GET to `/health` returns the panel version and availability. Game state comes from the status API.
- Enabling the page leaves the private listener local. For remote visitors, use a **dedicated HTTPS hostname** with an exact route allowlist for GET requests. Keep the operator panel on loopback. Do not forward credentials or expose any other endpoints.

Example Nginx locations inside the dedicated TLS virtual host, with the proxy on the same machine as SixAdmin:

```nginx
location ~ ^/(status|api/status|icon\.svg|assets/[A-Za-z0-9._-]+)$ {
    limit_except GET { deny all; }
    proxy_set_header Host 127.0.0.1:34120;
    proxy_set_header Cookie "";
    proxy_set_header Authorization "";
    proxy_set_header Origin "";
    proxy_pass http://127.0.0.1:34120;
}
location / { return 404; }
```

## Docker Compose

The [Compose example](../compose.yaml) runs SixAdmin as the only supervisor of an initialized, writable Linux server directory. Stop other supervisors before using it. It uses a read-only mount for the panel executable. SixM and the panel must match the architecture and runtime of the container.

1. Set `SIXADMIN_BINARY` and `SIXM_DIRECTORY` to absolute host paths. Make the Linux binaries executable. Set `SIXADMIN_UID` and `SIXADMIN_GID` to the owner of the server folder. Both default to 1000.
2. Supply `SIXADMIN_PASSWORD` and optionally `SIXADMIN_TEAM` through the environment of the Compose process. Keep secrets out of files in source control.
3. Run `docker compose up -d`. Visit [the dashboard](http://127.0.0.1:34120) and start SixM. The example forwards game UDP port 30120. Match it to your game configuration.
4. Stop the game in the dashboard before `docker compose down`. The host directory holds the data.

`SIXADMIN_CONTAINER=1` binds the admin listener to all interfaces **inside the container**. Keep the host publication on 127.0.0.1 and the container network isolated. Never enable this flag on the host. Keep the Docker socket outside the container.

## Discord and HTTPS webhooks

Run [the worker](../integrations/bridge.py) separately on the same trusted host. It signs in with a dedicated `bridge` username and role configured in the panel's `SIXADMIN_TEAM`. The service role can read the roster and request invitations, including while only webhooks are configured. Use an independent random password. Supply it to the worker as `SIXADMIN_BRIDGE_PASSWORD`. Never give the worker the operator password.

Use a private working directory and a Python virtual environment. Install the pinned worker dependency with `python -m pip install -r integrations/requirements.txt`. Run `python -m unittest integrations.test_bridge` for offline tests. Set the relevant environment variables before starting `python integrations/bridge.py`.

| Variable | Purpose |
| --- | --- |
| `SIXADMIN_WEBHOOK` | Optional HTTPS endpoint receiving changed status as a JSON POST. Keep webhook URLs secret. |
| `SIXADMIN_DISCORD_TOKEN` | Token of a dedicated Discord application with bot and application commands access. |
| `SIXADMIN_GUILD` | Guild ID for commands and status. |
| `SIXADMIN_STAFF_ROLE` | Role ID allowed to use staff commands. |
| `SIXADMIN_CHANNEL` | Text channel ID where the bot can send and edit its status embed. |
| `SIXADMIN_MEMBER_ROLE` | Optional role ID enabling the linked-member command. |

Starting a configured Discord worker registers individual commands in that guild and posts or updates a status embed. Keep the generated `sixadmin-message-id` file in the worker directory. The worker checks every 30 seconds. Webhooks contain server name, state, counts, capacity and pending restart timestamp. Changes between polls can be missed. If the worker or panel is unavailable, the last Discord message may become stale.

- Staff can use `/players` for a private roster and `/invite` with an online player number and current short key. Check the server response.
- For role-based invitations, set a member role and maintain a private `sixadmin-members.json` alongside `server.toml`. Map each verified Discord user ID string to that player's full 64-digit hexadecimal SixM public key. Confirm ownership independently. Keep this file outside public web roots, backups shared with others and Git.
- `/whitelist` uses the requesting member's Discord ID and role. The panel looks up the key locally. This is an invitation at request time. Removing a role does not revoke a previous SixM invitation. To revoke it, remove the association, remove the invitation by record number and disconnect the player if appropriate.
- Keep the stock moderation resource enabled. The worker reports whether a request reached the panel. SixM decides whether to accept it.

For the underlying interfaces see [SixM invitations](https://git.gtahub.st/FasterMP/FasterMP/src/tag/build-199-source/docs/hosting/admin.md#invitations) and the [discord.py interaction API](https://discordpy.readthedocs.io/en/stable/interactions/api.html).
