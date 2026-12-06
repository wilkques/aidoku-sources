#![expect(clippy::unwrap_used)]

use super::*;
use aidoku::{Home, PageContent};
use aidoku_test::aidoku_test;

#[aidoku_test]
fn test_listing_latest() {
    let result = Mh160::new()
        .get_manga_list(
            Listing {
                id: "latest".to_string(),
                ..Default::default()
            },
            2,
        )
        .unwrap();

    assert!(result.entries.len() >= 10);
    assert!(result.has_next_page);
    assert!(!result.entries[0].title.is_empty());
}

#[aidoku_test]
fn test_filter_category_last_page() {
    let filters = vec![FilterValue::Select {
        id: "题材".to_string(),
        value: "rexue".to_string(),
    }];

    let result = Mh160::new()
        .get_search_manga_list(None, 50, filters)
        .unwrap();

    assert!(!result.entries.is_empty());
    assert!(!result.has_next_page);
}

#[aidoku_test]
fn test_search() {
    let result = Mh160::new()
        .get_search_manga_list(Some("斗破".to_string()), 1, Vec::new())
        .unwrap();

    assert!(result.entries.iter().any(|m| m.title.contains("斗破")));
    assert!(result.entries[0].cover.is_some());
}

#[aidoku_test]
fn test_manga_update_and_pages() {
    let source = Mh160::new();

    let manga = Manga {
        key: "28561".to_string(),
        ..Default::default()
    };

    let manga = source.get_manga_update(manga, true, true).unwrap();

    assert_eq!(manga.title, "致不灭的你");
    assert!(manga.authors.is_some());
    assert!(manga.cover.is_some());

    let chapters = manga.chapters.clone().unwrap();
    assert!(chapters.len() > 20);

    let first = chapters.last().unwrap().clone();
    assert_eq!(first.key, "498744");

    let pages = source.get_page_list(manga, first).unwrap();
    assert!(pages.len() > 5);

    assert!(matches!(pages[0].content, PageContent::Url(..)));
}

#[aidoku_test]
fn test_home() {
    let layout = Mh160::new().get_home().unwrap();

    assert!(layout.components.len() >= 4);
    assert!(layout.components.iter().all(|c| c.title.is_some()));
}
