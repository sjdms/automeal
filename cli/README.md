# webetu-cli

Command-line front end for `webetu-wrapper`. The binary is called `webetu`.

```sh
webetu login <user> <pass>      # saves credentials + session, see below
webetu logout                   # deletes them

cargo run -p webetu-cli -- restos
cargo run -p webetu-cli -- meals --upcoming
cargo run -p webetu-cli -- reserve --date tomorrow --meal lunch,dinner
cargo run -p webetu-cli -- reserve --from 2026-12-01 --to 2026-12-07 --resto 183 --dry-run
cargo run -p webetu-cli -- cancel 76711790 76711937
cargo run -p webetu-cli -- cancel --date 2026-12-01 --meal dinner
```

- `reserve` defaults to your residence restaurant and to `--meal all`
  (which skips meals the restaurant does not serve).
- `cancel` takes reservation ids (from `meals`) and/or `--date`, and asks for
  confirmation in date mode unless `--yes` is given.
