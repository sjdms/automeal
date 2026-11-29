use chrono::{Duration, Local, NaiveDate};
use clap::{Args, Parser, Subcommand, ValueEnum};
use webetu_wrapper::prelude::MealType;

#[derive(Parser)]
#[command(
    name = "webetu",
    version,
    about = "Browse restaurants and manage your university meal reservations",
    long_about = "Browse restaurants and manage your university meal reservations.\n\n\
        Run `webetu login <user> <pass>` once: the credentials and session are saved \
        and reused until the token expires. Without a saved login, use --username / \
        WEBETU_USERNAME and WEBETU_PASSWORD (prompted when unset); nothing is saved then."
)]
pub struct Cli {
    /// Webetu username (student number)
    #[arg(short, long, env = "WEBETU_USERNAME", global = true)]
    pub username: Option<String>,

    /// Ignore the saved session and log in again
    #[arg(long, global = true)]
    pub relogin: bool,

    /// Language of labels, meal and day names, and restaurant names
    #[arg(long, value_enum, env = "WEBETU_LANG", default_value = "en", global = true)]
    pub lang: Lang,

    /// How Arabic text is printed. Use `visual` if your terminal shows it
    /// reversed or with disconnected letters
    #[arg(long, value_enum, env = "WEBETU_ARABIC", default_value = "raw", global = true)]
    pub arabic: ArabicMode,

    /// When to use colors
    #[arg(long, value_enum, default_value = "auto", global = true)]
    pub color: ColorMode,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Save your credentials and log in (later commands reuse the session)
    Login(LoginArgs),

    /// Delete the saved credentials and session
    Logout,

    /// List the restaurants you can reserve at
    Restos,

    /// Show your reserved meals
    Meals(MealsArgs),

    /// Reserve meals
    Reserve(ReserveArgs),

    /// Cancel reservations, by id or by date
    Cancel(CancelArgs),
}

#[derive(Args)]
pub struct LoginArgs {
    /// Webetu username (student number)
    #[arg(value_name = "USER")]
    pub user: String,

    /// Webetu password
    #[arg(value_name = "PASS")]
    pub password: String,
}

#[derive(Args)]
pub struct MealsArgs {
    /// Only show meals from today onwards
    #[arg(long)]
    pub upcoming: bool,
}

#[derive(Args)]
pub struct ReserveArgs {
    /// Date(s) to reserve: YYYY-MM-DD, `today` or `tomorrow` (repeat or comma-separate)
    #[arg(short, long, value_parser = parse_date, value_delimiter = ',')]
    pub date: Vec<NaiveDate>,

    /// First day of a range (use with --to)
    #[arg(long, value_parser = parse_date)]
    pub from: Option<NaiveDate>,

    /// Last day of a range, inclusive (use with --from)
    #[arg(long, value_parser = parse_date)]
    pub to: Option<NaiveDate>,

    /// Meal(s) to reserve. `all` skips meals the restaurant does not serve
    #[arg(short, long, value_enum, value_delimiter = ',', default_value = "all")]
    pub meal: Vec<MealArg>,

    /// Restaurant id (see `restos`). Defaults to your residence restaurant
    #[arg(short, long)]
    pub resto: Option<u64>,

    /// Show what would be reserved without reserving
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct CancelArgs {
    /// Reservation id(s), as shown by `meals`
    #[arg(required_unless_present = "date")]
    pub ids: Vec<u64>,

    /// Cancel every cancellable reservation on these date(s)
    #[arg(short, long, value_parser = parse_date, value_delimiter = ',')]
    pub date: Vec<NaiveDate>,

    /// With --date: only these meal(s)
    #[arg(short, long, value_enum, value_delimiter = ',', default_value = "all")]
    pub meal: Vec<MealArg>,

    /// Don't ask for confirmation when cancelling by date
    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Lang {
    En,
    Fr,
    Ar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ArabicMode {
    /// Print Arabic as-is (the terminal shapes and reorders it)
    Raw,
    /// Join letters and reorder for terminals without Arabic support
    Visual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ColorMode {
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum MealArg {
    Breakfast,
    Lunch,
    Dinner,
    All,
}

impl MealArg {
    /// Expands `all` and removes duplicates, in breakfast, lunch, dinner order.
    pub fn expand(args: &[MealArg]) -> Vec<MealType> {
        let mut out: Vec<MealType> = Vec::new();
        for arg in args {
            let types = match arg {
                MealArg::Breakfast => vec![MealType::Breakfast],
                MealArg::Lunch => vec![MealType::Lunch],
                MealArg::Dinner => vec![MealType::Dinner],
                MealArg::All => vec![MealType::Breakfast, MealType::Lunch, MealType::Dinner],
            };
            for meal in types {
                if !out.contains(&meal) {
                    out.push(meal);
                }
            }
        }
        out.sort_by_key(|meal| meal.menu_type());
        out
    }
}

fn parse_date(input: &str) -> Result<NaiveDate, String> {
    let today = Local::now().date_naive();
    match input.trim().to_lowercase().as_str() {
        "today" => Ok(today),
        "tomorrow" => Ok(today + Duration::days(1)),
        other => NaiveDate::parse_from_str(other, "%Y-%m-%d")
            .map_err(|_| format!("`{input}` is not a date (expected YYYY-MM-DD, today or tomorrow)")),
    }
}
