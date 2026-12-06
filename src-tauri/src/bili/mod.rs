mod danmaku;
pub mod tools;
pub mod wbi;

use std::{
    collections::{BTreeMap, HashSet},
    io::Read,
    sync::Arc,
    time::{Duration, Instant},
};

use chrono::Utc;
use flate2::read::{DeflateDecoder, MultiGzDecoder, ZlibDecoder};
use reqwest::{
    header::{self, HeaderValue},
    Client, Response, StatusCode, Url,
};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::Mutex;

use crate::{
    config::{redact, ConfigService},
    error::AppError,
    library::blocking,
};
pub use danmaku::{DanmakuItem, DanmakuResult};

const DANMAKU_LIMIT: usize = 8 * 1024 * 1024;

pub fn validate_bvid(raw: &str) -> Result<String, AppError> {
    let bytes = raw.as_bytes();
    if bytes.len() == 12 && &bytes[..2] == b"BV" && bytes[2..].iter().all(u8::is_ascii_alphanumeric)
    {
        Ok(format!("BV{}", &raw[2..]))
    } else {
        Err(AppError::InvalidInput("无效的 BVID".into()))
    }
}

fn parse_pages(pages: &Value, session: Option<&str>) -> Vec<BiliVideoPage> {
    pages
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, entry)| {
            let cid = positive_number(&entry["cid"])?;
            let page = positive_number(&entry["page"])
                .and_then(|page| u32::try_from(page).ok())
                .or_else(|| u32::try_from(index + 1).ok())?;
            let part = nonblank_text(&entry["part"])
                .map_or_else(|| format!("P{page}"), |part| safe_text(part, session));
            Some(BiliVideoPage {
                cid,
                page,
                part,
                duration: entry["duration"].as_u64().unwrap_or_default(),
            })
        })
        .collect()
}

fn parse_collection(
    season: &Value,
    video_author: &str,
    video_cover: &str,
    session: Option<&str>,
) -> Option<BiliCollection> {
    let mut seen = HashSet::new();
    let episodes: Vec<_> = season
        .get("sections")?
        .as_array()?
        .iter()
        .filter_map(|section| section["episodes"].as_array())
        .flatten()
        .filter_map(|episode| {
            let bvid = validate_bvid(text(&episode["bvid"])).ok()?;
            let page = &episode["page"];
            let cid = positive_number(&episode["cid"]).or_else(|| positive_number(&page["cid"]))?;
            if !seen.insert((bvid.clone(), cid)) {
                return None;
            }
            let arc = &episode["arc"];
            let title = nonblank_text(&episode["title"]).unwrap_or_else(|| text(&arc["title"]));
            let author = nonblank_text(&arc["author"]["name"])
                .map_or_else(|| video_author.to_owned(), |name| safe_text(name, session));
            let cover = cover_url(text(&arc["pic"]), session);
            Some(BiliCollectionEpisode {
                bvid,
                cid,
                title: safe_text(title, session),
                author,
                duration: arc["duration"]
                    .as_u64()
                    .or_else(|| page["duration"].as_u64())
                    .unwrap_or_default(),
                cover: if cover.is_empty() {
                    video_cover.to_owned()
                } else {
                    cover
                },
            })
        })
        .collect();
    (!episodes.is_empty()).then(|| BiliCollection {
        id: season["id"].as_u64().unwrap_or_default(),
        title: safe_text(text(&season["title"]), session),
        episodes,
    })
}

fn positive_number(value: &Value) -> Option<u64> {
    value.as_u64().filter(|number| *number > 0)
}

fn nonblank_text(value: &Value) -> Option<&str> {
    value.as_str().filter(|value| !value.trim().is_empty())
}

fn decode_danmaku_body(raw: &[u8], encoding: Option<&str>) -> Result<String, AppError> {
    if raw.len() > DANMAKU_LIMIT {
        return Err(danmaku_too_large());
    }
    if encoding.is_some_and(|value| value.eq_ignore_ascii_case("gzip"))
        || raw.starts_with(&[0x1f, 0x8b])
    {
        return read_danmaku_xml(MultiGzDecoder::new(raw))?.ok_or_else(upstream);
    }
    if encoding.is_none_or(|value| value.eq_ignore_ascii_case("identity")) {
        if let Some(xml) = std::str::from_utf8(raw).ok().and_then(xml_prefix) {
            return Ok(xml.to_owned());
        }
    } else if !encoding.is_some_and(|value| value.eq_ignore_ascii_case("deflate")) {
        return Err(upstream());
    }
    if let Some(xml) = read_danmaku_xml(DeflateDecoder::new(raw))? {
        return Ok(xml);
    }
    read_danmaku_xml(ZlibDecoder::new(raw))?.ok_or_else(upstream)
}

