mod cycle;
mod install;
mod retry;
mod schedule;

use std::io::IsTerminal;

use anyhow::{Result, bail};
use chrono::Weekday;
use clap::builder::styling::{AnsiColor, Styles};
use clap::{Args, Parser, Subcommand, ValueEnum};
use colored::Colorize;
use schedule::{DayPlan, Resto, Schedule, WEEK, day_key, match_depot, parse_days};
use webetu_wrapper::prelude::{Depot, MealType};

const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Yellow.on_default().bold())
    .usage(AnsiColor::Yellow.on_default().bold())
    .literal(AnsiColor::Green.on_default().bold())
    .placeholder(AnsiColor::Cyan.on_default())
    .error(AnsiColor::Red.on_default().bold())
    .valid(AnsiColor::Green.on_default())
    .invalid(AnsiColor::Yellow.on_default());

#[derive(Parser)]
#[command(
    name = "webetud",
    version,
    styles = STYLES,
    about = "Keeps your upcoming meals reserved according to a weekly schedule",
    long_about = "Keeps your upcoming meals reserved according to a weekly schedule.\n\n\
        Log in first with `webetu login <user> <pass>`. The daemon checks right when it \
        starts (once per logon), every time the computer wakes up from suspend, and then every \
        12 hours: for tomorrow and the next two days it reserves every scheduled meal you do not \
        have yet.\n\n\
        Failed checks are retried: every 5 minutes for as long as there is no internet \
        connection, and every 15 minutes (3 retries) when the server refuses."
)]
struct Cli {
    /// When to use colors
    #[arg(long, value_enum, default_value = "auto", global = true)]
    color: ColorMode,

    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum ColorMode {
    Auto,
    Always,
    Never,
}

#[derive(Subcommand)]
enum Command {
    /// Run the daemon in the foreground: check now, after every wake-up from
    /// suspend, then every 12 hours
    Run(RunArgs),

    /// Do a single check and exit
    Once(RunArgs),

    /// View or change the weekly schedule
    #[command(subcommand)]
    Schedule(ScheduleCommand),

    /// Install and start a systemd user service (starts at login)
    Install,

    /// Stop and remove the systemd user service
    Uninstall,
}

#[derive(Args)]
struct RunArgs {
    /// Only log what would be reserved
    #[arg(long)]
    dry_run: bool,
}

#[derive(Subcommand)]
enum ScheduleCommand {
    /// Show the schedule
    Show,

    /// Set meals for some days
    #[command(
        after_help = "RESTO is `residence` (or `home`), a restaurant id from `webetu restos`, \
            part of a restaurant name, or `none` to stop reserving that meal.\n\n\
            Examples:\n  webetud schedule set friday -a residence\n  \
            webetud schedule set sunday -b residence -l 506 -d residence\n  \
            webetud schedule set sat,sun -l none"
    )]
    Set(SetArgs),

    /// Clear the schedule of some days (all days if none given)
    Clear {
        /// `friday`, `fri,sat` or `all`
        days: Option<String>,
    },

    /// Change how far ahead and how often the daemon works
    Settings(SettingsArgs),
}

#[derive(Args)]
struct SetArgs {
    /// `friday`, `fri,sat` or `all`
    days: String,

    /// Restaurant for all three meals
    #[arg(short, long, value_name = "RESTO")]
    all: Option<String>,

    /// Breakfast restaurant
    #[arg(short, long, value_name = "RESTO")]
    breakfast: Option<String>,

    /// Lunch restaurant
    #[arg(short, long, value_name = "RESTO")]
    lunch: Option<String>,

    /// Dinner restaurant
    #[arg(short, long, value_name = "RESTO")]
    dinner: Option<String>,
}

#[derive(Args)]
struct SettingsArgs {
    /// Number of upcoming days to keep reserved, starting tomorrow (default 3)
    #[arg(long)]
    days_ahead: Option<u32>,

    /// Hours between checks (default 12)
    #[arg(long)]
    interval_hours: Option<u64>,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.color {
        ColorMode::Always => colored::control::set_override(true),
        ColorMode::Never => colored::control::set_override(false),
        // Otherwise `colored` follows NO_COLOR / CLICOLOR. Also no colors when the
        // output is piped, which keeps the journal under systemd clean.
        ColorMode::Auto => {
            if !std::io::stdout().is_terminal() {
                colored::control::set_override(false);
            }
        }
    }

    let result = match cli.command {
        Command::Run(args) => cycle::run_loop(args.dry_run).await,
        Command::Once(args) => cycle::check(args.dry_run).await,
        Command::Schedule(command) => schedule_command(command).await,
        Command::Install => install::install(),
        Command::Uninstall => install::uninstall(),
    };

    if let Err(error) = result {
        eprintln!("{} {error:#}", "error:".red().bold());
        std::process::exit(1);
    }
}

async fn schedule_command(command: ScheduleCommand) -> Result<()> {
    match command {
        ScheduleCommand::Show => show(),
        ScheduleCommand::Set(args) => set(args).await,
        ScheduleCommand::Clear { days } => clear(days),
        ScheduleCommand::Settings(args) => settings(args),
    }
}

