mod client;
mod error;

mod endpoints;
pub mod models;

pub mod prelude {
    pub use crate::client::{WebetuBaseUrls, WebetuClient};
    pub use crate::endpoints::food_services::WebetuFoodServices;
    pub use crate::error::{Result, WebetuError};
    pub use crate::models::food::{MealType, ReservedMeal};
}

#[cfg(test)]
mod tests{
    mod reserved_meals;
}