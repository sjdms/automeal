# webetu-daemon

`webetud` keeps your upcoming meals reserved according to a weekly schedule.

```sh
webetu login <user> <pass>                      # once, shared with the CLI

webetud schedule set friday -a residence        # all three meals at your residence
webetud schedule set sunday -b residence -l 506 -d residence
webetud schedule set sat,sun -l none            # stop reserving lunch on weekends
webetud schedule show
webetud schedule settings --days-ahead 3 --interval-hours 12

webetud once --dry-run                          # see what it would reserve
webetud install                                 # systemd user service, starts at login
journalctl --user -u webetud -f                 # logs
```

On each check (at start, then every 12 hours) it looks at tomorrow and the next
two days, and reserves every scheduled meal you don't have yet. A failed check
(for example no network at logon) is retried after 15 minutes.

The schedule is stored in `~/.config/webetu/schedule.json` (`WEBETU_SCHEDULE`
overrides the path). A RESTO is `residence`, an id from `webetu restos`, or part
of a restaurant name (looked up once when you run `schedule set`).


## When it checks, and what happens on failure

`webetud run` checks:

- right when it starts (once per logon, with the systemd user service),
- shortly (15 s) after **every wake-up from suspend**. Suspend is detected by
  comparing the wall clock with the monotonic clock, which stops while the
  machine sleeps, so no extra service or D-Bus access is needed,
- then every `interval_hours` (12 by default).

A failed check is retried depending on why it failed:

| Failure | Retry |
|---|---|
| No internet connection (cannot connect, DNS, timeout, connection dropped) | every **5 minutes**, indefinitely |
| The API answered but refused (HTTP error, login refused, reservations refused, unreadable answer) | every **15 minutes**, **3 retries**, then it waits for the next regular check |
| Anything local (not logged in, invalid schedule) | no quick retry, waits for the next regular check |

Waking up from suspend starts afresh: the retry counters reset and a check is
scheduled. Reservations are idempotent: a retry only asks for the meals that are
still missing.

Output is colored on a terminal and plain when piped or under systemd
(`--color always|never` to force it).
