use reqwest::header::AUTHORIZATION;

use crate::{
    client::WebetuClient,
    error::{Result, WebetuError},
    models::{food::ReservedMeal, pagination::Paginated},
};

pub struct WebetuFoodServices<'a> {
    client: &'a WebetuClient,
}

impl<'a> WebetuFoodServices<'a> {
    pub fn new(client: &'a WebetuClient) -> Self {
        WebetuFoodServices { client }
    }

    /// Returns every meal reservation of the logged-in student, across all pages.
    pub async fn get_reserved_meals(&self) -> Result<Vec<ReservedMeal>> {
        let client = self.client;
        let info = client
            .user_information
            .as_ref()
            .ok_or(WebetuError::NotLoggedIn)?;

        if info.token.is_expired() {
            return Err(WebetuError::TokenExpired);
        }

        let residence = info.residence_id.ok_or(WebetuError::NoResidence)?;
        let wilaya = client.wilaya.or(info.wilaya);

        let url = format!(
            "{}/api/meal-reservations/student",
            client.base_urls.onou_services_url()
        );
        let token = &info.token.access_token;

        let mut meals = Vec::new();
        let mut page: u32 = 1;

        loop {
            let mut query: Vec<(&str, String)> = vec![
                ("uuid", info.uuid.clone()),
                ("residence", residence.to_string()),
                ("token", token.clone()),
                ("page", page.to_string()),
            ];
            if let Some(wilaya) = wilaya {
                query.push(("wilaya", wilaya.to_string()));
            }

            // The ONOU API wants the `Bearer` prefix (unlike the Progres API).
            let response: Paginated<ReservedMeal> = client
                .client
                .get(&url)
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .query(&query)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;

            let last_page = response.meta.last_page;
            meals.extend(response.data);

            if page >= last_page {
                break;
            }
            page += 1;
        }

        Ok(meals)
    }
}
