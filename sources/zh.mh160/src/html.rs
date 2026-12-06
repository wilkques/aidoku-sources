use aidoku::{
    Chapter, Manga, MangaPageResult, MangaStatus, Page, PageContent, Result, Viewer,
    alloc::{String, Vec, string::ToString as _, vec},
    helpers::uri::encode_uri_component,
    imports::html::{Document, Element},
    prelude::*,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};

use crate::url::Url;

const PATH_SEPARATOR: &str = "$qingtiandy$";
/// 章節 id 小於等於此值的舊章節用舊圖床；其餘依 id 取模選圖床（與站上 show.js 一致）
const LEGACY_THRESHOLD: u64 = 542_724;
const LEGACY_IMAGE_HOST: &str = "https://mhpic6.tgmhfc.uk";
const IMAGE_HOSTS: [&str; 5] = [
    "https://mhpic5er.tgmhfc.uk",
    "https://mhpic789-5.tgmhfc.uk",
    "https://mhpic7fr.tgmhfc.uk",
    "https://mhpicwt.tgmhfc.uk",
    "https://mhpicwx.tgmhfc.uk",
];

/// `/kanmanhua/28561/` 或 `/kanmanhua/28561/498744.html` → 取出指定位置的 id
fn path_id(href: &str, index_from_end: usize) -> String {
    href.trim_end_matches('/')
        .trim_end_matches(".html")
        .rsplit('/')
        .nth(index_from_end)
        .unwrap_or_default()
        .to_string()
}

fn text_of(element: &Element) -> String {
    element.text().unwrap_or_default().trim().to_string()
}

/// 取出 `marker"` 與下一個 `"` 之間的內容
fn js_string<'a>(html: &'a str, marker: &str) -> Option<&'a str> {
    let start = html.find(marker)? + marker.len();
    let rest = &html[start..];

    Some(&rest[..rest.find('"')?])
}

fn manga(key: String, title: String, cover: Option<String>) -> Manga {
    Manga {
        url: Some(Url::Book { id: key.clone() }.to_string()),
        key,
        title,
        cover,
        viewer: Viewer::RightToLeft,
        ..Default::default()
    }
}

pub trait GenManga {
    fn list(&self) -> Result<MangaPageResult>;
    fn search(&self) -> Result<MangaPageResult>;
    /// 手機版首頁各區塊：(標題, 作品)
    fn home(&self) -> Vec<(String, Vec<Manga>)>;
    /// 手機版人氣榜（`.itemBox`）
    fn rank(&self) -> Vec<Manga>;
    fn detail(&self, manga: &mut Manga) -> Result<()>;
    fn chapters(&self) -> Result<Vec<Chapter>>;
}

impl GenManga for Document {
    /// 桌面版分類列表（有分頁）
    fn list(&self) -> Result<MangaPageResult> {
        let mut entries: Vec<Manga> = Vec::new();

        for item in self
            .select(".mh-lbox-l li")
            .ok_or_else(|| error!("No manga items found"))?
        {
            let Some(link) = item.select_first(".mh-works-title h4 a") else {
                continue;
            };

            let key = path_id(&link.attr("href").unwrap_or_default(), 0);

            if key.is_empty() {
                continue;
            }

            let cover = item
                .select_first(".mh-nlook-w img")
                .and_then(|img| img.attr("src"));

            entries.push(manga(key, text_of(&link), cover));
        }

        let has_next_page = self
            .select(".NewPages a")
            .map(|links| links.into_iter().any(|a| text_of(&a) == "下一页"))
            .unwrap_or(false);

        Ok(MangaPageResult {
            entries,
            has_next_page,
        })
    }

    /// 手機版搜尋結果（站上的分頁 ajax 已失效，只有第一頁）
    fn home(&self) -> Vec<(String, Vec<Manga>)> {
        let mut sections: Vec<(String, Vec<Manga>)> = Vec::new();

        let Some(blocks) = self.select(".manList") else {
            return sections;
        };

        for block in blocks {
            let title = block
                .select_first(".titleBar .title")
                .map(|t| text_of(&t))
                .unwrap_or_default();

            let mut mangas: Vec<Manga> = Vec::new();

            if let Some(items) = block.select("li.am-thumbnail") {
                for item in items {
                    let Some(link) = item.select_first("a") else {
                        continue;
                    };

                    let key = path_id(&link.attr("href").unwrap_or_default(), 0);

                    if key.is_empty() {
                        continue;
                    }

                    let name = link
                        .attr("title")
                        .filter(|t| !t.is_empty())
                        .or_else(|| item.select_first("p a").map(|a| text_of(&a)))
                        .unwrap_or_default();

                    let cover = item.select_first("img").and_then(|img| img.attr("src"));

                    mangas.push(manga(key, name, cover));
                }
            }

            if !title.is_empty() && !mangas.is_empty() {
                sections.push((title, mangas));
            }
        }

        sections
    }

