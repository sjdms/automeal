use reqwest::header::AUTHORIZATION;
use serde::Serialize;

use crate::{
    client::WebetuClient,
    error::{Result, WebetuError},
    models::{
        food::{
            Depot, DepotsResponse, MealReservationOutcome, MealReservationRequest,
            ReserveMealsResponse, ReservedMeal,
        },
        pagination::Paginated,
    },
    onou_sign,
};

pub struct WebetuFoodServices<'a> {
    client: &'a WebetuClient,
}

/// Credentials shared by every ONOU food-service call.
struct Session<'a> {
    uuid: &'a str,
    token: &'a str,
    residence: u64,
    wilaya: Option<u8>,
}

/// Body of `DELETE /api/reservemeal/{id}`; also the base of the reserve body.
#[derive(Serialize)]
struct AuthBody<'a> {
    uuid: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    wilaya: Option<String>,
    residence: u64,
    token: &'a str,
}

/// Body of `POST /api/reservemeal`.
#[derive(Serialize)]
struct ReserveBody<'a> {
    #[serde(flatten)]
    auth: AuthBody<'a>,
    /// Each entry is a JSON object serialized *as a string*.
    details: Vec<String>,
}

#[derive(Serialize)]
struct ReservationDetail {
    date_reserve: chrono::NaiveDate,
    menu_type: u8,
    #[serde(rename = "idDepot")]
    id_depot: u64,
}

impl<'a> Session<'a> {
    fn auth_body(&self) -> AuthBody<'a> {
        AuthBody {
            uuid: self.uuid,
            wilaya: self.wilaya.map(|w| w.to_string()),
            residence: self.residence,
            token: self.token,
        }
    }

    /// The ONOU API wants the `Bearer` prefix (unlike the Progres API).
    fn bearer(&self) -> String {
        format!("Bearer {}", self.token)
    }
}

impl<'a> WebetuFoodServices<'a> {
    pub fn new(client: &'a WebetuClient) -> Self {
        WebetuFoodServices { client }
    }

    fn session(&self) -> Result<Session<'a>> {
        let client: &'a WebetuClient = self.client;
        let info = client
            .user_information
            .as_ref()
            .ok_or(WebetuError::NotLoggedIn)?;

        if info.token.is_expired() {
            return Err(WebetuError::TokenExpired);
        }

        Ok(Session {
            uuid: &info.uuid,
            token: &info.token.access_token,
            residence: info.residence_id.ok_or(WebetuError::NoResidence)?,
            wilaya: client.wilaya.or(info.wilaya),
        })
    }

    /// Lists the restaurants the student can reserve meals at.
    pub async fn get_depots(&self) -> Result<Vec<Depot>> {
        let session = self.session()?;

        let url = format!(
            "{}/api/getdepotres",
            self.client.base_urls.onou_services_url()
        );

        let mut query: Vec<(&str, String)> = vec![
            ("uuid", session.uuid.to_owned()),
            ("residence", session.residence.to_string()),
            ("token", session.token.to_owned()),
        ];
        if let Some(wilaya) = session.wilaya {
            query.push(("wilaya", wilaya.to_string()));
        }

        let response: DepotsResponse = onou_sign!(
            self.client
                .client
                .get(url)
                .header(AUTHORIZATION, session.bearer())
                .query(&query)
        )
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

        Ok(response.depots)
    }

    /// Returns every meal reservation of the logged-in student, across all pages.
    pub async fn get_reserved_meals(&self) -> Result<Vec<ReservedMeal>> {
        let client = self.client;
        let session = self.session()?;

        let url = format!(
            "{}/api/meal-reservations/student",
            client.base_urls.onou_services_url()
        );

        let mut meals = Vec::new();
        let mut page: u32 = 1;

        loop {
            let mut query: Vec<(&str, String)> = vec![
                ("uuid", session.uuid.to_owned()),
                ("residence", session.residence.to_string()),
                ("token", session.token.to_owned()),
                ("page", page.to_string()),
            ];
            if let Some(wilaya) = session.wilaya {
                query.push(("wilaya", wilaya.to_string()));
            }

            let response: Paginated<ReservedMeal> = onou_sign!(
                client
                    .client
                    .get(&url)
                    .header(AUTHORIZATION, session.bearer())
                    .query(&query)
            )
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

    /// Reserves several meals in one request (dates may be any days in the future).
    ///
    /// The returned outcomes are per meal: check [`MealReservationOutcome::success`],
    /// since an individual meal can be refused while the HTTP call itself succeeds.
    pub async fn reserve_meals(
        &self,
        requests: &[MealReservationRequest],
    ) -> Result<Vec<MealReservationOutcome>> {
        if requests.is_empty() {
            return Err(WebetuError::InvalidRequest(
                "no meals to reserve".to_owned(),
            ));
        }

        let session = self.session()?;

        let details = requests
            .iter()
            .map(|request| -> Result<String> {
                let menu_type = request.meal_type.menu_type().ok_or_else(|| {
                    WebetuError::InvalidRequest(format!(
                        "cannot reserve unknown meal type {:?}",
                        request.meal_type
                    ))
                })?;

                Ok(serde_json::to_string(&ReservationDetail {
                    date_reserve: request.date,
                    menu_type,
                    id_depot: request.depot_id,
                })?)
            })
            .collect::<Result<Vec<String>>>()?;

        let body = ReserveBody {
            auth: session.auth_body(),
            details,
        };

        let url = format!(
            "{}/api/reservemeal",
            self.client.base_urls.onou_services_url()
        );

        let response = onou_sign!(
            self.client
                .client
                .post(url)
                .header(AUTHORIZATION, session.bearer()),
            json = body
        )?
        .send()
        .await?;

        let status = response.status();
        let text = response.text().await?;
        if !status.is_success() {
            return Err(WebetuError::Api { status, body: text });
        }

        let response: ReserveMealsResponse = serde_json::from_str(&text).map_err(|error| {
            WebetuError::InvalidResponse(format!("{error}; body: {text}"))
        })?;

        if response.data.is_empty() && !response.success {
            return Err(WebetuError::Rejected(
                response.message.unwrap_or(text),
            ));
        }

        Ok(response.data)
    }

    /// Reserves a single meal.
    pub async fn reserve_meal(
        &self,
        request: MealReservationRequest,
    ) -> Result<MealReservationOutcome> {
        self.reserve_meals(std::slice::from_ref(&request))
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| {
                WebetuError::InvalidResponse("reservation response contained no results".to_owned())
            })
    }

    /// Cancels a reservation by its id (see [`ReservedMeal::id`]).
    /// Only reservations with `can_delete == true` can be cancelled.
    pub async fn delete_reservation(&self, meal_id: u64) -> Result<()> {
        let session = self.session()?;

        let url = format!(
            "{}/api/reservemeal/{}",
            self.client.base_urls.onou_services_url(),
            meal_id
        );

        onou_sign!(
            self.client
                .client
                .delete(url)
                .header(AUTHORIZATION, session.bearer()),
            json = session.auth_body()
        )?
        .send()
        .await?
        .error_for_status()?;

        Ok(())
    }
}
