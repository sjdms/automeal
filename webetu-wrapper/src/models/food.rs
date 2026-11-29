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
    fn from_arabic(label: &str) -> Option<Self> {
        match label.trim() {
            "فطور" => Some(Self::Breakfast),
            "غداء" => Some(Self::Lunch),
            "عشاء" => Some(Self::Dinner),
            _ => None,
        }
    }

    fn from_french(label: &str) -> Option<Self> {
        match label.trim() {
            "Petit-déjeuner" => Some(Self::Breakfast),
            "Déjeuner" => Some(Self::Lunch),
            "Dîner" => Some(Self::Dinner),
            _ => None,
        }
    }

    /// Parses the Arabic label first, then the French one. Empty labels are ignored.
    fn from_labels(ar: &str, fr: &str) -> Self {
        Self::from_arabic(ar).or_else(|| Self::from_french(fr)).unwrap_or_else(|| {
            let raw = if fr.trim().is_empty() { ar } else { fr };
            Self::Unknown(raw.trim().to_owned())
        })
    }

    /// The `menu_type` the reservation API expects (1 = breakfast, 2 = lunch, 3 = dinner).
    /// `None` for [`MealType::Unknown`], which cannot be reserved.
    pub fn menu_type(&self) -> Option<u8> {
        match self {
            Self::Breakfast => Some(1),
            Self::Lunch => Some(2),
            Self::Dinner => Some(3),
            Self::Unknown(_) => None,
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

/// A meal to reserve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MealReservationRequest {
    pub date: NaiveDate,
    /// Must not be [`MealType::Unknown`].
    pub meal_type: MealType,
    /// Restaurant id (`idDepot`) where the meal will be taken.
    pub depot_id: u64,
}

impl MealReservationRequest {
    pub fn new(date: NaiveDate, meal_type: MealType, depot_id: u64) -> Self {
        Self {
            date,
            meal_type,
            depot_id,
        }
    }
}

/// Per-meal result of a reservation call.
///
/// `date` and `meal_type` are `None` when the server leaves them out of a
/// (typically refused) entry.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "RawReservationOutcome")]
pub struct MealReservationOutcome {
    pub date: Option<NaiveDate>,
    pub meal_type: Option<MealType>,
    /// Whether this meal was reserved.
    pub success: bool,
    /// Message from the server (Arabic); empty when absent.
    pub message: String,
}

#[derive(Deserialize)]
struct RawReservationOutcome {
    #[serde(default, alias = "date_reserve")]
    date: Option<NaiveDate>,
    #[serde(default)]
    meal: Option<String>,
    #[serde(default)]
    status: bool,
    #[serde(default)]
    message: Option<String>,
}

impl From<RawReservationOutcome> for MealReservationOutcome {
    fn from(raw: RawReservationOutcome) -> Self {
        Self {
            date: raw.date,
            meal_type: raw
                .meal
                .filter(|meal| !meal.trim().is_empty())
                .map(|meal| MealType::from_labels(&meal, "")),
            success: raw.status,
            message: raw.message.unwrap_or_default(),
        }
    }
}

/// Response of `POST /api/reservemeal`.
#[derive(Debug, Deserialize)]
pub(crate) struct ReserveMealsResponse {
    #[serde(default)]
    pub success: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub data: Vec<MealReservationOutcome>,
}

/// A restaurant ("dépôt") the student can reserve meals at.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "RawDepot")]
pub struct Depot {
    pub id: u64,
    pub name_ar: String,
    pub name_en: String,
    pub name_fr: String,
    /// `true` for the student's own residence restaurant.
    pub is_residence: bool,
    pub breakfast: bool,
    pub lunch: bool,
    pub dinner: bool,
}

impl Depot {
    /// Best display name: the French/Latin one when present, else the Arabic one.
    pub fn name(&self) -> &str {
        let fr = self.name_fr.trim();
        if fr.is_empty() { self.name_ar.trim() } else { fr }
    }

    /// Whether this restaurant serves the given meal.
    pub fn serves(&self, meal: &MealType) -> bool {
        match meal {
            MealType::Breakfast => self.breakfast,
            MealType::Lunch => self.lunch,
            MealType::Dinner => self.dinner,
            MealType::Unknown(_) => false,
        }
    }
}

#[derive(Deserialize)]
struct RawDepot {
    id: u64,
    #[serde(rename = "nameAR")]
    name_ar: String,
    #[serde(rename = "nameEN")]
    name_en: String,
    #[serde(rename = "nameFR")]
    name_fr: String,
    #[serde(rename = "isRu")]
    is_ru: u8,
    breakfast: bool,
    lunch: bool,
    dinner: bool,
}

impl From<RawDepot> for Depot {
    fn from(raw: RawDepot) -> Self {
        Self {
            id: raw.id,
            name_ar: raw.name_ar,
            name_en: raw.name_en,
            name_fr: raw.name_fr,
            is_residence: raw.is_ru != 0,
            breakfast: raw.breakfast,
            lunch: raw.lunch,
            dinner: raw.dinner,
        }
    }
}

/// Response of `GET /api/getdepotres`.
#[derive(Debug, Deserialize)]
pub(crate) struct DepotsResponse {
    pub depots: Vec<Depot>,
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

    #[test]
    fn parses_reservation_response() {
        let json = r#"{
            "success": true,
            "data": [
                {"date": "2026-12-02", "meal": "\u0641\u0637\u0648\u0631", "status": true,
                 "message": "\u062a\u0645 \u0627\u0644\u062d\u062c\u0632 \u0628\u0646\u062c\u0627\u062d"},
                {"date": "2026-12-01", "meal": "\u063a\u062f\u0627\u0621", "status": false, "message": "x"}
            ]
        }"#;

        let response: ReserveMealsResponse = serde_json::from_str(json).unwrap();
        assert!(response.success);
        assert_eq!(response.data.len(), 2);
        assert_eq!(response.data[0].meal_type, Some(MealType::Breakfast));
        assert_eq!(response.data[0].date, NaiveDate::from_ymd_opt(2026, 12, 2));
        assert!(response.data[0].success);
        assert_eq!(response.data[1].meal_type, Some(MealType::Lunch));
        assert!(!response.data[1].success);
    }

    #[test]
    fn tolerates_entries_without_date() {
        let json = r#"{"success": false, "message": "refused",
            "data": [{"status": false, "message": "x"}, {"meal": "", "status": false}]}"#;

        let response: ReserveMealsResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.data.len(), 2);
        assert_eq!(response.data[0].date, None);
        assert_eq!(response.data[0].meal_type, None);
        assert_eq!(response.data[1].meal_type, None);
        assert_eq!(response.message.as_deref(), Some("refused"));
    }

    #[test]
    fn menu_types() {
        assert_eq!(MealType::Breakfast.menu_type(), Some(1));
        assert_eq!(MealType::Lunch.menu_type(), Some(2));
        assert_eq!(MealType::Dinner.menu_type(), Some(3));
        assert_eq!(MealType::Unknown("?".into()).menu_type(), None);
    }

    #[test]
    fn parses_depots() {
        let json = r#"{"depots": [
            {"id": 183, "nameAR": "معالمة 01 -الجزائر", "nameEN": "Mahelma 01 -Alger ", "nameFR": "Mahelma 01 -Alger ",
             "isRu": 1, "breakfast": true, "lunch": true, "dinner": true},
            {"id": 204, "nameAR": "اج عميروش", "nameEN": "اج عميروش", "nameFR": "اج عميروش",
             "isRu": 0, "breakfast": false, "lunch": true, "dinner": false}
        ]}"#;

        let response: DepotsResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.depots.len(), 2);
        assert!(response.depots[0].is_residence);
        assert_eq!(response.depots[0].name(), "Mahelma 01 -Alger");
        assert!(response.depots[0].serves(&MealType::Dinner));
        assert!(!response.depots[1].is_residence);
        assert!(response.depots[1].serves(&MealType::Lunch));
        assert!(!response.depots[1].serves(&MealType::Breakfast));
    }
}
