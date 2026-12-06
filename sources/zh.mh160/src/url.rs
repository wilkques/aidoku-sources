use aidoku::{
    FilterValue,
    alloc::{String, string::ToString as _},
    helpers::uri::encode_uri_component,
    prelude::*,
};

use crate::settings;

/// 這個站的分類（進度／題材／地區…）都是單一路徑 `/kanmanhua/<slug>/`，
/// 無法組合，所以多個篩選同時選時只取第一個非「全部」的。
const GROUP_FILTERS: [&str; 8] = [
    "进度", "题材", "地区", "版本", "读者", "特殊", "颜色", "品质",
];

pub enum Url {
    /// 分類列表：`/kanmanhua/<slug>/` 或 `/kanmanhua/<slug>/<page>.html`
    List { slug: String, page: i32 },
    /// 搜尋（手機版，無分頁）
    Search { query: String },
    Book { id: String },
    /// 手機版首頁
    Home,
    /// 手機版人氣榜（前 50 名）
    Hot,
    Chapter { book: String, id: String },
}

impl Url {
    pub fn to_string(&self) -> String {
        match self {
            Self::List { slug, page } => {
                let base = settings::get_base_url();

                if *page <= 1 {
                    format!("{}/kanmanhua/{}/", base, slug)
                } else {
                    format!("{}/kanmanhua/{}/{}.html", base, slug, page)
                }
            }
            Self::Search { query } => format!(
                "{}/statics/search.aspx?key={}",
                settings::get_mobile_url(),
                encode_uri_component(query)
            ),
            Self::Book { id } => format!("{}/kanmanhua/{}/", settings::get_base_url(), id),
            Self::Home => format!("{}/", settings::get_mobile_url()),
            Self::Hot => format!("{}/kanmanhua/zaixian_hit.html", settings::get_mobile_url()),
            Self::Chapter { book, id } => {
                format!("{}/kanmanhua/{}/{}.html", settings::get_base_url(), book, id)
            }
        }
    }

    pub fn list(slug: &str, page: i32) -> Self {
        Self::List {
            slug: slug.to_string(),
            page,
        }
    }

    pub fn filters(query: Option<&str>, page: i32, filters: &[FilterValue]) -> Self {
        if let Some(q) = query.map(str::trim).filter(|q| !q.is_empty()) {
            return Self::Search {
                query: q.to_string(),
            };
        }

        let mut slug = "all";

        for filter in filters {
            match filter {
                FilterValue::Select { id, value }
                    if GROUP_FILTERS.contains(&id.as_str()) && value != "all" =>
                {
                    return Self::list(value, page);
                }
                // 排序只在沒選分類時有效（`allhit` 是熱門人氣）
                FilterValue::Sort { index: 1, .. } => slug = "allhit",
                _ => {}
            }
        }

        Self::list(slug, page)
    }
}
