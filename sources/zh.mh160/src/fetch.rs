use aidoku::{
    Result,
    alloc::String,
    imports::net::{HttpMethod, Request},
};

use crate::settings;

pub struct Fetch;

impl Fetch {
    pub fn get(url: String) -> Result<Request> {
        let user_agent = settings::get_user_agent();

        Ok(Request::new(url, HttpMethod::Get)?.header("User-Agent", &user_agent))
    }
}