fn pad(text: &str, width: usize) -> String {
    format!("{text:<width$}")
}

/// A schedule cell: residence in cyan, ids in yellow, nothing dimmed.
fn cell(resto: &Option<Resto>, width: usize) -> String {
    match resto {
        Some(Resto::Residence) => pad("residence", width).cyan().to_string(),
        Some(Resto::Id(id)) => pad(&id.to_string(), width).yellow().to_string(),
        None => pad("-", width).dimmed().to_string(),
    }
}

fn show() -> Result<()> {
    let schedule = Schedule::load()?;
    println!("{} {}", "File:".dimmed(), Schedule::path()?.display());
    println!(
        "Keeps the next {} day(s) reserved, checked every {} hour(s).\n",
        schedule.days_ahead.to_string().bold(),
        schedule.interval_hours.to_string().bold()
    );

    println!(
        "{} {} {} {}",
        pad("", 10),
        pad("BREAKFAST", 12).yellow().bold(),
        pad("LUNCH", 12).cyan().bold(),
        pad("DINNER", 12).magenta().bold()
    );
    let empty = DayPlan::default();
    for day in WEEK {
        let plan = schedule.day(day).unwrap_or(&empty);
        println!(
            "{} {} {} {}",
            pad(&capitalize(day_key(day)), 10).bold(),
            cell(&plan.breakfast, 12),
            cell(&plan.lunch, 12),
            cell(&plan.dinner, 12)
        );
    }
    if schedule.is_empty() {
        println!(
            "\n{} {}",
            "The schedule is empty.".yellow(),
            "Example: webetud schedule set all -a residence".dimmed()
        );
    }
    Ok(())
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// What a `-b/-l/-d/-a` value means.
enum Choice {
    Skip,
    Resto(Resto),
}

async fn set(args: SetArgs) -> Result<()> {
    let days = parse_days(&args.days)?;

    let pick = |specific: &Option<String>| specific.clone().or_else(|| args.all.clone());
    let wanted = [
        (MealType::Breakfast, pick(&args.breakfast)),
        (MealType::Lunch, pick(&args.lunch)),
        (MealType::Dinner, pick(&args.dinner)),
    ];
    if wanted.iter().all(|(_, value)| value.is_none()) {
        bail!("nothing to set: give -a, -b, -l or -d (see `webetud schedule set --help`)");
    }

    // Restaurant names need the list from the server; fetched only when used.
    let mut depots: Option<Vec<Depot>> = None;

    let mut schedule = Schedule::load()?;
    for (meal, value) in &wanted {
        let Some(value) = value else { continue };
        let choice = parse_choice(value, &mut depots).await?;
        for day in &days {
            let resto = match &choice {
                Choice::Skip => None,
                Choice::Resto(resto) => Some(resto.clone()),
            };
            schedule.day_mut(*day).set(meal, resto);
        }
    }
    schedule.tidy();
    schedule.save()?;

    println!("{} {}\n", "Saved to".green().bold(), Schedule::path()?.display());
    show()
}

async fn parse_choice(value: &str, depots: &mut Option<Vec<Depot>>) -> Result<Choice> {
    let lowered = value.trim().to_lowercase();
    if matches!(lowered.as_str(), "none" | "skip" | "-") {
        return Ok(Choice::Skip);
    }
    if let Ok(resto) = Resto::try_from(lowered) {
        return Ok(Choice::Resto(resto));
    }

    // A name: look it up among the restaurants you can use.
    if depots.is_none() {
        let client = store::connect_from_file(false).await?;
        *depots = Some(client.food_services().get_depots().await?);
    }
    let depots = depots.as_ref().expect("just loaded");
    let depot = match_depot(depots, value)?;

    // Your own residence is stored as `residence`, so it survives an id change.
    Ok(Choice::Resto(if depot.is_residence {
        Resto::Residence
    } else {
        Resto::Id(depot.id)
    }))
}

fn clear(days: Option<String>) -> Result<()> {
    let mut schedule = Schedule::load()?;
    let days: Vec<Weekday> = match days {
        Some(days) => parse_days(&days)?,
        None => WEEK.to_vec(),
    };
    for day in days {
        schedule.days.remove(day_key(day));
    }
    schedule.save()?;
    show()
}

fn settings(args: SettingsArgs) -> Result<()> {
    if args.days_ahead.is_none() && args.interval_hours.is_none() {
        bail!("give --days-ahead and/or --interval-hours");
    }

    let mut schedule = Schedule::load()?;
    if let Some(days_ahead) = args.days_ahead {
        if !(1..=14).contains(&days_ahead) {
            bail!("--days-ahead must be between 1 and 14");
        }
        schedule.days_ahead = days_ahead;
    }
    if let Some(hours) = args.interval_hours {
        if hours == 0 {
            bail!("--interval-hours must be at least 1");
        }
        schedule.interval_hours = hours;
    }
    schedule.save()?;
    show()
}
