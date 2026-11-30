# AutoMeal

**Automatically keep your university meals reserved.** AutoMeal is an unofficial Rust client, command-line tool, and background daemon for the Progres / ONOU university meal-reservation services in Algeria.

Set your weekly meal plan once. The daemon periodically checks your upcoming reservations and books any scheduled meals that are missing, so you don't have to remember to open the Progres app every few days.

> [!CAUTION]
> **Proof of concept only — no redistribution or encouragement of private signing keys.**
>
> This project is an independent proof of concept created for educational, interoperability, and research purposes. It does **not** distribute, publish, or endorse the redistribution of private signing keys, confidential credentials, access tokens, or other secrets belonging to the service provider or its applications. Any signing material discussed during the development or reverse-engineering process is not intended to be copied into, shared through, or distributed with this repository.
>
> This project does not encourage users to extract, disclose, share, or misuse private keys or credentials, bypass access controls, impersonate other users, or make unauthorized requests. Do not use it to access accounts, data, or services without permission. You are responsible for protecting your own credentials, complying with applicable laws and the service's terms, and obtaining authorization before testing or interacting with systems you do not own or administer.
>
> The software is provided **as-is**, without warranties or guarantees of availability, correctness, security, or fitness for a particular purpose. APIs and service behavior may change without notice. Use it only in environments and for purposes you are authorized to use. The authors are not responsible for misuse, unauthorized access, service disruption, account consequences, data loss, or other damages arising from its use.
>
> This notice is a project-use warning, not a substitute for legal advice. If you (a maintainer / developer / administrator of/over any of the services mentioned here) believe this repository contains material that should not be published, please contact me at ``me@sajed.dev``.

> **Want the story behind the project?** I wrote about the API investigation, reverse-engineering the Android app's request signing, and building the Rust tools in [Never Miss a Meal Again](https://blog.sajed.dev/progres).

## What it does

- **Talks to the Progres and ONOU services:** logs in through Progres, looks up the student's residence and wilaya, then uses the ONOU food-services API.
- **Lists restaurants:** shows the restaurants available to your account and which meals each one serves.
- **Manages reservations:** lists upcoming reservations, books one or more meals, and cancels reservations that the service allows you to cancel.
- **Remembers your session:** saves the login details and session locally so you don't have to authenticate for every command.
- **Automates a weekly plan:** a daemon checks a configurable number of upcoming days and reserves scheduled meals that aren't already booked.
- **Supports English, French, and Arabic output:** with an optional visual mode for terminals that don't handle Arabic shaping and right-to-left text correctly.
- **Runs as a Linux user service:** can install a `systemd --user` service that starts at login and checks periodically.

## Components

This repository is a Cargo workspace with four crates:

| Crate | Purpose |
|---|---|
| [`webetu-wrapper`](webetu-wrapper) | Typed asynchronous API client, authentication/session handling, food-service endpoints, and ONOU request signing. |
| [`store`](store) | Shared persistence for credentials and sessions, used by both applications. |
| [`cli`](cli) | The `webetu` command-line application for browsing and managing reservations. |
| [`daemon`](daemon) | The `webetud` scheduler, reservation-checking loop, and systemd user-service integration. |

## How the API integration works

The application uses two related services with different authentication conventions:

- **Progres / Webetu** handles authentication and student information. Requests use the access token directly in the `Authorization` header, without a `Bearer` prefix.
- **ONOU food services** handles restaurants and meal reservations. Requests use `Authorization: Bearer …` and include `uuid`, `wilaya`, `residence`, and the token as required by the endpoint.

ONOU requests also require three signing headers:

- `x-timestamp`: Unix time in seconds.
- `x-nonce`: a fresh UUID v4 for each request.
- `x-signature`: a hexadecimal HMAC-SHA256 digest over `timestamp|nonce|body`.

The request body is serialized before signing, and the exact serialized body is sent. For a request without a body, the body component is empty, so the signed message ends with the final `|`. The current implementation reads the signing key from `WEBETU_SIGNING_KEY`; the key is intentionally not included in this repository.

