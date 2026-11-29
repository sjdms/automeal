use chrono::{DateTime, Utc};
use reqwest::header::AUTHORIZATION;

use crate::endpoints::food_services::WebetuFoodServices;
use crate::error::{Result, WebetuError};
use crate::models::auth::{ConfigurationResponse, LoginResponse};
use crate::models::residence::Dia;

pub struct WebetuClient {
    pub(crate) client: reqwest::Client,
    pub(crate) username: String,
    pub(crate) password: String,
    pub(crate) base_urls: WebetuBaseUrls,
    /// Wilaya code (e.g. 16 for Algiers) sent to the ONOU API.
    /// Falls back to the one returned at login, if any.
    pub(crate) wilaya: Option<u8>,

    pub(crate) user_information: Option<WebetuUserInformation>,
}

pub(crate) struct WebetuToken {
    pub access_token: String,
    pub expires_at: DateTime<Utc>,
}

impl WebetuToken {
    pub fn is_expired(&self) -> bool {
        Utc::now() >= self.expires_at
    }
}

pub(crate) struct WebetuUserInformation {
    pub token: WebetuToken,
    pub user_id: u64,
    pub uuid: String,
    pub individual_id: u64,
    pub etablissement_id: u64,
    pub dia_id: u32,
    /// Wilaya reported by the login response, when it is a valid number.
    pub wilaya: Option<u8>,
    /// Residence of the latest academic year's accommodation, if any.
    pub residence_id: Option<u64>,
}

pub struct WebetuBaseUrls {
    pub progres: String,
    pub transport: String,
    pub onou_services: String,
    pub food_services: String,
}
impl WebetuBaseUrls {
    pub fn new(
        progres: String,
        transport: String,
        onou_services: String,
        food_services: String,
    ) -> Self {
        Self {
            progres,
            transport,
            onou_services,
            food_services,
        }
    }

    pub fn progres_url(&self) -> &str {
        self.progres.trim_end_matches('/')
    }

    pub fn transport_url(&self) -> &str {
        self.transport.trim_end_matches('/')
    }

    pub fn onou_services_url(&self) -> &str {
        self.onou_services.trim_end_matches('/')
    }

    pub fn food_services_url(&self) -> &str {
        self.food_services.trim_end_matches('/')
    }
}

const CONFIGURATION_URL: &str = "https://api-webetu.mesrs.dz/api/infos/configuration";

impl WebetuClient {
    pub async fn new(username: impl Into<String>, password: impl Into<String>) -> Result<Self> {
        let client = reqwest::Client::new();

        let base_urls = Self::get_base_urls().await?;

        Ok(WebetuClient {
            client,
            username: username.into(),
            password: password.into(),
            base_urls,
            wilaya: None,
            user_information: None,
        })
    }

    /// Sets the wilaya code (e.g. `16` for Algiers) sent to the ONOU API.
    pub fn with_wilaya(mut self, wilaya: u8) -> Self {
        self.wilaya = Some(wilaya);
        self
    }

    pub async fn get_base_urls() -> Result<WebetuBaseUrls> {
        let config: ConfigurationResponse = reqwest::get(CONFIGURATION_URL)
            .await?
            .error_for_status()?
            .json()
            .await?;

        Ok(WebetuBaseUrls::new(
            config.url_api_progres,
            config.url_api_trans,
            config.url_api_onou,
            config.url_api_resto,
        ))
    }

    pub async fn login(&mut self) -> Result<()> {
        let login_url = format!("{}/api/authentication/v1/", self.base_urls.progres_url());

        let login_data = serde_json::json!({
            "username": &self.username,
            "password": &self.password
        });

        let response = self.client.post(login_url).json(&login_data).send().await?;

        let status = response.status();
        if !status.is_success() {
            return Err(WebetuError::LoginFailed(status));
        }

        let login: LoginResponse = response.json().await?;

        let dia_id = login
            .dias
            .parse::<u32>()
            .map_err(|_| WebetuError::InvalidResponse(format!("`dias` is not a number: {:?}", login.dias)))?;

        let residence_id = self.fetch_residence_id(&login.token, &login.uuid).await?;

        self.user_information = Some(WebetuUserInformation {
            token: WebetuToken {
                access_token: login.token,
                expires_at: login.expiration_date.with_timezone(&Utc),
            },
            user_id: login.user_id,
            uuid: login.uuid,
            individual_id: login.id_individu,
            etablissement_id: login.etablissement_id,
            dia_id,
            wilaya: login.wilaya.trim().parse().ok(),
            residence_id,
        });
        Ok(())
    }

    /// Looks up the residence of the most recent accommodation record.
    /// The Progres API expects the raw token (no `Bearer` prefix).
    async fn fetch_residence_id(&self, token: &str, uuid: &str) -> Result<Option<u64>> {
        let url = format!("{}/api/infos/bac/{}/demandesHebregement", self.base_urls.progres_url(), uuid);

        let dias: Vec<Dia> = self
            .client
            .get(url)
            .header(AUTHORIZATION, token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        Ok(dias
            .into_iter()
            .max_by_key(|dia| dia.id_annee_academique)
            .map(|dia| dia.id_residance))
    }

    pub fn food_services(&self) -> WebetuFoodServices<'_> {
        WebetuFoodServices::new(self)
    }
}
