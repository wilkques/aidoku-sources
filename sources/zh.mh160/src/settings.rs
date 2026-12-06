use aidoku::{
    alloc::string::String,
    imports::defaults::{DefaultValue, defaults_get, defaults_set},
};

const BASE_URL_KEY: &str = "url";
const USER_AGENT_KEY: &str = "userAgent";

const DEFAULT_BASE_URL: &str = "https://www.mh160ba.com";
const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36";

fn get_or_init(key: &str, default: &str) -> String {
    let value = defaults_get::<String>(key).unwrap_or_default();

    if value.is_empty() {
        defaults_set(key, DefaultValue::String(String::from(default)));

        return String::from(default);
    }

    value
}

pub fn get_base_url() -> String {
    get_or_init(BASE_URL_KEY, DEFAULT_BASE_URL)
        .trim_end_matches('/')
        .into()
}

/// 手機版網域（搜尋頁只有手機版可用）：`www.` 換成 `m.`。
pub fn get_mobile_url() -> String {
    get_base_url().replacen("://www.", "://m.", 1)
}

pub fn get_user_agent() -> String {
    get_or_init(USER_AGENT_KEY, DEFAULT_USER_AGENT)
}