    fn rank(&self) -> Vec<Manga> {
        let mut mangas: Vec<Manga> = Vec::new();

        if let Some(items) = self.select(".itemBox") {
            for item in items {
                let Some(link) = item.select_first(".itemTxt a.title") else {
                    continue;
                };

                let key = path_id(&link.attr("href").unwrap_or_default(), 0);

                if key.is_empty() {
                    continue;
                }

                let cover = item
                    .select_first(".itemImg img")
                    .and_then(|img| img.attr("src"));

                mangas.push(manga(key, text_of(&link), cover));
            }
        }

        mangas
    }

    fn search(&self) -> Result<MangaPageResult> {
        let mut entries: Vec<Manga> = Vec::new();

        if let Some(items) = self.select("#listbody li") {
            for item in items {
                let Some(link) = item.select_first("a.ImgA") else {
                    continue;
                };

                let key = path_id(&link.attr("href").unwrap_or_default(), 0);

                if key.is_empty() {
                    continue;
                }

                let title = item
                    .select_first("a.txtA")
                    .map(|a| text_of(&a))
                    .unwrap_or_default();

                let cover = link.select_first("img").and_then(|img| img.attr("src"));

                entries.push(manga(key, title, cover));
            }
        }

        Ok(MangaPageResult {
            entries,
            has_next_page: false,
        })
    }

    fn detail(&self, manga: &mut Manga) -> Result<()> {
        if let Some(title) = self.select_first(".mh-date-info-name h4 a") {
            manga.title = text_of(&title);
        }

        if let Some(cover) = self
            .select_first(".mh-date-bgpic img")
            .and_then(|img| img.attr("src"))
        {
            manga.cover = Some(cover);
        }

        manga.authors = self
            .select_first(".works-info-tc .one em")
            .map(|em| text_of(&em))
            .filter(|a| !a.is_empty())
            .map(|a| vec![a]);

        // 「状态： <em>连载中</em>」所在的 span
        let status = self
            .select(".works-info-tc span")
            .and_then(|spans| {
                spans
                    .into_iter()
                    .find(|span| text_of(span).starts_with("状态"))
            })
            .and_then(|span| span.select_first("em"))
            .map(|em| text_of(&em))
            .unwrap_or_default();

        manga.status = match status.as_str() {
            "连载中" => MangaStatus::Ongoing,
            "已完结" | "完结" => MangaStatus::Completed,
            _ => MangaStatus::Unknown,
        };

        manga.viewer = Viewer::RightToLeft;

        Ok(())
    }

    fn chapters(&self) -> Result<Vec<Chapter>> {
        let links = self
            .select("[id^=mh-chapter-list-ol] li a")
            .ok_or_else(|| error!("No chapter items found"))?;

        // 頁面本來就是新→舊
        let links: Vec<Element> = links.into_iter().collect();
        let total = links.len();
        let mut chapters: Vec<Chapter> = Vec::new();

        for (index, link) in links.into_iter().enumerate() {
            let href = link.attr("href").unwrap_or_default();
            let key = path_id(&href, 0);

            if key.is_empty() {
                continue;
            }

            let title = link
                .select_first("p")
                .map(|p| text_of(&p))
                .unwrap_or_else(|| text_of(&link));

            chapters.push(Chapter {
                key,
                title: Some(title),
                chapter_number: Some((total - index) as f32),
                ..Default::default()
            });
        }

        Ok(chapters)
    }
}

/// 章節頁內嵌 base64 的圖片路徑清單（以 `$qingtiandy$` 分隔）
pub fn pages(html: &str) -> Result<Vec<Page>> {
    let encoded = js_string(html, "qTcms_S_m_murl_e=\"")
        .ok_or_else(|| error!("找不到圖片列表，頁面結構可能已更改"))?;

    // 站上的 base64 可能少了結尾 `=`
    let mut padded = String::from(encoded);

    while padded.len() % 4 != 0 {
        padded.push('=');
    }

    let bytes = STANDARD
        .decode(padded)
        .map_err(|_| error!("圖片列表解碼失敗"))?;
    let decoded = String::from_utf8(bytes).map_err(|_| error!("圖片列表不是有效的 UTF-8"))?;

    if decoded.contains("+http://") || decoded.contains("+https://") {
        bail!("該章節已下架");
    }

    let chapter_id: u64 = js_string(html, "qTcms_S_p_id=\"")
        .and_then(|id| id.parse().ok())
        .unwrap_or(0);

    let host = if chapter_id > LEGACY_THRESHOLD {
        IMAGE_HOSTS[(chapter_id % IMAGE_HOSTS.len() as u64) as usize]
    } else {
        LEGACY_IMAGE_HOST
    };

    let mut pages: Vec<Page> = Vec::new();

    for path in decoded.split(PATH_SEPARATOR) {
        let path = path.trim();

        if path.is_empty() {
            continue;
        }

        let url = if path.starts_with("http") {
            path.to_string()
        } else if path.starts_with('/') {
            let encoded_path = path
                .split('/')
                .map(encode_uri_component)
                .collect::<Vec<String>>()
                .join("/");

            format!("{}{}", host, encoded_path)
        } else {
            continue;
        };

        pages.push(Page {
            content: PageContent::url(url),
            ..Default::default()
        });
    }

    if pages.is_empty() {
        bail!("該章節沒有圖片");
    }

    Ok(pages)
}
