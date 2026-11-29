use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use chrono::Weekday;
use serde::{Deserialize, Serialize};
use webetu_wrapper::prelude::{Depot, MealType};

pub const WEEK: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];

pub fn day_key(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "monday",
        Weekday::Tue => "tuesday",
        Weekday::Wed => "wednesday",
        Weekday::Thu => "thursday",
        Weekday::Fri => "friday",
        Weekday::Sat => "saturday",
        Weekday::Sun => "sunday",
    }
}

/// Where a meal should be reserved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Resto {
    /// Your own residence restaurant, whatever its id is.
    Residence,
    /// A restaurant by id (see `webetu restos`).
    Id(u64),
}

impl From<Resto> for String {
    fn from(resto: Resto) -> String {
        match resto {
            Resto::Residence => "residence".to_owned(),
            Resto::Id(id) => id.to_string(),
        }
    }
}

impl TryFrom<String> for Resto {
    type Error = String;

    fn try_from(value: String) -> std::result::Result<Self, String> {
        let value = value.trim().to_lowercase();
        if value == "residence" || value == "home" {
            return Ok(Resto::Residence);
        }
        value
            .parse::<u64>()
            .map(Resto::Id)
            .map_err(|_| format!("`{value}` is not `residence` or a restaurant id"))
    }
}

impl std::fmt::Display for Resto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Resto::Residence => write!(f, "residence"),
            Resto::Id(id) => write!(f, "{id}"),
        }
    }
}

/// What to reserve on one weekday. A missing meal is never reserved.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayPlan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breakfast: Option<Resto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lunch: Option<Resto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dinner: Option<Resto>,
}

impl DayPlan {
    pub fn get(&self, meal: &MealType) -> Option<&Resto> {
        match meal {
            MealType::Breakfast => self.breakfast.as_ref(),
            MealType::Lunch => self.lunch.as_ref(),
            MealType::Dinner => self.dinner.as_ref(),
            MealType::Unknown(_) => None,
        }
    }

    pub fn set(&mut self, meal: &MealType, resto: Option<Resto>) {
        match meal {
            MealType::Breakfast => self.breakfast = resto,
            MealType::Lunch => self.lunch = resto,
            MealType::Dinner => self.dinner = resto,
            MealType::Unknown(_) => {}
        }
    }

    pub fn is_empty(&self) -> bool {
        self.breakfast.is_none() && self.lunch.is_none() && self.dinner.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schedule {
    /// How many days after today are kept reserved (default 3: tomorrow, +1, +2).
    #[serde(default = "default_days_ahead")]
    pub days_ahead: u32,
    /// Hours between two checks (default 12).
    #[serde(default = "default_interval_hours")]
    pub interval_hours: u64,
    /// Keyed by lowercase weekday name.
    #[serde(default)]
    pub days: BTreeMap<String, DayPlan>,
}

fn default_days_ahead() -> u32 {
    3
}

fn default_interval_hours() -> u64 {
    12
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            days_ahead: default_days_ahead(),
            interval_hours: default_interval_hours(),
            days: BTreeMap::new(),
        }
    }
}

impl Schedule {
    pub fn path() -> Result<PathBuf> {
        if let Some(path) = std::env::var_os("WEBETU_SCHEDULE") {
            return Ok(PathBuf::from(path));
        }
        Ok(store::config_dir()?.join("schedule.json"))
    }

    /// An empty default schedule when the file does not exist yet.
    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .with_context(|| format!("{} is not a valid schedule", path.display())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        fs::write(&path, serde_json::to_string_pretty(self)?)
            .with_context(|| format!("writing {}", path.display()))
    }

    pub fn day(&self, day: Weekday) -> Option<&DayPlan> {
        self.days.get(day_key(day))
    }

    pub fn day_mut(&mut self, day: Weekday) -> &mut DayPlan {
        self.days.entry(day_key(day).to_owned()).or_default()
    }

    /// Drops days with nothing scheduled.
    pub fn tidy(&mut self) {
        self.days.retain(|_, plan| !plan.is_empty());
    }

    pub fn is_empty(&self) -> bool {
        self.days.values().all(DayPlan::is_empty)
    }
}

