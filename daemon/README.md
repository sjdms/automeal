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