fn danmaku_too_large() -> AppError {
    AppError::Internal("B站弹幕超过 8 MB 上限".into())
}

fn read_danmaku_xml(reader: impl Read) -> Result<Option<String>, AppError> {
    let mut decoded = Vec::new();
    let result = reader
        .take(DANMAKU_LIMIT as u64 + 1)
        .read_to_end(&mut decoded);
    if decoded.len() > DANMAKU_LIMIT {
        return Err(danmaku_too_large());
    }
    Ok(result
        .ok()
        .and_then(|_| String::from_utf8(decoded).ok())
        .and_then(|mut xml| {
            let start = xml.len() - xml_prefix(&xml)?.len();
            xml.drain(..start);
            Some(xml)
        }))
}

fn xml_prefix(value: &str) -> Option<&str> {
    let xml = value.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);
    xml.starts_with('<').then_some(xml)
}

fn mp4_streams(data: &Value, session: Option<&str>) -> Vec<Mp4VideoStream> {
    data["durl"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|video| {
            Some(Mp4VideoStream {
                url: media_url(text(&video["url"]), session)?,
                backup_urls: media_backups(video.get("backup_url"), session),
                size: video["size"].as_u64().unwrap_or_default(),
                mime_type: "video/mp4".into(),
            })
        })
        .collect()
}

fn media_backups(value: Option<&Value>, session: Option<&str>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|url| media_url(text(url), session))
        .collect()
}

