use chrono::NaiveDate;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MealType {
    Breakfast,
    Lunch,
    Dinner,
    /// A meal type this crate does not know about (raw French label).
    Unknown(String),
}

impl MealType {
    fn from_labels(ar: &str, fr: &str) -> Self {
        match ar.trim() {
            "فطور" => return Self::Breakfast,
            "غداء" => return Self::Lunch,
            "عشاء" => return Self::Dinner,
            _ => {}
        }
        match fr.trim() {
            "Petit-déjeuner" => Self::Breakfast,
            "Déjeuner" => Self::Lunch,
            "Dîner" => Self::Dinner,
            other => Self::Unknown(other.to_owned()),
        }
    }
}

/// A meal the student has reserved.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "RawReservedMeal")]
pub struct ReservedMeal {
    pub id: u64,
    pub meal_type: MealType,
    pub date: NaiveDate,
    /// Regional university services directorate (DOU).
    pub dou_ar: String,
    pub dou_fr: String,
    /// Restaurant / residence where the meal is served.
    pub depot_ar: String,
    pub depot_fr: String,
    /// Whether the reservation can still be cancelled.
    pub can_delete: bool,
}

#[derive(Deserialize)]
struct RawReservedMeal {
    id: u64,
    mealtype_ar: String,
    mealtype_fr: String,
    date_reserve: NaiveDate,
    dou_ar: String,
    dou_fr: String,
    depot_ar: String,
    depot_fr: String,
    candelete: bool,
}

impl From<RawReservedMeal> for ReservedMeal {
    fn from(raw: RawReservedMeal) -> Self {
        Self {
            id: raw.id,
            meal_type: MealType::from_labels(&raw.mealtype_ar, &raw.mealtype_fr),
            date: raw.date_reserve,
            dou_ar: raw.dou_ar,
            dou_fr: raw.dou_fr.trim().to_owned(),
            depot_ar: raw.depot_ar,
            depot_fr: raw.depot_fr.trim().to_owned(),
            can_delete: raw.candelete,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::pagination::Paginated;

    #[test]
    fn parses_meal_reservations_page() {
        let json = r#"{
            "data": [
                {"id": 76711721, "mealtype_ar": "\u0641\u0637\u0648\u0631", "mealtype_fr": "Petit-d\u00e9jeuner",
                 "date_reserve": "2026-11-28", "dou_ar": "x", "dou_fr": "Alger Ihaddaden",
                 "depot_ar": "y", "depot_fr": "Mahelma 01 -Alger ", "candelete": false},
                {"id": 76711936, "mealtype_ar": "\u0639\u0634\u0627\u0621", "mealtype_fr": "D\u00eener",
                 "date_reserve": "2026-11-29", "dou_ar": "x", "dou_fr": "Alger Ihaddaden",
                 "depot_ar": "y", "depot_fr": "Mahelma 01 -Alger ", "candelete": true}
            ],
            "links": {"first": "a", "last": "a", "prev": null, "next": null},
            "meta": {"current_page": 1, "last_page": 1, "per_page": 21, "total": 2, "from": 1, "to": 2, "path": "p", "links": []}
        }"#;

        let page: Paginated<ReservedMeal> = serde_json::from_str(json).unwrap();
        assert_eq!(page.meta.last_page, 1);
        assert_eq!(page.data[0].meal_type, MealType::Breakfast);
        assert_eq!(page.data[0].date, NaiveDate::from_ymd_opt(2026, 11, 28).unwrap());
        assert_eq!(page.data[0].depot_fr, "Mahelma 01 -Alger");
        assert!(!page.data[0].can_delete);
        assert_eq!(page.data[1].meal_type, MealType::Dinner);
        assert!(page.data[1].can_delete);
    }
}
