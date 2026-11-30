use std::collections::HashSet;
use std::fmt::Display;
use std::time::Instant;

use anyhow::Result;
use chrono::{Datelike, Duration, Local, NaiveDate, Utc};
use colored::Colorize;
use webetu_wrapper::prelude::{MealReservationRequest, MealType};

use crate::retry::{Decision, Refused, Retry, classify};
use crate::schedule::{Schedule, resolve};

/// How often the loop looks at the clock.
const TICK_SECONDS: u64 = 30;

/// A wall clock that ran this much further than the monotonic clock means the
/// machine was suspended in between.
const RESUME_THRESHOLD_SECS: i64 = 20;

/// Time given to the network to come back after waking up, before checking.
const RESUME_GRACE_SECS: i64 = 15;

// ---------------------------------------------------------------- logging

enum Level {
    Info,
    Good,
    Warn,
    Bad,
}

fn log(level: Level, message: impl Display) {
    let stamp = format!("[{}]", Local::now().format("%Y-%m-%d %H:%M:%S")).dimmed();
    let message = message.to_string();
    let message = match level {
        Level::Info => message.normal(),
        Level::Good => message.green(),
        Level::Warn => message.yellow(),
        Level::Bad => message.red().bold(),
    };
    println!("{stamp} {message}");
}

fn info(message: impl Display) {
    log(Level::Info, message);
}
fn good(message: impl Display) {
    log(Level::Good, message);
}
fn warn(message: impl Display) {
    log(Level::Warn, message);
}
fn bad(message: impl Display) {
    log(Level::Bad, message);
}

fn menu_type(meal: &MealType) -> u8 {
    meal.menu_type().unwrap_or(u8::MAX)
}

fn meal_name(meal: &MealType) -> &str {
    match meal {
        MealType::Breakfast => "breakfast",
        MealType::Lunch => "lunch",
        MealType::Dinner => "dinner",
        MealType::Unknown(label) => label,
    }
}

// ------------------------------------------------------------------ check

/// One check: for tomorrow and the following days, reserve every scheduled
/// meal that is not reserved yet.
pub async fn check(dry_run: bool) -> Result<()> {
    let schedule = Schedule::load()?;
    if schedule.is_empty() {
        warn("the schedule is empty: nothing to do (see `webetud schedule set --help`)");
        return Ok(());
    }

    let today = Local::now().date_naive();
    let dates: Vec<NaiveDate> = (1..=i64::from(schedule.days_ahead))
        .map(|offset| today + Duration::days(offset))
        .collect();
    info(format!(
        "checking {} day(s): {} to {}",
        dates.len(),
        dates.first().map(|d| d.to_string()).unwrap_or_default(),
        dates.last().map(|d| d.to_string()).unwrap_or_default()
    ));

    let client = store::connect_from_file(false).await?;
    let food = client.food_services();

    let reserved: HashSet<(NaiveDate, u8)> = food
        .get_reserved_meals()
        .await?
        .iter()
        .map(|meal| (meal.date, menu_type(&meal.meal_type)))
        .collect();

    // Scheduled meals that are not reserved yet.
    let mut missing = Vec::new();
    for date in &dates {
        let Some(plan) = schedule.day(date.weekday()) else {
            continue;
        };
        for meal in [MealType::Breakfast, MealType::Lunch, MealType::Dinner] {
            if let Some(resto) = plan.get(&meal) {
                if !reserved.contains(&(*date, menu_type(&meal))) {
                    missing.push((*date, meal, resto.clone()));
                }
            }
        }
    }

    if missing.is_empty() {
        good("everything scheduled is already reserved");
        return Ok(());
    }

    let depots = food.get_depots().await?;
    let mut requests = Vec::new();
    for (date, meal, resto) in missing {
        match resolve(&resto, &depots) {
            Ok(depot) if depot.serves(&meal) => {
                requests.push(MealReservationRequest::new(date, meal, depot.id));
            }
            Ok(depot) => warn(format!(
                "skipping {date} {}: {} does not serve it",
                meal_name(&meal),
                depot.name()
            )),
            Err(error) => warn(format!("skipping {date} {}: {error}", meal_name(&meal))),
        }
    }

    if requests.is_empty() {
        warn("nothing could be reserved");
        return Ok(());
    }

    if dry_run {
        for request in &requests {
            info(format!(
                "would reserve {} {} at {}",
                request.date,
                meal_name(&request.meal_type),
                request.depot_id
            ));
        }
        return Ok(());
    }

    let outcomes = food.reserve_meals(&requests).await?;

    let mut refused = 0;
    for (index, outcome) in outcomes.iter().enumerate() {
        let request = (outcomes.len() == requests.len()).then(|| &requests[index]);
        let date = outcome
            .date
            .or(request.map(|r| r.date))
            .map(|d| d.to_string())
            .unwrap_or_else(|| "?".to_owned());
        let meal = outcome
            .meal_type
            .as_ref()
            .or(request.map(|r| &r.meal_type))
            .map(|m| meal_name(m).to_owned())
            .unwrap_or_else(|| "?".to_owned());

        if outcome.success {
            good(format!("reserved {date} {meal}: {}", outcome.message));
        } else {
            refused += 1;
            bad(format!("refused  {date} {meal}: {}", outcome.message));
        }
    }

    if outcomes.len() < requests.len() {
        refused += requests.len() - outcomes.len();
    }
    if refused > 0 {
        // Reported as a refusal so the loop retries (only what is still missing).
        return Err(Refused(format!(
            "{refused} of {} reservations were refused",
            requests.len()
        ))
        .into());
    }
    Ok(())
}