pub type ProxiedAudioStream = ProxiedMediaStream;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BiliSearchResult {
    pub total: u64,
    pub videos: Vec<BiliSearchVideo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BiliSearchVideo {
    pub bvid: String,
    pub title: String,
    pub author: String,
    pub duration: u64,
    pub cover: String,
    pub play: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BiliVideoInfo {
    pub bvid: String,
    pub cid: u64,
    pub title: String,
    pub author: String,
    pub duration: u64,
    pub cover: String,
    pub pages: Vec<BiliVideoPage>,
    pub collection: Option<BiliCollection>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BiliVideoPage {
    pub cid: u64,
    pub page: u32,
    pub part: String,
    pub duration: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BiliCollectionEpisode {
    pub bvid: String,
    pub cid: u64,
    pub title: String,
    pub author: String,
    pub duration: u64,
    pub cover: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BiliCollection {
    pub id: u64,
    pub title: String,
    pub episodes: Vec<BiliCollectionEpisode>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashAudioStream {
    pub url: String,
    pub backup_urls: Vec<String>,
    pub bandwidth: u64,
    pub mime_type: String,
    pub codecs: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mp4VideoStream {
    pub url: String,
    pub backup_urls: Vec<String>,
    pub size: u64,
    pub mime_type: String,
}

pub struct ProxiedMediaStream {
    pub response: Response,
    pub mime_type: String,
}

pub struct BiliClient {
    http: Client,
    wire_http: Client,
    config: Arc<ConfigService>,
    api: Url,
    www: Url,
    comment: Url,
    cache: Mutex<Cache>,
}

#[derive(Default)]
struct Cache {
    keys: Option<(String, String, Instant)>,
    buvid: Option<String>,
}

impl BiliClient {
    pub fn new(config: Arc<ConfigService>) -> Result<Self, AppError> {
        Self::with_origins(
            config,
            "https://api.bilibili.com",
            "https://www.bilibili.com",
            "https://comment.bilibili.com",
        )
    }

    pub fn with_origins(
        config: Arc<ConfigService>,
        api: &str,
        www: &str,
        comment: &str,
    ) -> Result<Self, AppError> {
        let http = || {
            Client::builder().connect_timeout(Duration::from_secs(10)).read_timeout(Duration::from_secs(25))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        };
        Ok(Self {
            http: http().build().map_err(|_| upstream())?,
            wire_http: http()
                .no_gzip()
                .no_deflate()
                .build()
                .map_err(|_| upstream())?,
            config,
            api: http_url(api)?,
            www: http_url(www)?,
            comment: http_url(comment)?,
            cache: Mutex::default(),
        })
    }

    async fn session(&self) -> Result<Option<String>, AppError> {
        let config = self.config.clone();
        blocking(move || config.bili_session()).await
    }

    async fn api_data(
        &self,
        url: Url,
        session: Option<&str>,
        buvid: Option<&str>,
    ) -> Result<Value, AppError> {
        let mut request = self
            .wire_http
            .get(url)
            .header(header::ORIGIN, self.www.origin().ascii_serialization())
            .header(header::REFERER, self.www.as_str());
        let cookie = [("SESSDATA", session), ("buvid3", buvid)]
            .into_iter()
            .filter_map(|(name, value)| value.map(|value| format!("{name}={value}")))
            .collect::<Vec<_>>()
            .join("; ");
        if !cookie.is_empty() {
            let mut value = HeaderValue::from_str(&cookie)
                .map_err(|_| AppError::InvalidInput("B站凭据格式异常".into()))?;
            value.set_sensitive(true);
            request = request.header(header::COOKIE, value);
        }
        let response = request.send().await.map_err(|_| upstream())?;
        let body = read_limited(response, 8 * 1024 * 1024).await?;
        let envelope: Value = serde_json::from_slice(&body).map_err(|_| upstream())?;
        let anonymous_nav =
            envelope["code"].as_i64() == Some(-101) && envelope["data"]["wbi_img"].is_object();
        if envelope["code"].as_i64() != Some(0) && !anonymous_nav {
            return Err(upstream());
        }
        Ok(envelope["data"].clone())
    }

    async fn wbi_query(
        &self,
        params: BTreeMap<&str, String>,
        session: Option<&str>,
    ) -> Result<(String, Option<String>), AppError> {
        let mut cache = self.cache.lock().await;
        if cache
            .keys
            .as_ref()
            .is_none_or(|(_, _, at)| at.elapsed() >= Duration::from_secs(3600))
        {
            let nav = self
                .api_data(self.join(&self.api, "/x/web-interface/nav")?, session, None)
                .await?;
            fn key(value: &Value) -> Result<String, AppError> {
                let url = http_url(value.as_str().ok_or_else(upstream)?)?;
                let file = url.path().rsplit('/').next().ok_or_else(upstream)?;
                Ok(file.split('.').next().unwrap_or_default().into())
            }
            let keys = &nav["wbi_img"];
            cache.keys = Some((
                key(&keys["img_url"])?,
                key(&keys["sub_url"])?,
                Instant::now(),
            ));
        }
        if cache.buvid.is_none() {
            if let Ok(data) = self
                .api_data(
                    self.join(&self.api, "/x/frontend/finger/spi")?,
                    session,
                    None,
                )
                .await
            {
                cache.buvid = data["b_3"]
                    .as_str()
                    .filter(|value| valid_cookie(value))
                    .map(str::to_owned);
            }
        }
        let (image, sub, _) = cache.keys.as_ref().ok_or_else(upstream)?;
        Ok((
            wbi::sign(params, image, sub, Utc::now().timestamp())?,
            cache.buvid.clone(),
        ))
    }

    pub async fn search_videos(
        &self,
        keyword: &str,
        page: u32,
    ) -> Result<BiliSearchResult, AppError> {
        if keyword.trim().is_empty() || keyword.len() > 1024 {
            return Err(AppError::InvalidInput("无效的搜索关键词".into()));
        }
        let credential = self.session().await?;
        let session = cookie(&credential)?;
        let (query, buvid) = self
            .wbi_query(
                BTreeMap::from([
                    ("search_type", "video".into()),
                    ("keyword", keyword.into()),
                    ("page", page.max(1).to_string()),
                ]),
                session,
            )
            .await?;
        let mut url = self.join(&self.api, "/x/web-interface/wbi/search/type")?;
        url.set_query(Some(&query));
        let data = self.api_data(url, session, buvid.as_deref()).await?;
        let videos = data["result"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                Some(BiliSearchVideo {
                    bvid: validate_bvid(item["bvid"].as_str()?).ok()?,
                    title: safe_text(&strip_tags(text(&item["title"])), session),
                    author: safe_text(text(&item["author"]), session),
                    duration: duration(text(&item["duration"])),
                    cover: cover_url(text(&item["pic"]), session),
                    play: item["play"].as_u64().unwrap_or(0),
                })
            })
            .collect::<Vec<_>>();
        Ok(BiliSearchResult {
            total: data["numResults"].as_u64().unwrap_or(videos.len() as u64),
            videos,
        })
    }

    pub async fn get_video_info(&self, bvid: &str) -> Result<BiliVideoInfo, AppError> {
        let bvid = validate_bvid(bvid)?;
        let credential = self.session().await?;
        let session = cookie(&credential)?;
        let mut url = self.join(&self.api, "/x/web-interface/view")?;
        url.query_pairs_mut().append_pair("bvid", &bvid);
        let data = self.api_data(url, session, None).await?;
        let cid = positive_number(&data["cid"]).ok_or_else(upstream)?;
        let author = safe_text(text(&data["owner"]["name"]), session);
        let cover = cover_url(text(&data["pic"]), session);
        let collection = parse_collection(&data["ugc_season"], &author, &cover, session);
        Ok(BiliVideoInfo {
            bvid,
            cid,
            title: safe_text(text(&data["title"]), session),
            author,
            duration: data["duration"].as_u64().unwrap_or(0),
            cover,
            pages: parse_pages(&data["pages"], session),
            collection,
        })
    }

    pub async fn get_dash_audios(
        &self,
        bvid: &str,
        cid: u64,
    ) -> Result<Vec<DashAudioStream>, AppError> {
        let bvid = validate_bvid(bvid)?;
        if cid == 0 {
            return Err(AppError::InvalidInput("无效的 CID".into()));
        }
        let credential = self.session().await?;
        let session = cookie(&credential)?;
        let data = self
            .playurl(
                BTreeMap::from([
                    ("bvid", bvid),
                    ("cid", cid.to_string()),
                    ("fnval", "16".into()),
                    ("fnver", "0".into()),
                    ("fourk", "1".into()),
                ]),
                session,
            )
            .await?;
        let mut streams = data["dash"]["audio"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|audio| {
                let url = media_url(
                    text(audio.get("baseUrl").or_else(|| audio.get("base_url"))?),
                    session,
                )?;
                let backups = audio.get("backupUrl").or_else(|| audio.get("backup_url"));
                Some(DashAudioStream {
                    url,
                    bandwidth: audio["bandwidth"].as_u64().unwrap_or(0),
                    backup_urls: media_backups(backups, session),
                    mime_type: safe_text(
                        text(
                            audio
                                .get("mimeType")
                                .or_else(|| audio.get("mime_type"))
                                .unwrap_or(&Value::Null),
                        ),
                        session,
                    ),
                    codecs: safe_text(text(&audio["codecs"]), session),
                })
            })
            .collect::<Vec<_>>();
        streams.sort_by_key(|audio| audio.bandwidth);
        Ok(streams)
    }

    async fn playurl(
        &self,
        params: BTreeMap<&str, String>,
        session: Option<&str>,
    ) -> Result<Value, AppError> {
        let (query, buvid) = self.wbi_query(params, session).await?;
        let mut url = self.join(&self.api, "/x/player/wbi/playurl")?;
        url.set_query(Some(&query));
        self.api_data(url, session, buvid.as_deref()).await
    }

    pub async fn get_mp4_videos(
        &self,
        bvid: &str,
        cid: u64,
    ) -> Result<Vec<Mp4VideoStream>, AppError> {
        let bvid = validate_bvid(bvid)?;
        if cid == 0 {
            return Err(AppError::InvalidInput("无效的 CID".into()));
        }
        let credential = self.session().await?;
        let session = cookie(&credential)?;
        let mut params = BTreeMap::from([
            ("bvid", bvid),
            ("cid", cid.to_string()),
            ("fnval", "1".into()),
            ("fnver", "0".into()),
            ("qn", "80".into()),
            ("platform", "html5".into()),
            ("high_quality", "1".into()),
        ]);
        if let Ok(data) = self.playurl(params.clone(), session).await {
            let streams = mp4_streams(&data, session);
            if !streams.is_empty() {
                return Ok(streams);
            }
        }
        params.remove("platform");
        params.remove("high_quality");
        params.insert("qn", "64".into());
        let streams = mp4_streams(&self.playurl(params, session).await?, session);
        if streams.is_empty() {
            return Err(AppError::NotFound("B站 MP4 视频".into()));
        }
        Ok(streams)
    }

    pub async fn get_danmaku(
        &self,
        bvid: Option<&str>,
        cid: Option<u64>,
    ) -> Result<DanmakuResult, AppError> {
        let bvid = bvid.map(validate_bvid).transpose()?;
        let cid = match cid {
            Some(cid) if cid > 0 => cid,
            Some(_) => return Err(AppError::InvalidInput("无效的 CID".into())),
            None => {
                self.get_video_info(
                    bvid.as_deref()
                        .ok_or_else(|| AppError::InvalidInput("需要 BVID 或 CID".into()))?,
                )
                .await?
                .cid
            }
        };
        let response = self
            .wire_http
            .get(self.join(&self.comment, &format!("/{cid}.xml"))?)
            .header(header::REFERER, self.www.as_str())
            .header(header::ACCEPT_ENCODING, "gzip, deflate")
            .send()
            .await
            .map_err(|_| upstream())?;
        let encoding = response.headers().get(header::CONTENT_ENCODING).cloned();
        let body = read_limited(response, DANMAKU_LIMIT).await?;
        let xml = decode_danmaku_body(
            &body,
            encoding
                .as_ref()
                .map(|value| value.to_str())
                .transpose()
                .map_err(|_| upstream())?,
        )?;
        let mut items = danmaku::parse(&xml)?;
        if let Some(secret) = self.session().await? {
            for item in &mut items {
                item.text = redact(&item.text, std::slice::from_ref(&secret));
            }
        }
        Ok(DanmakuResult {
            cid,
            total: items.len(),
            items,
        })
    }

    pub async fn open_audio_stream(
        &self,
        bvid: &str,
        range_header: Option<&str>,
    ) -> Result<ProxiedAudioStream, AppError> {
        self.open_audio_stream_with_cid(bvid, None, range_header)
            .await
    }

    pub async fn open_audio_stream_with_cid(
        &self,
        bvid: &str,
        cid: Option<u64>,
        range_header: Option<&str>,
    ) -> Result<ProxiedAudioStream, AppError> {
        let cid = self.stream_cid(bvid, cid).await?;
        self.open_dash_audio(bvid, cid, range_header).await
    }

    pub(crate) async fn open_for_video(
        &self,
        info: &BiliVideoInfo,
        range: Option<&str>,
    ) -> Result<ProxiedAudioStream, AppError> {
        self.open_dash_audio(&info.bvid, info.cid, range).await
    }

    async fn open_dash_audio(
        &self,
        bvid: &str,
        cid: u64,
        range: Option<&str>,
    ) -> Result<ProxiedAudioStream, AppError> {
        let mut streams = self.get_dash_audios(bvid, cid).await?;
        let stream = streams
            .pop()
            .ok_or_else(|| AppError::NotFound("B站 DASH 音频".into()))?;
        self.open_cdn_stream(
            bvid,
            stream.url,
            stream.backup_urls,
            stream.mime_type,
            range,
        )
        .await
    }

    async fn stream_cid(&self, bvid: &str, cid: Option<u64>) -> Result<u64, AppError> {
        match cid {
            Some(0) => Err(AppError::InvalidInput("无效的 CID".into())),
            Some(cid) => Ok(cid),
            None => Ok(self.get_video_info(bvid).await?.cid),
        }
    }

    pub async fn open_video_stream(
        &self,
        bvid: &str,
        range_header: Option<&str>,
    ) -> Result<ProxiedMediaStream, AppError> {
        self.open_video_stream_with_cid(bvid, None, range_header)
            .await
    }

    pub async fn open_video_stream_with_cid(
        &self,
        bvid: &str,
        cid: Option<u64>,
        range_header: Option<&str>,
    ) -> Result<ProxiedMediaStream, AppError> {
        let cid = self.stream_cid(bvid, cid).await?;
        let stream = self
            .get_mp4_videos(bvid, cid)
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| AppError::NotFound("B站 MP4 视频".into()))?;
        self.open_cdn_stream(
            bvid,
            stream.url,
            stream.backup_urls,
            stream.mime_type,
            range_header,
        )
        .await
    }

    async fn open_cdn_stream(
        &self,
        bvid: &str,
        url: String,
        backup_urls: Vec<String>,
        mime_type: String,
        range: Option<&str>,
    ) -> Result<ProxiedMediaStream, AppError> {
        let referer = self.join(&self.www, &format!("/video/{}", validate_bvid(bvid)?))?;
        let mut unsatisfied = None;
        let mut attempted = HashSet::new();
        for candidate in std::iter::once(url).chain(backup_urls) {
            if !attempted.insert(candidate.clone()) {
                continue;
            }
            let url = http_url(&candidate)?;
            let mut request = self
                .wire_http
                .get(url)
                .header(header::REFERER, referer.as_str())
                .header(header::ACCEPT_ENCODING, "identity");
            if let Some(range) = range {
                request = request.header(header::RANGE, range);
            }
            if let Ok(response) = request.send().await {
                if matches!(
                    response.status(),
                    StatusCode::OK | StatusCode::PARTIAL_CONTENT
                ) {
                    return Ok(ProxiedMediaStream {
                        response,
                        mime_type,
                    });
                }
                if range.is_some() && response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
                    unsatisfied = Some(response);
                }
            }
        }
        unsatisfied
            .map(|response| ProxiedMediaStream {
                response,
                mime_type,
            })
            .ok_or_else(upstream)
    }

    pub(crate) async fn cover_bytes(&self, url: &str) -> Result<Vec<u8>, AppError> {
        let response = self
            .http
            .get(http_url(url)?)
            .header(header::REFERER, self.www.as_str())
            .send()
            .await
            .map_err(|_| upstream())?;
        read_limited(response, 16 * 1024 * 1024).await
    }

    fn join(&self, base: &Url, path: &str) -> Result<Url, AppError> {
        base.join(path).map_err(|_| upstream())
    }
}

async fn read_limited(mut response: Response, limit: usize) -> Result<Vec<u8>, AppError> {
    if !response.status().is_success() {
        return Err(upstream());
    }
    let mut body = Vec::new();
    while let Some(bytes) = response.chunk().await.map_err(|_| upstream())? {
        if body.len() + bytes.len() > limit {
            return Err(upstream());
        }
        body.extend_from_slice(&bytes);
    }
    Ok(body)
}

fn cookie(secret: &Option<String>) -> Result<Option<&str>, AppError> {
    match secret.as_deref() {
        Some(value) if !valid_cookie(value) => {
            Err(AppError::InvalidInput("B站凭据格式异常".into()))
        }
        value => Ok(value),
    }
}

fn valid_cookie(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| (0x21..=0x7e).contains(&b) && !b"\";,\\".contains(&b))
}
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}
fn safe_text(value: &str, secret: Option<&str>) -> String {
    secret.map_or_else(|| value.to_owned(), |s| redact(value, &[s.to_owned()]))
}
fn cover_url(value: &str, secret: Option<&str>) -> String {
    media_url(value, secret).unwrap_or_default()
}

fn media_url(value: &str, secret: Option<&str>) -> Option<String> {
    if secret.is_some_and(|secret| value.contains(secret)) {
        return None;
    }
    let url = if value.starts_with("//") {
        format!("https:{value}")
    } else {
        value.to_owned()
    };
    let url = http_url(&url).ok()?;
    if url.query_pairs().any(|(key, value)| {
        key.eq_ignore_ascii_case("SESSDATA")
            || secret.is_some_and(|secret| key.contains(secret) || value.contains(secret))
    }) {
        return None;
    }
    Some(url.into())
}

fn http_url(value: &str) -> Result<Url, AppError> {
    Url::parse(value)
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.host().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && url.fragment().is_none()
        })
        .ok_or_else(upstream)
}

fn strip_tags(value: &str) -> String {
    let mut text = String::new();
    let mut tag = false;
    for ch in value.chars() {
        if ch == '<' {
            tag = true;
        } else if tag && ch == '>' {
            tag = false;
        } else if !tag {
            text.push(ch);
        }
    }
    quick_xml::escape::unescape(&text).map_or_else(|_| text.clone(), |value| value.into_owned())
}

fn duration(value: &str) -> u64 {
    let values = value
        .split(':')
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>();
    match values.as_deref() {
        Ok([minutes, seconds]) if *seconds < 60 => {
            minutes.saturating_mul(60).saturating_add(*seconds)
        }
        Ok([hours, minutes, seconds]) if *minutes < 60 && *seconds < 60 => hours
            .saturating_mul(3600)
            .saturating_add(minutes * 60 + seconds),
        _ => 0,
    }
}

fn upstream() -> AppError {
    AppError::Internal("B站上游请求失败或响应格式异常".into())
}
