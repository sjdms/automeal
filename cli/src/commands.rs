use std::io::{self, Write};

use anyhow::{Context, Result, bail};
use chrono::{Local, NaiveDate};
use colored::Colorize;
use store::Config;
use webetu_wrapper::prelude::{
    Depot, MealReservationRequest, MealType, ReservedMeal, WebetuClient,
};

use crate::cli::{CancelArgs, Cli, Command, LoginArgs, MealArg, MealsArgs, ReserveArgs};
use crate::i18n::{Ui, Word};

/// Safety net against a typo like `--from 2026-12-01 --to 2027-12-01`.
const MAX_DATES: usize = 60;

pub async fn run(cli: Cli) -> Result<()> {
    if let Command::Login(args) = &cli.command {
        return login(args).await;
    }
    if matches!(cli.command, Command::Logout) {
        return logout();
    }

    let ui = Ui::new(cli.lang, cli.arabic);
    let client = connect(cli.username, cli.relogin).await?;

    match cli.command {
        Command::Restos => restos(&client, &ui).await,
        Command::Meals(args) => meals(&client, &ui, args).await,
        Command::Reserve(args) => reserve(&client, &ui, args).await,
        Command::Cancel(args) => cancel(&client, &ui, args).await,
        Command::Login(_) | Command::Logout => Ok(()),
    }
}

/// `webetu login <user> <pass>`: logs in, then saves credentials and session.
async fn login(args: &LoginArgs) -> Result<()> {
    let mut client = WebetuClient::new(&args.user, &args.password)
        .await
        .context("could not reach Webetu")?;

    eprintln!("Logging in...");
    client.login().await.context("login failed")?;

    let session = client.session().context("login returned no session")?;
    let expires = session.expires_at.with_timezone(&Local);

    let path = store::path()?;
    store::save(&Config {
        username: args.user.clone(),
        password: args.password.clone(),
        session: Some(session),
    })?;

    println!(
        "{} Session valid until {}.\nCredentials saved (plain text) to {}",
        "Logged in.".green().bold(),
        expires.format("%Y-%m-%d %H:%M"),
        path.display()
    );
    Ok(())
}

fn logout() -> Result<()> {
    if store::delete()? {
        println!("{}", "Saved credentials and session deleted.".green());
    } else {
        println!("Nothing saved.");
    }
    Ok(())
}

async fn connect(username: Option<String>, relogin: bool) -> Result<WebetuClient> {
    // An explicit --username / WEBETU_USERNAME bypasses the saved login.
    if username.is_none() {
        if let Some(mut config) = store::load()? {
            return store::connect_saved(&mut config, relogin).await;
        }
    }

    let username = match username {
        Some(username) => username,
        None => prompt("Username: ")?,
    };

    let password = match std::env::var("WEBETU_PASSWORD") {
        Ok(password) if !password.is_empty() => password,
        _ => rpassword::prompt_password("Password: ").context("reading password")?,
    };

    let mut client = WebetuClient::new(username, password)
        .await
        .context("could not reach Webetu")?;

    eprintln!("Logging in...");
    client.login().await.context("login failed")?;
    Ok(client)
}

// ---------------------------------------------------------------- restos

async fn restos(client: &WebetuClient, ui: &Ui) -> Result<()> {
    let mut depots = client.food_services().get_depots().await?;
    depots.sort_by_key(|depot| (!depot.is_residence, depot.id));

    let [b, l, d] = ui.meal_letters();
    println!(
        "{}",
        format!(
            "{} {} {} {}  {}",
            ui.pad(&ui.word(Word::Id), 6),
            ui.pad(&b, 3),
            ui.pad(&l, 3),
            ui.pad(&d, 3),
            ui.word(Word::Name)
        )
        .bold()
    );

    for depot in &depots {
        let own = if depot.is_residence {
            format!("  {}", ui.word(Word::YourResidence)).cyan().to_string()
        } else {
            String::new()
        };
        println!(
            "{} {} {} {}  {}{}",
            ui.pad(&depot.id.to_string(), 6).yellow(),
            mark(ui, depot.breakfast),
            mark(ui, depot.lunch),
            mark(ui, depot.dinner),
            ui.depot_name(depot),
            own
        );
    }
    println!("\n{}", ui.word(Word::Legend).dimmed());
    Ok(())
}

fn mark(ui: &Ui, served: bool) -> String {
    if served {
        ui.pad("x", 3).green().bold().to_string()
    } else {
        ui.pad("-", 3).dimmed().to_string()
    }
}

// ----------------------------------------------------------------- meals

