use aidoku::{
    Manga, MangaPageResult, Result,
    alloc::{String, Vec, string::ToString as _},
    imports::{
        html::{Document, Html},
        js::WebView,
        net::Request,
        std::sleep,
    },
    prelude::*,
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use serde::Deserialize;

use crate::{html::GenManga, settings};

pub struct Fetch;

impl Fetch {
    pub fn html(url: String) -> Result<Document> {
        Web::open(&url)?.document(&url)
    }

    /// 抓一頁列表（含封面），見 `Web::inline_covers`
    pub fn list(url: String) -> Result<MangaPageResult> {
        let web = Web::open(&url)?;
        let mut result = web.document(&url)?.list()?;

        web.inline_covers(&mut result.entries);

        Ok(result)
    }
}

// 全站都在 Cloudflare 的 interactive 挑戰後面，`Request::send()` 一律被擋。設定頁的「Cloudflare 驗證」
// 按鈕開的 WebView 跟這裡的 `WebView::new()` 共用同一個 per-source cookie store，使用者在那裡通過
// 驗證後，cf_clearance 就會存進來源自己的 store。
//
// 頁面要讓 WebView **直接開啟網址**再讀 DOM，不能用 XHR：miwumh.com 實機上即使 cf_clearance 有效、
// 也先開過首頁，XHR 仍然回 403 challenge，開網頁則正常通過（RESEARCH.md 2.9）。
//
// 不要設定任何 header（尤其 User-Agent）：clearance 綁 UA，必須跟登入視窗的 WKWebView 預設值一致。
pub struct Web {
    webview: WebView,
}

// `inline_covers` 每張封面的結果：成功是 {d: data 網址}，失敗是 {e: 原因}
#[derive(Deserialize)]
struct CoverResult {
    d: Option<String>,
    e: Option<String>,
}

// `images()` 每張圖的結果：成功是 {t: content-type, d: base64}，失敗是 {e: 原因}
#[derive(Deserialize)]
struct ImageResult {
    t: Option<String>,
    d: Option<String>,
    e: Option<String>,
}

impl ImageResult {
    fn into_result(self) -> core::result::Result<(String, String), String> {
        match (self.t, self.d) {
            (Some(content_type), Some(data)) => Ok((content_type, data)),
            _ => Err(self.e.unwrap_or_else(|| "unknown".to_string())),
        }
    }
}

impl Web {
    /// 開啟一個網頁。每頁用新的 WebView：host 的載入完成訊號是累加的 semaphore，沿用同一個時，
    /// 前一頁多送的訊號會讓下一次等待提早放行、讀到舊內容。
    ///
    /// 限制：host 只在載入成功時放行等待，斷網之類的載入失敗會一直卡住。
    fn open(url: &str) -> Result<Self> {
        let webview = WebView::new();

        webview.load_blocking(Request::get(url)?)?;

        let web = Self { webview };

        if web.is_challenge()? {
            // CF 的腳本在 load 之後才開始跑，不需要點擊的挑戰會自己通過並重新載入頁面。
            // 只多等一次、不重新請求
            sleep(5);

            if web.is_challenge()? {
                // 診斷（RESEARCH.md 2.9）：分辨是哪一種挑戰、頁面上是不是其實已經有內容
                let report = web.webview.eval(
                    "'挑戰類型 '+((window._cf_chl_opt||{}).cType||'不明')+'，標題「'+document.title.slice(0,30)\
                     +'」，章節圖 '+document.querySelectorAll('img[id^=image-]').length+' 張，路徑 '+location.pathname",
                )?;

                aidoku::println!("[miwu] CF challenge {}: {}", url, report);

                bail!(
                    "站方 Cloudflare 驗證已失效。請到 瀏覽 → 迷霧漫畫 → 齒輪 →「Cloudflare 驗證（{}）」完成驗證後再試\n\n【診斷】{}",
                    settings::cf_host(&settings::get_base_url()),
                    report
                );
            }
        }

        Ok(web)
    }

    // 驗證頁一定有 `_cf_chl_opt`。開網頁拿不到狀態碼，只能看內容
    fn is_challenge(&self) -> Result<bool> {
        Ok(self.webview.eval("window._cf_chl_opt?'1':''")? == "1")
    }

    fn document(&self, url: &str) -> Result<Document> {
        let html = self.webview.eval("document.documentElement.outerHTML")?;

        Ok(Html::parse_with_url(html, url)?)
    }

    // 封面跟網站在同一個 CF zone（`/wp-content/uploads/`），app 用 URLSession 下載一定被擋，XHR 也被擋，
    // 而且封面載入失敗時 app 不會回頭呼叫來源（Aidoku `MangaGridCell` 只走 `CoverRecovery`）。
    // 列表頁自己的 `<img>` 是一般圖片請求、而且同源，畫到 canvas 再轉成 `data:` 網址直接交給 app。
    // 抓不到的保留原網址，不讓列表壞掉。
    fn inline_covers(&self, mangas: &mut [Manga]) {
        let targets: Vec<(usize, String)> = mangas
            .iter()
            .enumerate()
            .filter_map(|(index, manga)| {
                manga
                    .cover
                    .as_ref()
                    .filter(|cover| cover.starts_with("http"))
                    .map(|cover| (index, cover.clone()))
            })
            .collect();

        if targets.is_empty() {
            return;
        }

        let urls: Vec<String> = targets.iter().map(|(_, url)| url.clone()).collect();

        let covers = match self.covers(&urls) {
            Ok(covers) => covers,
            Err(error) => {
                aidoku::println!("[miwu] cover fetch failed: {:?}", error);
                return;
            }
        };

        let total = covers.len();
        let mut inlined = 0;
        let mut first_error = None;

        for ((index, _), cover) in targets.into_iter().zip(covers) {
            match cover.d {
                Some(data_url) => {
                    mangas[index].cover = Some(data_url);
                    inlined += 1;
                }
                None => first_error = first_error.or(cover.e),
            }
        }

        // 封面失敗是靜默的（保留原網址、不讓列表壞掉），所以把結果留在 log 才查得到原因
        if inlined < total {
            aidoku::println!(
                "[miwu] covers inlined {}/{}, first error: {}",
                inlined,
                total,
                first_error.unwrap_or_default()
            );
        }
    }

    fn covers(&self, urls: &[String]) -> Result<Vec<CoverResult>> {
        // 網址用 JSON 字串字面值嵌進 JS，有引號之類的字元也不會壞掉
        let urls_literal = serde_json::to_string(urls).map_err(|_| error!("Invalid url"))?;

        // 優先沿用頁面上的 `<img>`（開頁完成時通常已經載好），頁面上沒有的才另外載
        let prepare = format!(
            "(function(){{window.__covers={}.map(function(u){{\
             var f=Array.prototype.find.call(document.images,function(i){{return i.src===u;}});\
             if(f){{f.loading='eager';return f;}}var n=new Image();n.src=u;return n;}});\
             return window.__covers.every(function(i){{return i.complete;}})?'1':'';}})()",
            urls_literal
        );

        if self.webview.eval(&prepare)? != "1" {
            // 只等一次、不輪詢
            sleep(2);
        }

        let raw = self.webview.eval(
            "(function(){return JSON.stringify(window.__covers.map(function(i){try{\
             if(!i.complete||!i.naturalWidth)return {e:'not loaded'};\
             var c=document.createElement('canvas');c.width=i.naturalWidth;c.height=i.naturalHeight;\
             c.getContext('2d').drawImage(i,0,0);return {d:c.toDataURL('image/jpeg',0.85)};\
             }catch(e){return {e:String(e)};}}));})()",
        )?;

        serde_json::from_str(&raw).map_err(|_| error!("WebView 封面讀取失敗：{}", truncate(&raw, 200)))
    }

    /// 抓單張圖的原始位元組（給章節圖片的 `PageImageProcessor` 用）。
    /// 空白文件的網址設成目前的網域（`load_html` 不發網路請求），XHR 才帶得到正確的來源網站。
    pub fn image(url: &str) -> Result<Vec<u8>> {
        let webview = WebView::new();
        let base_url = format!("{}/", settings::get_base_url());

        webview.load_html_blocking("<!DOCTYPE html><html><body></body></html>", Some(&base_url))?;

        let image = Self { webview }
            .images(&[url.to_string()])?
            .into_iter()
            .next()
            .ok_or_else(|| error!("No image result"))?;

        let (_, data) = image.into_result().map_err(|reason| {
            error!(
                "圖片下載失敗（{}）。若持續發生，請到 瀏覽 → 迷霧漫畫 → 齒輪 →「Cloudflare 驗證（{}）」重新驗證",
                reason,
                settings::cf_host(&settings::get_base_url())
            )
        })?;

        BASE64_STANDARD
            .decode(data)
            .map_err(|_| error!("圖片資料解碼失敗"))
    }

    // 依序抓多張圖（同一次 eval 內跑完）。eval 只能回傳字串，所以在 JS 端把位元組轉成 base64
    // 再帶回來；失敗的那張帶回原因（HTTP 狀態碼／例外訊息）。
    //
    // 用同步 XHR 而不是 `eval_async` + `fetch`：這版 Aidoku 的 WebView `eval_async` 拿不到結果
    // （`WebViewHandler.evaluateAsyncJavaScript` 包出來的腳本本身回傳 Promise，WKWebView 的
    // `evaluateJavaScript` 立刻報「不支援的結果型別」，continuation 先以錯誤結束 → MissingResult）。
    // 同步 XHR 不能設 responseType，所以用 `x-user-defined` 字元集讓 responseText 的每個字元
    // 低 8 位元就是原始位元組。
    fn images(&self, urls: &[String]) -> Result<Vec<ImageResult>> {
        let urls_literal = serde_json::to_string(urls).map_err(|_| error!("Invalid url"))?;

        let js = format!(
            "(function(){{return JSON.stringify({}.map(function(u){{try{{var x=new XMLHttpRequest();\
             x.open('GET',u,false);x.overrideMimeType('text/plain; charset=x-user-defined');x.send();\
             if(x.status!==200)return {{e:'HTTP '+x.status+' cf-mitigated='+x.getResponseHeader('cf-mitigated')}};\
             var r=x.responseText,c=[],s='';for(var i=0;i<r.length;i++){{c.push(r.charCodeAt(i)&255);\
             if(c.length===32768){{s+=String.fromCharCode.apply(null,c);c=[];}}}}\
             s+=String.fromCharCode.apply(null,c);\
             return {{t:(x.getResponseHeader('content-type')||'image/jpeg').split(';')[0],d:btoa(s)}};\
             }}catch(e){{return {{e:String(e)}};}}}}));}})()",
            urls_literal
        );

        let raw = self.webview.eval(&js)?;

        serde_json::from_str(&raw).map_err(|_| error!("WebView 圖片請求失敗：{}", truncate(&raw, 200)))
    }
}

fn truncate(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((index, _)) => format!("{}…", &text[..index]),
        None => text.to_string(),
    }
}
