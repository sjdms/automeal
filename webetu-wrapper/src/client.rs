use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Utc};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, USER_AGENT};
use serde::{Deserialize, Serialize};

use crate::endpoints::food_services::WebetuFoodServices;
use crate::error::{Result, WebetuError};
use crate::models::auth::{ConfigurationResponse, LoginResponse};
use crate::models::residence::Dia;
use crate::onou_sign;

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

/// A logged-in session that can be saved and restored (see
/// [`WebetuClient::session`] / [`WebetuClient::restore_session`]).
///
/// Contains the access token: treat it like a password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebetuSession {
    pub access_token: String,
    pub expires_at: DateTime<Utc>,
    pub user_id: u64,
    pub uuid: String,
    pub individual_id: u64,
    pub etablissement_id: u64,
    pub dia_id: u32,
    pub wilaya: Option<u8>,
    pub residence_id: Option<u64>,
}

impl WebetuSession {
    /// `true` once the token is expired or about to expire (60 s safety margin).
    pub fn is_expired(&self) -> bool {
        Utc::now() + chrono::Duration::seconds(60) >= self.expires_at
    }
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
pub(crate) const USER_AGENT_VALUE: &str = "okhttp/4.12.0";

impl WebetuClient {
    pub async fn new(username: impl Into<String>, password: impl Into<String>) -> Result<Self> {
        let mut default_headers = HeaderMap::new();
        default_headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));

        let client = reqwest::Client::builder()
            .default_headers(default_headers)
            .build()?;

        let base_urls = Self::get_base_urls(&client).await?;

        Ok(WebetuClient {
            client,
            username: username.into(),
            password: password.into(),
            base_urls,
            wilaya: None,
            user_information: None,
        })
    }

    pub async fn get_base_urls(client: &reqwest::Client) -> Result<WebetuBaseUrls> {
        let config: ConfigurationResponse = client
            .get(CONFIGURATION_URL)
            .send()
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

        let dia_id = login.dias.parse::<u32>().map_err(|_| {
            WebetuError::InvalidResponse(format!("`dias` is not a number: {:?}", login.dias))
        })?;

        let wilaya = self.get_wilaya(&login.token, dia_id).await?;
        let residence_id = self.fetch_residence_id(&login.token, &login.uuid).await?;

        if let Some(resid_id) = residence_id {
            self.login_to_gs_api(&login.token, resid_id, wilaya, &login.uuid)
                .await?;
        }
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
            wilaya: Some(wilaya),
            residence_id,
        });
        Ok(())
    }

    /// Looks up the residence of the most recent accommodation record.
    /// The Progres API expects the raw token (no `Bearer` prefix).
    async fn fetch_residence_id(&self, token: &str, uuid: &str) -> Result<Option<u64>> {
        let url = format!(
            "{}/api/infos/bac/{}/demandesHebregement",
            self.base_urls.progres_url(),
            uuid
        );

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

    /// Exports the current session, if logged in, so it can be stored and reused.
    pub fn session(&self) -> Option<WebetuSession> {
        self.user_information.as_ref().map(|info| WebetuSession {
            access_token: info.token.access_token.clone(),
            expires_at: info.token.expires_at,
            user_id: info.user_id,
            uuid: info.uuid.clone(),
            individual_id: info.individual_id,
            etablissement_id: info.etablissement_id,
            dia_id: info.dia_id,
            wilaya: info.wilaya,
            residence_id: info.residence_id,
        })
    }

    /// Restores a session previously exported with [`WebetuClient::session`],
    /// skipping the login. Check [`WebetuSession::is_expired`] first.
    pub fn restore_session(&mut self, session: WebetuSession) {
        self.user_information = Some(WebetuUserInformation {
            token: WebetuToken {
                access_token: session.access_token,
                expires_at: session.expires_at,
            },
            user_id: session.user_id,
            uuid: session.uuid,
            individual_id: session.individual_id,
            etablissement_id: session.etablissement_id,
            dia_id: session.dia_id,
            wilaya: session.wilaya,
            residence_id: session.residence_id,
        });
    }

    pub fn food_services(&self) -> WebetuFoodServices<'_> {
        WebetuFoodServices::new(self)
    }

    async fn get_wilaya(&self, token: &String, dia_id: u32) -> Result<u8> {
        let wilaya_url = format!(
            "{}/api/infos/wilayaInscription/{}",
            self.base_urls.progres_url(),
            dia_id
        );

        Ok(self
            .client
            .get(wilaya_url)
            .header(AUTHORIZATION, token)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?
            .replace("\"", "")
            .parse()
            .unwrap())
    }

    async fn login_to_gs_api(
        &self,
        token: &str,
        residence_id: u64,
        wilaya: u8,
        uuid: &str,
    ) -> Result<()> {
        let body = serde_json::json!({
            "uuid": uuid,
            "wilaya": &wilaya.to_string(),
            "residence": &residence_id.to_string(),
            "token": token
        });
        let resp = onou_sign!(
            self.client
                .post("https://gs-api.onou.dz/api/loginpwebetu")
                .header(AUTHORIZATION, token),
            json = body
        )
        .unwrap()
        .send()
        .await?;

        if resp.status().is_success() {
            Ok(())
        } else {
            Err(WebetuError::LoginFailed(resp.status()))
        }
    }
}
