use webetu_wrapper::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let username = std::env::var("WEBETU_USERNAME").expect("WEBETU_USERNAME");
    let password = std::env::var("WEBETU_PASSWORD").expect("WEBETU_PASSWORD");

    let mut client = WebetuClient::new(username, password).await?.with_wilaya(16);
    client.login().await?;

    for meal in client.food_services().get_reserved_meals().await? {
        println!(
            "{} {:?} @ {} (cancellable: {})",
            meal.date, meal.meal_type, meal.depot_fr, meal.can_delete
        );
    }
    Ok(())
}
