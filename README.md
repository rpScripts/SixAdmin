# SixAdmin

Self-hosted local dashboard for [SixM](https://github.com/traidy2222/sixm). Start a server, see who is online, act on a report and restart a resource from the same browser window. Independent community project. Early preview, tested against SixM build 191.

[Build from source](#build) · [Run locally](#run) · [Test coverage](docs/verification.md) · [Report an issue](https://github.com/rpScripts/SixAdmin/issues)

![Live SixAdmin overview with process metrics, player activity and a streaming console](docs/overview.png)

## What works

- **Overview** — process CPU, resident memory, uptime, player count and selectable one- and five-minute charts for players, CPU and memory. CPU is per core and can exceed 100%.
- **Server control** — start, stop, restart immediately or after a delay up to 24 hours, cancel a timer and retry unexpected nonzero exits up to three times. A minute of uptime resets the retry counter.
- **Console** — live output, pause, resume, filter and clear the local view. The supervisor retains the latest 200 lines in memory, truncated to 640 characters each.
- **Players** — inspect current players, kick, ban, invite, search the latest 200 profiles and add private notes. Playtime is sampled. Short keys may change or collide and are unsuitable for identity verification.
- **Moderation** — announcements, ban lists, unban by record number, whitelist controls, invitations and recent refusals. Enabling the whitelist invites everyone currently connected.
- **Resources** — find, start, stop and restart individual resources. See versions and Luau memory reported by SixM.
- **Operations** — schedule a daily restart in UTC, see the next run in local time and filter the latest 100 activity records by account, action or outcome.
- **Backups** — create and verify offline snapshots, restore server data or return to the automatic pre-restore copy.
- **Team access** — sign in as an operator, moderator or read-only viewer. Each login gets an independent session.

## Screenshots

Captured on a local SixM server with disposable headless clients. Select a screenshot to see it at full resolution.

| Live console | Connected players |
| --- | --- |
| [![Live output and console controls](docs/console.png)](docs/console.png) | [![Player list and moderation actions](docs/players.png)](docs/players.png) |
| **Moderation** | **Resources** |
| [![Announcements, bans and invitations](docs/moderation.png)](docs/moderation.png) | [![Resource status, memory and controls](docs/resources.png)](docs/resources.png) |

[![Operations including daily scheduling and activity history](docs/operations.png)](docs/operations.png)

<details>
<summary>Mobile layout at 390 px</summary>

<img src="docs/mobile.png" alt="SixAdmin in a narrow browser window" width="320">

</details>

## Offline recovery

![Verified restore and its automatic recovery point](docs/backups.png)

1. Stop SixM in the panel. Ensure no other processes are writing to this instance. Sign in as an operator and open **Backups**.
2. Choose **Create snapshot**, then **Verify**. Keep enough free space for a staged copy and a full safety snapshot during restore.
3. Confirm **Restore** to replace the covered files and directories, including removing later additions inside them. SixAdmin verifies the staged data and saves the current state first. Check the configuration before starting. To undo, restore the **Pre-restore** entry.

The default layout includes `server.toml`, `admins.txt`, `names.txt`, `bans.json`, `whitelist.json`, `whitelist-enabled.json`, `sixm-server.character-names.json`, `resources/` and `data/`. Linked files and custom resource or key paths are unsupported. Back up server identity keys, certificates, the executable, external databases and the panel database separately.

Snapshots in `.sixadmin-backups/` can contain private data and executable resources. Protect them and keep a separate off-device copy. SHA-256 checks detect differences from the manifest. They cannot authenticate the manifest itself. Only restore trusted snapshots. Retention is manual.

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

By default, sign in as `operator` with `SIXADMIN_PASSWORD`. To add named accounts, provide `SIXADMIN_TEAM` at process startup through your local secret manager. It takes a JSON object keyed by username. Each entry has a `role` and a unique `password` of at least 12 characters. Use 1–32 ASCII letters, numbers, underscores or hyphens for names. The names `operator` and `system` are reserved.

| Role | Server data and actions |
| --- | --- |
| `operator` | All panel functions including process control, resource actions, whitelist, player notes, console and operations. Treat this as privileged server access. |
| `moderator` | Online roster, moderation feed, announcements, kick, ban, ban list and unban. No raw console, player notes, whitelist edits or server controls. |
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

Sign in with separate browser profiles for simultaneous accounts. Tabs sharing a cookie use the same session. Sessions expire after eight hours. The supervisor keeps up to 64 sessions and retires the oldest when full. Signing out revokes the current session. Restart SixAdmin to change account configuration. Both environment variables are removed before launching SixM.

## Operations

Set a daily UTC time in **Operations**. The next occurrence is shown in browser-local time. When running, SixAdmin starts a countdown up to one minute before that time and sends a warning through the stock chat resource. Cancelling an active daily countdown skips that occurrence. Disable the schedule to stop future runs. Offline occurrences are skipped. A manual countdown takes precedence if already active. The daily setting persists across supervisor restarts.

The activity log records operator requests processed by the supervisor and lifecycle events. It excludes passwords, note contents, announcement text and moderation reasons. An accepted command can still be refused by SixM. The log does not cover every server event or denied HTTP request. Anyone with database access can change it.

## Operating boundaries

Use a trusted, single-user host and local browser. The HTTP listener binds to IPv4 loopback. Keep it private. Do not expose it through a public proxy, port forwarding or a shared hosting panel. Cookies are host-scoped across ports. Only run trusted local services, server binaries and resources. Use separate browser profiles and avoid sharing accounts.

SixAdmin launches SixM in its own directory, reads stdout/stderr and sends allowlisted commands over stdin. Status is streamed over server-sent events. A command acknowledgement means it was sent. Check the console for the actual SixM result. The **Native JSON** indicator appears with the proposed [SixM status commands](https://github.com/traidy2222/sixm/pull/240). These report players and resources over the same console. Stock build 191 uses English console output, which can change across builds. Both modes poll and may lag. Player selection checks the most recent ID and short key, but SixM can change between sampling and execution. Check the current target. Server restarts relaunch the same executable without invoking the SixM updater. Scheduled messages use the chat resource. One-off timers live only in memory.

The console accepts `help`, `rules`, `world`, `who`, `check`, `refresh`, `admin`, `say`, `announce`, `bans [after]`, `unban <number>`, `whitelist [on|off|refused|<after>|remove <number>]` and `start|stop|restart|ensure <resource>`. Use Players for kicks, bans and invitations. The panel answers `players` and `resources` from its latest snapshot. Database operations, granting admins, arbitrary shell commands and automatic updates are outside this panel.

Profiles, notes, the daily schedule and activity records persist in `sixadmin.sqlite3` next to the server. Protect that directory, back it up while stopped and plan your own retention policy. The console may contain private messages, addresses and identifiers. Review output before sharing. SixM remains authoritative for bans and invitations.

## Verify

```sh
pnpm lint
pnpm build
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

For the optional live test on macOS or Linux, install Python 3 and pgrep, stop any local SixAdmin instance and free TCP 34120 and UDP 39148. Build the [tested SixM revision](https://github.com/traidy2222/sixm/tree/28f5469c54c106a61714d628d678f08ec5fd928b) with `cargo build -p sixm-server` in the upstream checkout. Run this from SixAdmin:

```sh
python3 tests/live.py /path/to/sixm/target/debug/sixm-server --legacy
# Use --native instead when testing the status patch from SixM PR 240.
```

The test copies the supplied executable into a disposable directory, creates a fresh configuration, connects SixM headless clients, exercises moderation and resource controls, and deliberately kills the test child to verify recovery. It never uses the original server directory for data.

## Roadmap

Interactive Windows validation and upstream review are pending. See [verification notes](docs/verification.md) for tested scope.

## Contributing

Try a disposable server first. In a bug report, include your OS, SixM build, SixAdmin revision, steps to reproduce and the result you expected. Redact logs, addresses and player identifiers. Never attach server keys, operator credentials, databases or an entire server directory.

GPL-3.0-only. SixM is distributed separately. See [frontend notices](docs/frontend-notices.txt) for bundled UI dependencies.
