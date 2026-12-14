# SixAdmin

Local, single-operator dashboard for [SixM](https://github.com/traidy2222/sixm). Start a server, see who is online, act on a report and restart a resource from the same browser window. Independent community project. Early preview, tested against SixM build 191.

[Build from source](#build) · [Run locally](#run) · [Test coverage](docs/verification.md) · [Report an issue](https://github.com/rpScripts/SixAdmin/issues)

![Live SixAdmin overview with process metrics, player activity and a streaming console](docs/overview.png)

## What works

- **Overview** — process CPU, resident memory, uptime, player count and a rolling five-minute chart. CPU is per core and can exceed 100%.
- **Server control** — start, stop, restart immediately or after a delay up to 24 hours, cancel a timer and retry unexpected nonzero exits up to three times. A minute of uptime resets the retry counter.
- **Console** — live output, pause, resume, filter and clear the local view. The supervisor retains the latest 200 lines in memory, truncated to 640 characters each.
- **Players** — inspect current players, kick, ban, invite, search the latest 200 profiles and add private notes. Playtime is sampled. Short keys may change or collide and are unsuitable for identity verification.
- **Moderation** — announcements, ban lists, unban by record number, whitelist controls, invitations and recent refusals. Enabling the whitelist invites everyone currently connected.
- **Resources** — find, start, stop and restart individual resources. See versions and Luau memory reported by SixM.

## Screenshots

Captured on a local SixM server with disposable headless clients. Select a screenshot to see it at full resolution.

| Live console | Connected players |
| --- | --- |
| [![Live output and console controls](docs/console.png)](docs/console.png) | [![Player list and moderation actions](docs/players.png)](docs/players.png) |
| **Moderation** | **Resources** |
| [![Announcements, bans and invitations](docs/moderation.png)](docs/moderation.png) | [![Resource status, memory and controls](docs/resources.png)](docs/resources.png) |

<details>
<summary>Mobile layout at 390 px</summary>

<img src="docs/mobile.png" alt="SixAdmin in a narrow browser window" width="320">

</details>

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

## Operating boundaries

Use a trusted, single-user host and local browser. The HTTP listener binds to IPv4 loopback. Keep it private. Do not expose it through a public proxy, port forwarding or a shared hosting panel. Cookies are host-scoped across ports. Only run trusted local services, server binaries and resources. All signed-in windows share operator privileges and signing out revokes the session. Restart SixAdmin to change the password.

SixAdmin launches SixM in its own directory, reads stdout/stderr and sends allowlisted commands over stdin. Status is streamed over server-sent events. A command acknowledgement means it was sent. Check the console for the actual SixM result. Roster and resource reports are parsed from English text and may lag or break on other builds. Player selection checks the most recent ID and short key, but SixM can change between sampling and execution. Check the current target. Server restarts relaunch the same executable without invoking the SixM updater. Scheduled messages use the chat resource. Timers live only in memory.

The console accepts `help`, `rules`, `world`, `who`, `check`, `refresh`, `admin`, `say`, `announce`, `bans [after]`, `unban <number>`, `whitelist [on|off|refused|<after>|remove <number>]` and `start|stop|restart|ensure <resource>`. Use Players for kicks, bans and invitations. The panel answers `players` and `resources` from its latest snapshot. Database operations, granting admins, arbitrary shell commands and automatic updates are outside this panel.

Profiles and notes persist in `sixadmin.sqlite3` next to the server. Protect that directory, back it up while stopped and plan your own retention policy. The console may contain private messages, addresses and identifiers. Review output before sharing. SixM remains authoritative for bans and invitations.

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
python3 tests/live.py /path/to/sixm/target/debug/sixm-server
```

The test copies the supplied executable into a disposable directory, creates a fresh configuration, connects SixM headless clients, exercises moderation and resource controls, and deliberately kills the test child to verify recovery. It never uses the original server directory for data.

## Roadmap

The next milestones are typed upstream management events, named operators and audit history, recurring jobs, backup and restore, and interactive Windows and Linux validation. See [verification notes](docs/verification.md) for tested scope.

## Contributing

Try a disposable server first. In a bug report, include your OS, SixM build, SixAdmin revision, steps to reproduce and the result you expected. Redact logs, addresses and player identifiers. Never attach server keys, operator credentials, databases or an entire server directory.

GPL-3.0-only. SixM is distributed separately. See [frontend notices](docs/frontend-notices.txt) for bundled UI dependencies.
