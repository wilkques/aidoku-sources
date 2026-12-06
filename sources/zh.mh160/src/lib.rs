#![cfg_attr(not(test), no_std)]
extern crate alloc;

mod fetch;
mod home;
mod html;
mod settings;
mod url;

use aidoku::{
    BaseUrlProvider, Chapter, DeepLinkHandler, DeepLinkResult, FilterValue, ImageRequestProvider,
    Listing, ListingProvider, Manga, MangaPageResult, Page, PageContext, Result, Source,
    alloc::{String, Vec, string::ToString as _},
    imports::net::Request,
    prelude::*,
};

use crate::fetch::Fetch;
use crate::html::GenManga;
use crate::url::Url;

struct Mh160;

impl Mh160 {
    fn fetch_list(url: Url) -> Result<MangaPageResult> {
        let document = Fetch::get(url.to_string())?.html()?;

        match url {
            Url::Search { .. } => document.search(),
            _ => document.list(),
        }
    }
}

impl Source for Mh160 {
    fn new() -> Self {
        Self
    }

    fn get_search_manga_list(
        &self,
        query: Option<String>,
        page: i32,
        filters: Vec<FilterValue>,
    ) -> Result<MangaPageResult> {
        // 搜尋只有第一頁
        if query.as_deref().is_some_and(|q| !q.trim().is_empty()) && page > 1 {
            return Ok(MangaPageResult::default());
        }

        Self::fetch_list(Url::filters(query.as_deref(), page, &filters))
    }

    fn get_manga_update(
        &self,
        mut manga: Manga,
        needs_details: bool,
        needs_chapters: bool,
    ) -> Result<Manga> {
        let url = Url::Book {
            id: manga.key.clone(),
        }
        .to_string();

        let document = Fetch::get(url)?.html()?;

        if needs_details {
            document.detail(&mut manga)?;
        }

        if needs_chapters {
            manga.chapters = Some(document.chapters()?);
        }

        Ok(manga)
    }

    fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
        let url = Url::Chapter {
            book: manga.key,
            id: chapter.key,
        }
        .to_string();

        let body = Fetch::get(url)?.string()?;

        html::pages(&body)
    }
}

impl ListingProvider for Mh160 {
    fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
        let slug = match listing.id.as_str() {
            "latest" => "all",
            "hot" => "allhit",
            _ => bail!("Invalid listing"),
        };

        Self::fetch_list(Url::list(slug, page))
    }
}

impl DeepLinkHandler for Mh160 {
    fn handle_deep_link(&self, url: String) -> Result<Option<DeepLinkResult>> {
        let Some(rest) = url.split("/kanmanhua/").nth(1) else {
            return Ok(None);
        };

        let mut parts = rest.split('/').filter(|p| !p.is_empty());

        let Some(book) = parts.next().filter(|b| b.chars().all(|c| c.is_ascii_digit())) else {
            return Ok(None);
        };

        let key = book.to_string();

        Ok(match parts.next() {
            Some(chapter) => Some(DeepLinkResult::Chapter {
                manga_key: key,
                key: chapter.trim_end_matches(".html").to_string(),
            }),
            None => Some(DeepLinkResult::Manga { key }),
        })
    }
}

impl BaseUrlProvider for Mh160 {
    fn get_base_url(&self) -> Result<String> {
        Ok(settings::get_base_url())
    }
}

// 圖床要求 Referer，否則 404
impl ImageRequestProvider for Mh160 {
    fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
        let referer = format!("{}/", settings::get_base_url());

        Ok(Fetch::get(url)?.header("Referer", &referer))
    }
}

register_source!(
    Mh160,
    Home,
    ListingProvider,
    DeepLinkHandler,
    BaseUrlProvider,
    ImageRequestProvider
);

#[cfg(test)]
mod test;