async fn meals(client: &WebetuClient, ui: &Ui, args: MealsArgs) -> Result<()> {
    let mut meals = client.food_services().get_reserved_meals().await?;
    let today = Local::now().date_naive();

    if args.upcoming {
        meals.retain(|meal| meal.date >= today);
    }
    meals.sort_by_key(sort_key);

    if meals.is_empty() {
        println!("{}", ui.word(Word::NoReservations));
        return Ok(());
    }

    println!(
        "{}",
        format!(
            "{} {} {} {} {}",
            ui.pad(&ui.word(Word::Date), 17),
            ui.pad(&ui.word(Word::Meal), 15),
            ui.pad(&ui.word(Word::Id), 10),
            ui.pad(&ui.word(Word::Cancellable), 10),
            ui.word(Word::Resto)
        )
        .bold()
    );

    for meal in &meals {
        let date = ui.pad(&ui.date(meal.date), 17);
        let date = if meal.date == today {
            date.bold().to_string()
        } else if meal.date < today {
            date.dimmed().to_string()
        } else {
            date
        };

        let cancellable = if meal.can_delete {
            ui.pad(&ui.word(Word::Yes), 10).green().to_string()
        } else {
            ui.pad(&ui.word(Word::No), 10).red().to_string()
        };

        println!(
            "{} {} {} {} {}",
            date,
            meal_colored(ui, &meal.meal_type, 15),
            ui.pad(&meal.id.to_string(), 10).yellow(),
            cancellable,
            ui.reserved_depot(meal)
        );
    }
    Ok(())
}

/// Meal name, padded, in a color per meal.
fn meal_colored(ui: &Ui, meal: &MealType, width: usize) -> String {
    let padded = ui.pad(&ui.meal(meal), width);
    match meal {
        MealType::Breakfast => padded.yellow().to_string(),
        MealType::Lunch => padded.cyan().to_string(),
        MealType::Dinner => padded.magenta().to_string(),
        MealType::Unknown(_) => padded,
    }
}

// --------------------------------------------------------------- reserve

async fn reserve(client: &WebetuClient, ui: &Ui, args: ReserveArgs) -> Result<()> {
    let dates = collect_dates(&args.date, args.from, args.to)?;
    if dates.is_empty() {
        bail!("give at least one --date, or --from and --to");
    }

    let today = Local::now().date_naive();
    if let Some(date) = dates.iter().find(|date| **date < today) {
        bail!("{date} is in the past");
    }

    let food = client.food_services();
    let depots = food.get_depots().await?;
    let depot = pick_depot(&depots, args.resto)?;

    let explicit = !args.meal.contains(&MealArg::All);
    let mut meals = MealArg::expand(&args.meal);
    if explicit {
        if let Some(meal) = meals.iter().find(|meal| !depot.serves(meal)) {
            bail!("{} does not serve {}", depot.name(), plain_meal(meal));
        }
    } else {
        meals.retain(|meal| depot.serves(meal));
    }
    if meals.is_empty() {
        bail!("{} serves none of the requested meals", depot.name());
    }

    let requests: Vec<MealReservationRequest> = dates
        .iter()
        .flat_map(|date| {
            meals
                .iter()
                .map(|meal| MealReservationRequest::new(*date, meal.clone(), depot.id))
        })
        .collect();

    if args.dry_run {
        println!(
            "{} {} ({}):",
            "Would reserve at".bold(),
            ui.depot_name(depot),
            depot.id
        );
        for request in &requests {
            println!(
                "  {} {}",
                ui.date(request.date),
                meal_colored(ui, &request.meal_type, 0)
            );
        }
        return Ok(());
    }

    let outcomes = food.reserve_meals(&requests).await?;

    let mut failed = 0;
    for (index, outcome) in outcomes.iter().enumerate() {
        if !outcome.success {
            failed += 1;
        }
        // Refused entries may omit the date/meal: fall back to the request at the same position.
        let request = (outcomes.len() == requests.len()).then(|| &requests[index]);
        let date = outcome
            .date
            .or(request.map(|r| r.date))
            .map(|date| ui.date(date))
            .unwrap_or_else(|| "?".to_owned());
        let meal = outcome
            .meal_type
            .as_ref()
            .or(request.map(|r| &r.meal_type))
            .map(|meal| meal_colored(ui, meal, 12))
            .unwrap_or_else(|| ui.pad("?", 12));

        let message = ui.text(&outcome.message);
        if outcome.success {
            println!("{} {} {} {}", "ok  ".green().bold(), date, meal, message.green());
        } else {
            println!("{} {} {} {}", "FAIL".red().bold(), date, meal, message.red());
        }
    }

    if outcomes.len() < requests.len() {
        bail!(
            "the server answered for {} of {} meals",
            outcomes.len(),
            requests.len()
        );
    }
    if failed > 0 {
        bail!("{failed} of {} reservations failed", outcomes.len());
    }
    Ok(())
}

