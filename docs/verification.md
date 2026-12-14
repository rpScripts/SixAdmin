# Preview verification

The first end-to-end pass used Apple Silicon macOS, the release build of SixAdmin and the upstream SixM build 191 server at commit 28f5469c54c106a61714d628d678f08ec5fd928b. The stock headless bot connected over local UDP. The screenshots use disposable test clients and the default resource set.

| Area | Observed |
| --- | --- |
| Browser | Sign in, live updates, process metrics, player activity, console filter and pause, notes, resource controls and moderation. Checked desktop at 1440 × 900 and all five tabs at 390 × 844. |
| Server | Start, stop, delayed and immediate restart, cancellation, recovery after the child was killed. |
| Moderation | Announcement, invitation add/remove, whitelist on/off, kick, ban, rejected reconnect, unban and successful rejoin with the same test key. |
| Resources | 18 discovered. Stopped, started and restarted the stock bug resource. |
| Access | Anonymous events and incorrect password rejected, foreign origin rejected, multiline and unsupported commands rejected, logout invalidates access. |

Run the reproducible integration suite in [tests/live.py](../tests/live.py) after changing the parser or supervisor. CI compiles and checks the panel separately. A successful build alone does not establish interactive support on another OS.

The expanded suite also passed with a stock SixM test server inside a Linux ARM64 container. It checks three separate sessions, filtered event streams, operator actions, rejected moderator and viewer mutations, independent logout, a persisted schedule and activity entries. The browser test set a UTC restart for the next minute, observed the countdown and shutdown, and confirmed the server returned with the following day selected.

Still untested with a graphical game client, remote players, long-running production load and native Windows process control. No endorsement by the SixM or txAdmin teams is implied.

## Recovery and status preview

On Apple Silicon, the live suite passed with both stock build 191 and [the proposed JSON commands](https://github.com/traidy2222/sixm/pull/240) at c065fe9. The patched server also passed on Linux ARM64. Each run restored a SQLite fixture, checked the pre-restore recovery point, rejected a modified backup and reconnected a headless client. The JSON commands cover player and resource listings only.

An operator also created, verified and restored a snapshot in Chromium. A local configuration edit disappeared after restore and a pre-restore entry appeared. Restarting showed Native JSON and disabled the backup controls. The recovery page fit a 390-pixel viewport. Power-loss recovery and large datasets remain untested.
