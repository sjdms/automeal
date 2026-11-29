use chrono::{Datelike, NaiveDate, Weekday};
use unicode_width::UnicodeWidthStr;
use webetu_wrapper::prelude::{Depot, MealType, ReservedMeal};

use crate::arabic;
use crate::cli::{ArabicMode, Lang};

pub enum Word {
    Date,
    Meal,
    Id,
    Cancellable,
    Resto,
    Name,
    Yes,
    No,
    YourResidence,
    Legend,
    NoReservations,
}

/// Language and Arabic-rendering settings; every string it returns is ready to print.
pub struct Ui {
    lang: Lang,
    arabic: ArabicMode,
}

impl Ui {
    pub fn new(lang: Lang, arabic: ArabicMode) -> Self {
        Self { lang, arabic }
    }

    /// Prepares arbitrary text (server messages, names) for printing.
    pub fn text(&self, text: &str) -> String {
        match self.arabic {
            ArabicMode::Raw => text.to_owned(),
            ArabicMode::Visual => arabic::visual(text),
        }
    }

    /// Pads to a display width (wide and combining characters counted correctly).
    pub fn pad(&self, text: &str, width: usize) -> String {
        let current = UnicodeWidthStr::width(text);
        if current >= width {
            text.to_owned()
        } else {
            format!("{text}{}", " ".repeat(width - current))
        }
    }

    pub fn word(&self, word: Word) -> String {
        let (en, fr, ar) = match word {
            Word::Date => ("DATE", "DATE", "التاريخ"),
            Word::Meal => ("MEAL", "REPAS", "الوجبة"),
            Word::Id => ("ID", "ID", "المعرف"),
            Word::Cancellable => ("CANCEL", "ANNULABLE", "إلغاء"),
            Word::Resto => ("RESTO", "RESTO", "المطعم"),
            Word::Name => ("NAME", "NOM", "الاسم"),
            Word::Yes => ("yes", "oui", "نعم"),
            Word::No => ("no", "non", "لا"),
            Word::YourResidence => ("(your residence)", "(votre résidence)", "(إقامتك)"),
            Word::Legend => (
                "B = breakfast, L = lunch, D = dinner",
                "P = petit-déjeuner, D = déjeuner, S = dîner",
                "ف = فطور، غ = غداء، ع = عشاء",
            ),
            Word::NoReservations => ("No reservations.", "Aucune réservation.", "لا توجد حجوزات."),
        };
        self.text(match self.lang {
            Lang::En => en,
            Lang::Fr => fr,
            Lang::Ar => ar,
        })
    }

    /// Column letters for breakfast, lunch, dinner.
    pub fn meal_letters(&self) -> [String; 3] {
        let letters = match self.lang {
            Lang::En => ["B", "L", "D"],
            Lang::Fr => ["P", "D", "S"],
            Lang::Ar => ["ف", "غ", "ع"],
        };
        letters.map(|letter| self.text(letter))
    }

    pub fn meal(&self, meal: &MealType) -> String {
        let name = match (meal, self.lang) {
            (MealType::Breakfast, Lang::En) => "Breakfast",
            (MealType::Breakfast, Lang::Fr) => "Petit-déjeuner",
            (MealType::Breakfast, Lang::Ar) => "فطور",
            (MealType::Lunch, Lang::En) => "Lunch",
            (MealType::Lunch, Lang::Fr) => "Déjeuner",
            (MealType::Lunch, Lang::Ar) => "غداء",
            (MealType::Dinner, Lang::En) => "Dinner",
            (MealType::Dinner, Lang::Fr) => "Dîner",
            (MealType::Dinner, Lang::Ar) => "عشاء",
            (MealType::Unknown(label), _) => label,
        };
        self.text(name)
    }

    /// Weekday name followed by the ISO date.
    pub fn date(&self, date: NaiveDate) -> String {
        let name = match (self.lang, date.weekday()) {
            (Lang::En, Weekday::Mon) => "Mon",
            (Lang::En, Weekday::Tue) => "Tue",
            (Lang::En, Weekday::Wed) => "Wed",
            (Lang::En, Weekday::Thu) => "Thu",
            (Lang::En, Weekday::Fri) => "Fri",
            (Lang::En, Weekday::Sat) => "Sat",
            (Lang::En, Weekday::Sun) => "Sun",
            (Lang::Fr, Weekday::Mon) => "lun.",
            (Lang::Fr, Weekday::Tue) => "mar.",
            (Lang::Fr, Weekday::Wed) => "mer.",
            (Lang::Fr, Weekday::Thu) => "jeu.",
            (Lang::Fr, Weekday::Fri) => "ven.",
            (Lang::Fr, Weekday::Sat) => "sam.",
            (Lang::Fr, Weekday::Sun) => "dim.",
            (Lang::Ar, Weekday::Mon) => "الاثنين",
            (Lang::Ar, Weekday::Tue) => "الثلاثاء",
            (Lang::Ar, Weekday::Wed) => "الأربعاء",
            (Lang::Ar, Weekday::Thu) => "الخميس",
            (Lang::Ar, Weekday::Fri) => "الجمعة",
            (Lang::Ar, Weekday::Sat) => "السبت",
            (Lang::Ar, Weekday::Sun) => "الأحد",
        };
        self.text(&format!("{name} {date}"))
    }

    pub fn depot_name(&self, depot: &Depot) -> String {
        match self.lang {
            Lang::Ar => self.text(depot.name_ar.trim()),
            _ => self.text(depot.name()),
        }
    }

    /// Restaurant of a reservation.
    pub fn reserved_depot(&self, meal: &ReservedMeal) -> String {
        let name = match self.lang {
            Lang::Ar => meal.depot_ar.trim(),
            _ => meal.depot_fr.trim(),
        };
        self.text(name)
    }
}
