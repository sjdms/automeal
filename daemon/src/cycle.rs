use std::collections::HashSet;
use std::fmt::Display;

use anyhow::Result;
use chrono::{Datelike, Duration, Local, NaiveDate, Utc};
use webetu_wrapper::prelude::{MealReservationRequest, MealType};

use crate::schedule::{Schedule, resolve};

/// Retry delay after a failed check (no network at logon, server down...).
const RETRY_MINUTES: i64 = 15;

pub fn log(message: impl Display) {
    println!("[{}] {message}", Local::now().format("%Y-%m-%d %H:%M:%S"));
}

fn menu_type(meal: &MealType) -> u8 {
    meal.menu_type().unwrap_or(u8::MAX)
}

/// One check: for tomorrow and the following days, reserve every scheduled
/// meal that is not reserved yet.
pub async fn check(dry_run: bool) -> Result<()> {
    let schedule = Schedule::load()?;
    if schedule.is_empty() {
        log("the schedule is empty: nothing to do (see `webetud schedule set --help`)");
        return Ok(());
    }

    let today = Local::now().date_naive();
    let dates: Vec<NaiveDate> = (1..=i64::from(schedule.days_ahead))
        .map(|offset| today + Duration::days(offset))
        .collect();
    log(format!(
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
        log("everything scheduled is already reserved");
        return Ok(());
    }

    let depots = food.get_depots().await?;
    let mut requests = Vec::new();
    for (date, meal, resto) in missing {
        match resolve(&resto, &depots) {
            Ok(depot) if depot.serves(&meal) => {
                requests.push(MealReservationRequest::new(date, meal, depot.id));
            }
            Ok(depot) => log(format!(
                "skipping {date} {meal:?}: {} does not serve it",
                depot.name()
            )),
            Err(error) => log(format!("skipping {date} {meal:?}: {error}")),
        }
    }

    if requests.is_empty() {
        log("nothing could be reserved");
        return Ok(());
    }

    if dry_run {
        for request in &requests {
            log(format!(
                "would reserve {} {:?} at {}",
                request.date, request.meal_type, request.depot_id
            ));
        }
        return Ok(());
    }

    let outcomes = food.reserve_meals(&requests).await?;
    for (index, outcome) in outcomes.iter().enumerate() {
        let request = (outcomes.len() == requests.len()).then(|| &requests[index]);
        let date = outcome.date.or(request.map(|r| r.date));
        let meal = outcome.meal_type.as_ref().or(request.map(|r| &r.meal_type));
        log(format!(
            "{} {} {:?}: {}",
            if outcome.success { "reserved" } else { "FAILED  " },
            date.map(|d| d.to_string()).unwrap_or_else(|| "?".to_owned()),
            meal,
            outcome.message
        ));
    }
    Ok(())
}

/// Checks right away (once per logon), then every `interval_hours`.
///
/// Polls the wall clock instead of sleeping the whole interval, so a laptop
/// that was suspended catches up as soon as it wakes.
pub async fn run_loop(dry_run: bool) -> Result<()> {
    let mut next = Utc::now();

    loop {
        if Utc::now() >= next {
            let interval = Schedule::load()
                .map(|schedule| schedule.interval_hours)
                .unwrap_or(12)
                .max(1);

            next = match check(dry_run).await {
                Ok(()) => Utc::now() + Duration::hours(interval as i64),
                Err(error) => {
                    log(format!(
                        "check failed: {error:#}; retrying in {RETRY_MINUTES} minutes"
                    ));
                    Utc::now() + Duration::minutes(RETRY_MINUTES)
                }
            };
            log(format!(
                "next check at {}",
                next.with_timezone(&Local).format("%Y-%m-%d %H:%M")
            ));
        }
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
    }
}
