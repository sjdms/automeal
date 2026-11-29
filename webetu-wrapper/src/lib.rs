mod client;
mod error;

mod endpoints;
mod signing;
pub mod models;

pub mod prelude {
    pub use crate::client::{WebetuBaseUrls, WebetuClient, WebetuSession};
    pub use crate::endpoints::food_services::WebetuFoodServices;
    pub use crate::error::{Result, WebetuError};
    pub use crate::models::food::{
        Depot, MealReservationOutcome, MealReservationRequest, MealType, ReservedMeal,
    };
}

#[cfg(test)]
mod tests{
    mod reserved_meals;
    mod progres_signature_test;
}