use serde::Deserialize;

/// One entry of `GET {progres}/infos/bac/{uuid}/dias`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Dia {
    pub id_annee_academique: u32,
    pub id_dou: u64,
    pub id_residance: u64, // (sic) spelled this way by the API
}
