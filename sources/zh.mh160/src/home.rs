use aidoku::{
    Home, HomeComponent, HomeComponentValue, HomeLayout, HomePartialResult, Listing, ListingKind,
    Manga, Result,
    alloc::{String, Vec, string::ToString as _, vec},
    imports::std::send_partial_result,
};

use crate::{Mh160, fetch::Fetch, html::GenManga, url::Url};

fn listing(id: &str, name: &str) -> Listing {
    Listing {
        id: id.to_string(),
        name: name.to_string(),
        kind: ListingKind::Default,
    }
}

fn entries(mangas: Vec<Manga>) -> Vec<aidoku::Link> {
    mangas.into_iter().map(|manga| manga.into()).collect()
}

impl Home for Mh160 {
    fn get_home(&self) -> Result<HomeLayout> {
        send_partial_result(&HomePartialResult::Layout(HomeLayout {
            components: vec![
                HomeComponent {
                    title: Some("推薦漫畫".to_string()),
                    subtitle: None,
                    value: HomeComponentValue::empty_big_scroller(),
                },
                HomeComponent {
                    title: Some("人氣榜".to_string()),
                    subtitle: None,
                    value: HomeComponentValue::empty_manga_list(),
                },
                HomeComponent {
                    title: Some("最新更新".to_string()),
                    subtitle: None,
                    value: HomeComponentValue::empty_scroller(),
                },
            ],
        }));

        let sections = Fetch::get(Url::Home.to_string())?.html()?.home();

        // 人氣榜是另一頁；抓不到就略過，不影響首頁其他區塊
        let rank = Fetch::get(Url::Hot.to_string())
            .and_then(|request| Ok(request.html()?))
            .map(|document| document.rank())
            .unwrap_or_default();

        let mut components: Vec<HomeComponent> = Vec::new();

        for (index, (site_title, mangas)) in sections.into_iter().enumerate() {
            let title: String = match site_title.as_str() {
                "推荐漫画" => "推薦漫畫".to_string(),
                "日韩漫画" => "日韓漫畫".to_string(),
                "港台漫画" => "港台漫畫".to_string(),
                "欧美漫画" => "歐美漫畫".to_string(),
                "内地漫画" => "內地漫畫".to_string(),
                other => other.to_string(),
            };

            let value = match index {
                // 第一個區塊是推薦，做成大型輪播
                0 => HomeComponentValue::BigScroller {
                    entries: mangas,
                    auto_scroll_interval: Some(8.0),
                },
                _ => HomeComponentValue::Scroller {
                    entries: entries(mangas),
                    listing: (title == "最新更新").then(|| listing("latest", "最近更新")),
                },
            };

            components.push(HomeComponent {
                title: Some(title),
                subtitle: None,
                value,
            });

            // 人氣榜接在推薦之後
            if index == 0 && !rank.is_empty() {
                components.push(HomeComponent {
                    title: Some("人氣榜".to_string()),
                    subtitle: None,
                    value: HomeComponentValue::MangaList {
                        ranking: true,
                        page_size: Some(3),
                        entries: entries(rank.iter().take(30).cloned().collect()),
                        listing: Some(listing("hot", "熱門人氣")),
                    },
                });
            }
        }

        Ok(HomeLayout { components })
    }
}