/// `friday`, `fri,sat`, `all` (case-insensitive).
pub fn parse_days(input: &str) -> Result<Vec<Weekday>> {
    let mut days: Vec<Weekday> = Vec::new();
    for part in input.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if part.eq_ignore_ascii_case("all") {
            days.extend(WEEK);
            continue;
        }
        let day: Weekday = part
            .parse()
            .map_err(|_| anyhow::anyhow!("`{part}` is not a weekday (try friday, fri,sat or all)"))?;
        days.push(day);
    }
    if days.is_empty() {
        bail!("no days given");
    }
    days.sort_by_key(|day| day.num_days_from_monday());
    days.dedup();
    Ok(days)
}

/// Finds the one restaurant whose name contains `query` (any language, case-insensitive).
pub fn match_depot<'a>(depots: &'a [Depot], query: &str) -> Result<&'a Depot> {
    let needle = query.trim().to_lowercase();
    let matches: Vec<&Depot> = depots
        .iter()
        .filter(|depot| {
            [&depot.name_fr, &depot.name_en, &depot.name_ar]
                .iter()
                .any(|name| name.to_lowercase().contains(&needle))
        })
        .collect();

    match matches.as_slice() {
        [depot] => Ok(*depot),
        [] => bail!(
            "no restaurant matches `{query}`. Available:\n{}",
            list(depots.iter())
        ),
        many => bail!(
            "`{query}` matches several restaurants, use an id:\n{}",
            list(many.iter().copied())
        ),
    }
}

fn list<'a>(depots: impl Iterator<Item = &'a Depot>) -> String {
    depots
        .map(|depot| format!("  {:<6} {}", depot.id, depot.name()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Resolves a schedule entry to a restaurant the student can reserve at.
pub fn resolve<'a>(resto: &Resto, depots: &'a [Depot]) -> Result<&'a Depot> {
    match resto {
        Resto::Id(id) => depots
            .iter()
            .find(|depot| depot.id == *id)
            .with_context(|| format!("restaurant {id} is not in your list")),
        Resto::Residence => {
            let mut own = depots.iter().filter(|depot| depot.is_residence);
            match (own.next(), own.next()) {
                (Some(depot), None) => Ok(depot),
                _ => bail!("could not tell which restaurant is your residence; use an id"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn depots() -> Vec<Depot> {
        serde_json::from_str(
            r#"[
            {"id": 183, "nameAR": "معالمة 01 -الجزائر", "nameEN": "Mahelma 01 -Alger ", "nameFR": "Mahelma 01 -Alger ",
             "isRu": 1, "breakfast": true, "lunch": true, "dinner": true},
            {"id": 501, "nameAR": "المطعم المركزي بوزريعة", "nameEN": "المطعم المركزي بوزريعة", "nameFR": "المطعم المركزي بوزريعة",
             "isRu": 0, "breakfast": false, "lunch": true, "dinner": false},
            {"id": 506, "nameAR": "المطعم المركزي الزيانية", "nameEN": "المطعم المركزي الزيانية", "nameFR": "المطعم المركزي الزيانية",
             "isRu": 0, "breakfast": false, "lunch": true, "dinner": false}
        ]"#,
        )
        .unwrap()
    }

    #[test]
    fn resto_round_trips_through_json() {
        let plan = DayPlan {
            breakfast: Some(Resto::Residence),
            lunch: Some(Resto::Id(501)),
            dinner: None,
        };
        let json = serde_json::to_string(&plan).unwrap();
        assert_eq!(json, r#"{"breakfast":"residence","lunch":"501"}"#);
        assert_eq!(serde_json::from_str::<DayPlan>(&json).unwrap(), plan);
    }

    #[test]
    fn parses_day_lists() {
        assert_eq!(parse_days("fri, Saturday").unwrap(), vec![Weekday::Fri, Weekday::Sat]);
        assert_eq!(parse_days("all").unwrap().len(), 7);
        assert!(parse_days("someday").is_err());
    }

    #[test]
    fn matches_restaurants_by_name() {
        let depots = depots();
        assert_eq!(match_depot(&depots, "mahelma").unwrap().id, 183);
        assert_eq!(match_depot(&depots, "بوزريعة").unwrap().id, 501);
        assert!(match_depot(&depots, "المركزي").is_err()); // ambiguous
        assert!(match_depot(&depots, "nowhere").is_err());
    }

    #[test]
    fn resolves_residence() {
        let depots = depots();
        assert_eq!(resolve(&Resto::Residence, &depots).unwrap().id, 183);
        assert_eq!(resolve(&Resto::Id(506), &depots).unwrap().id, 506);
        assert!(resolve(&Resto::Id(1), &depots).is_err());
    }
}