// ------------------------------------------------------------------- loop

/// `true` if the machine was suspended between two ticks: the wall clock moved
/// on by much more than the monotonic clock (which stops while suspended).
fn suspended(wall_elapsed: Duration, monotonic_elapsed: std::time::Duration) -> bool {
    let monotonic = Duration::from_std(monotonic_elapsed).unwrap_or_else(|_| Duration::zero());
    wall_elapsed - monotonic > Duration::seconds(RESUME_THRESHOLD_SECS)
}

/// Checks right away (once per logon), after every wake-up from suspend, and
/// then every `interval_hours`; failed checks are retried (see `retry.rs`).
///
/// Polls the clock instead of sleeping the whole interval: sleeping uses the
/// monotonic clock, which does not advance while the machine is suspended.
pub async fn run_loop(dry_run: bool) -> Result<()> {
    let mut retry = Retry::default();
    let mut next = Utc::now();
    let mut last_wall = Utc::now();
    let mut last_monotonic = Instant::now();

    loop {
        let wall = Utc::now();
        let monotonic = Instant::now();

        if suspended(wall - last_wall, monotonic - last_monotonic) {
            info(format!(
                "woke up from suspend: checking in {RESUME_GRACE_SECS} seconds"
            ));
            retry.reset();
            next = wall + Duration::seconds(RESUME_GRACE_SECS);
        }
        last_wall = wall;
        last_monotonic = monotonic;

        if wall >= next {
            let interval = Schedule::load()
                .map(|schedule| schedule.interval_hours)
                .unwrap_or(12)
                .max(1);
            let regular = || Duration::hours(interval as i64);

            next = match check(dry_run).await {
                Ok(()) => {
                    retry.reset();
                    Utc::now() + regular()
                }
                Err(error) => {
                    bad(format!("check failed: {error:#}"));
                    match retry.failed(classify(&error)) {
                        Decision::Retry { after, reason } => {
                            warn(reason);
                            Utc::now() + after
                        }
                        Decision::GiveUp { reason } => {
                            warn(reason);
                            Utc::now() + regular()
                        }
                    }
                }
            };
            info(format!(
                "next check at {}",
                next.with_timezone(&Local).format("%Y-%m-%d %H:%M")
            ));
        }

        tokio::time::sleep(std::time::Duration::from_secs(TICK_SECONDS)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_suspend_from_clock_gap() {
        let tick = std::time::Duration::from_secs(30);
        assert!(!suspended(Duration::seconds(30), tick));
        assert!(!suspended(Duration::seconds(41), tick)); // small drift
        assert!(suspended(Duration::seconds(3600), tick)); // slept for an hour
    }
}