fn collect_dates(
    list: &[NaiveDate],
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
) -> Result<Vec<NaiveDate>> {
    let mut dates = list.to_vec();

    match (from, to) {
        (Some(from), Some(to)) => {
            if to < from {
                bail!("--to ({to}) is before --from ({from})");
            }
            let mut day = from;
            while day <= to {
                dates.push(day);
                if dates.len() > MAX_DATES * 2 {
                    break;
                }
                day = day.succ_opt().context("date out of range")?;
            }
        }
        (None, None) => {}
        _ => bail!("--from and --to must be used together"),
    }

    dates.sort();
    dates.dedup();

    if dates.len() > MAX_DATES {
        bail!("too many dates ({}); the limit is {MAX_DATES}", dates.len());
    }
    Ok(dates)
}

fn pick_depot(depots: &[Depot], id: Option<u64>) -> Result<&Depot> {
    match id {
        Some(id) => depots
            .iter()
            .find(|depot| depot.id == id)
            .with_context(|| format!("restaurant {id} is not in your list (run `webetu restos`)")),
        None => {
            let mut own = depots.iter().filter(|depot| depot.is_residence);
            match (own.next(), own.next()) {
                (Some(depot), None) => Ok(depot),
                _ => bail!("could not pick a default restaurant: pass --resto <id> (see `webetu restos`)"),
            }
        }
    }
}

// ---------------------------------------------------------------- cancel

async fn cancel(client: &WebetuClient, ui: &Ui, args: CancelArgs) -> Result<()> {
    let food = client.food_services();

    let mut targets: Vec<(u64, String)> = args
        .ids
        .iter()
        .map(|id| (*id, format!("#{id}")))
        .collect();

    if !args.date.is_empty() {
        let wanted = MealArg::expand(&args.meal);
        let mut matched: Vec<ReservedMeal> = Vec::new();
        let mut locked = 0;

        for meal in food.get_reserved_meals().await? {
            if !args.date.contains(&meal.date) || !wanted.contains(&meal.meal_type) {
                continue;
            }
            if meal.can_delete {
                matched.push(meal);
            } else {
                locked += 1;
            }
        }
        matched.sort_by_key(sort_key);

        if locked > 0 {
            eprintln!(
                "{} {locked} matching reservation(s) can no longer be cancelled",
                "note:".yellow()
            );
        }
        if matched.is_empty() && targets.is_empty() {
            println!("Nothing to cancel.");
            return Ok(());
        }

        if !matched.is_empty() {
            println!("{}", "Reservations to cancel:".bold());
            for meal in &matched {
                println!(
                    "  {} {} {} ({})",
                    format!("#{}", meal.id).yellow(),
                    ui.date(meal.date),
                    meal_colored(ui, &meal.meal_type, 0),
                    ui.reserved_depot(meal)
                );
            }
            if !args.yes && !confirm(&format!("Cancel {} reservation(s)?", matched.len()))? {
                println!("Aborted.");
                return Ok(());
            }
        }

        for meal in matched {
            if targets.iter().all(|(id, _)| *id != meal.id) {
                let label = format!("#{} {} {}", meal.id, ui.date(meal.date), ui.meal(&meal.meal_type));
                targets.push((meal.id, label));
            }
        }
    }

    let mut failed = 0;
    for (id, label) in &targets {
        match food.delete_reservation(*id).await {
            Ok(()) => println!("{} cancelled {label}", "ok  ".green().bold()),
            Err(error) => {
                failed += 1;
                eprintln!("{} {label}: {error}", "FAIL".red().bold());
            }
        }
    }

    if failed > 0 {
        bail!("{failed} of {} cancellations failed", targets.len());
    }
    Ok(())
}

// --------------------------------------------------------------- helpers

fn sort_key(meal: &ReservedMeal) -> (NaiveDate, u8) {
    (meal.date, meal.meal_type.menu_type().unwrap_or(u8::MAX))
}

/// English meal name for error messages.
fn plain_meal(meal: &MealType) -> &str {
    match meal {
        MealType::Breakfast => "breakfast",
        MealType::Lunch => "lunch",
        MealType::Dinner => "dinner",
        MealType::Unknown(label) => label,
    }
}

fn prompt(label: &str) -> Result<String> {
    eprint!("{label}");
    io::stderr().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

fn confirm(question: &str) -> Result<bool> {
    let answer = prompt(&format!("{question} [y/N] "))?;
    Ok(matches!(answer.to_lowercase().as_str(), "y" | "yes"))
}