The signing implementation was reconstructed from the Android client and checked against captured request/signature test vectors. The [blog post](https://blog.sajed.dev/progres) describes that investigation in more detail.

## Requirements

- A Rust toolchain that supports **Rust edition 2024**.
- An account that can access the Progres / ONOU services and has a residence associated with it for meal reservations.
- The ONOU signing key supplied locally through `WEBETU_SIGNING_KEY`.
- On Linux, `systemd --user` is required only for the daemon's install/uninstall commands.

The API is unofficial and undocumented from this project's perspective. Endpoint behavior, response formats, and signing requirements may change without notice.

## Build

Clone the repository and build the workspace:

```sh
git clone <repository-url>
cd automeal
cargo build --release --workspace
```

This builds two executables:

- `target/release/webetu` — the interactive CLI.
- `target/release/webetud` — the reservation daemon.

You can also install the binaries into Cargo's binary directory:

```sh
cargo install --path cli
cargo install --path daemon
```

## Configuration

### ONOU signing key

Every ONOU food-service request needs a signature. Set `WEBETU_SIGNING_KEY` in the environment of the process before using the CLI or daemon:

```sh
export WEBETU_SIGNING_KEY='<your ONOU signing key>'
```

The value is deliberately not checked into source control. Do not put it in a committed `.env` file, paste it into bug reports, or publish it in screenshots. If this variable is missing, request signing cannot proceed.

When running `webetud` as a systemd user service, make sure the variable is also available to the **systemd user manager/service process**; an environment variable set only in an unrelated interactive shell will not automatically be available to an already-running service. Configure it through your user service environment or a systemd drop-in, and keep that configuration private.

### Login and saved session

Log in once:

```sh
webetu login <student-number> <password>
```
Later commands reuse the saved token while it is valid and log in again when it expires. To force a fresh login:

```sh
webetu --relogin restos
```

Remove the saved credentials and session with:

```sh
webetu logout
```

For an unsaved one-off login, use `--username` / `-u` or `WEBETU_USERNAME`. The password is read from `WEBETU_PASSWORD` when set, otherwise it is prompted for; this route does not save the credentials.

### Environment variables

| Variable | Purpose |
|---|---|
| `WEBETU_SIGNING_KEY` | Required key used to sign ONOU requests. |
| `WEBETU_CONFIG` | Overrides the saved-login file path. |
| `WEBETU_SCHEDULE` | Overrides the daemon schedule file path. |
| `WEBETU_USERNAME` | Supplies a username and bypasses the saved login. |
| `WEBETU_PASSWORD` | Supplies the password for an unsaved login. |
| `WEBETU_LANG` | CLI language: `en`, `fr`, or `ar` (default: `en`). |
| `WEBETU_ARABIC` | Arabic terminal mode: `raw` or `visual` (default: `raw`). |

## CLI: `webetu`

### Browse restaurants and reservations

```sh
# Show restaurants available to your account and the meals they serve.
webetu restos

# Show all reservations, or only today and future reservations.
webetu meals
webetu meals --upcoming
```

### Reserve meals

```sh
# Reserve lunch and dinner for tomorrow at your residence restaurant.
webetu reserve --date tomorrow --meal lunch,dinner

# Reserve breakfast, lunch, and dinner for a date range at restaurant 183.
webetu reserve --from 2026-12-01 --to 2026-12-07 --resto 183

# Preview the same operation without sending reservations.
webetu reserve --from 2026-12-01 --to 2026-12-07 --resto 183 --dry-run
```

`--date` accepts `YYYY-MM-DD`, `today`, or `tomorrow`; multiple dates can be comma-separated. `--from` and `--to` define an inclusive range. The default restaurant is your residence restaurant, and the default meal selection is `all`, which skips meals that the selected restaurant does not serve. Explicitly requested meals that the restaurant does not serve are reported as an error.

### Cancel reservations

```sh
# Cancel by reservation ID (IDs are shown by `webetu meals`).
webetu cancel 76711790 76711937

# Cancel cancellable reservations for a date and meal; asks before proceeding.
webetu cancel --date 2026-12-01 --meal dinner

# Skip the confirmation prompt.
webetu cancel --date 2026-12-01 --meal dinner --yes
```

Only reservations the service marks as cancellable can be cancelled.

### Output language and colors

```sh
webetu --lang en restos
webetu --lang fr restos
webetu --lang ar --arabic visual restos
webetu --color always meals
webetu --color never meals
```

`--arabic raw` leaves shaping and direction to the terminal. Use `--arabic visual` if your terminal displays Arabic letters disconnected or in the wrong order. Don't use visual mode in a terminal that already handles Arabic shaping and bidirectional text correctly, or the text may be transformed twice. Colors default to automatic and are disabled when output is piped.

## Daemon: `webetud`

The daemon keeps a rolling window of upcoming reservations based on a weekly schedule. The default window is the next **three days starting tomorrow**, and the default check interval is **12 hours**. It compares scheduled meals with existing reservations and sends requests only for missing meals.

### 1. Define your weekly schedule

A restaurant can be specified as:

- `residence` (or `home`) for your own residence restaurant.
- A restaurant ID, which you can find with `webetu restos`.
- A unique part of a restaurant's name. Name lookup searches its Arabic, French, and English names; ambiguous matches require an ID.
- `none` (or `skip` / `-`) to leave that meal unscheduled.

Examples:

```sh
# All three meals at your residence every Friday.
webetud schedule set friday -a residence

# Breakfast and dinner at your residence, lunch at restaurant 506 on Sunday.
webetud schedule set sunday -b residence -l 506 -d residence

# Do not schedule lunch on Saturday or Sunday.
webetud schedule set sat,sun -l none

# Inspect or clear the schedule.
webetud schedule show
webetud schedule clear sunday
```

Use `all` to select every weekday. Setting one meal leaves the other meal entries for those days unchanged.

### 2. Configure the checking window

```sh
# Check tomorrow and the following two days every 12 hours.
webetud schedule settings --days-ahead 3 --interval-hours 12

# For example, check five days ahead every six hours.
webetud schedule settings --days-ahead 5 --interval-hours 6
```

The schedule is stored in `~/.config/webetu/schedule.json` by default. `WEBETU_SCHEDULE` overrides the path. The schedule starts empty, so configure it before enabling the daemon.

### 3. Preview and run

Run one check without making reservations:

```sh
webetud once --dry-run
```

Run one real check and exit:

```sh
webetud once
```

Run continuously in the foreground:

```sh
webetud run
```

The daemon checks immediately when it starts and then follows the configured interval. If a check fails (for example, because the network is unavailable at login), it retries after 15 minutes. It polls periodically rather than sleeping for the entire interval, allowing it to catch up after a laptop resumes from suspend.

### 4. Install as a systemd user service

After configuring the schedule and making the signing key available to the service environment:

```sh
webetud install
```

The installer writes and enables `webetud.service` under the user's systemd configuration. It starts at login and runs the daemon. Follow its logs with:

```sh
journalctl --user -u webetud -f
```

Stop and remove the service with:

```sh
webetud uninstall
```

If you build the project locally, install the daemon in a stable location before running `webetud install`; the installer warns when the executable is inside a Cargo `target` directory.

## Development

Build all workspace crates:

```sh
cargo build --workspace
```

The signature tests use captured request/signature fixtures. They require `WEBETU_SIGNING_KEY` to be set:

```sh
WEBETU_SIGNING_KEY='<your ONOU signing key>' \
  cargo test -p webetu-wrapper matches_android_signature
```

**Note:** the wrapper's `reserved_meals` test makes a real authentication and API request. Running the full workspace test suite therefore requires working credentials and network access; it is not an entirely offline test suite. Keep the test account and service-side effects in mind when running live tests.

## Security and limitations

- This is an **unofficial client** for services that AutoMeal does not control. It may stop working if the APIs, mobile client, or signing rules change.
- The ONOU signing key is supplied through an environment variable and is not committed here. The key used by the official mobile client is embedded in a distributed application, so the signature should not be treated as a strong client-authentication boundary.
- Saved usernames, passwords, and access tokens are stored in plain-text JSON. Unix file permissions are restricted to the owner, but this is not equivalent to encrypted credential storage.
- The ONOU API may include account tokens in request parameters or bodies. Avoid sharing unredacted HTTP captures, logs, config files, or screenshots.
- The daemon is designed to avoid duplicate reservations for the same date and meal. It does not guarantee that the service will accept every reservation; individual meals can be refused, and outcomes are logged.
- Check the output of `webetud once --dry-run` and verify your weekly schedule before enabling automatic reservations.

Use the tools only with your own account, keep request volume reasonable, and respect the service's rules.

## Background and write-up

AutoMeal started as a small answer to a recurring personal problem: I kept forgetting to reserve meals in the Progres app. The project grew into an API wrapper, a CLI, and a daemon that handles the repetitive part for me.

For the full technical walkthrough—including traffic inspection, the React Native/Hermes bundle, finding the ONOU HMAC-SHA256 signing routine, and reproducing its signatures—read:

**[Never Miss a Meal Again: Reverse-Engineering a Student Meal App and Building a Rust Daemon That Books It For Me](https://blog.sajed.dev/progres)**

## License

Licensed under the [MIT License](LICENSE).

*Made with 🧡 in Rust.*