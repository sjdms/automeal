use serde::Deserialize;

/// Laravel-style paginated envelope used by the ONOU API.
#[derive(Debug, Deserialize)]
pub(crate) struct Paginated<T> {
    pub data: Vec<T>,
    pub meta: PageMeta,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PageMeta {
    pub current_page: u32,
    pub last_page: u32,
}
