//! LRC.red, <https://lrc.red/llms.txt>: word-timed lyrics that often say who sings a line, free to
//! read without an account. Songs its search does not find are asked for at the public API of
//! Better Lyrics, <https://docs.betterlyrics.org>, which answers from the same collection and more.

use super::{LyricProvider, candidate, http::Http};
use crate::{
    error::{LyricsError, Result},
    formats::{self, LyricFormat},
    rank::Ranker,
    types::{RawLyrics, SongQuery},
};
use async_trait::async_trait;
use kara_core::{LyricCandidate, LyricOrigin};
use serde::Deserialize;
use std::{collections::VecDeque, sync::Mutex, time::Duration};
use tokio::{sync::Mutex as AsyncMutex, time::Instant};

/// Candidates of Better Lyrics have no id; the question is repeated to fetch them again.
const ASKED: &str = "bl";

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    hits: Vec<Hit>,
}
#[derive(Deserialize)]
struct Hit {
    isrc: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    duration: Option<f64>,
}
#[derive(Deserialize)]
struct Answer {
    ttml: String,
}

pub struct Lrcred {
    http: Http,
    base: String,
    better: String,
    /// What Better Lyrics answered, by id: finding out whether it has a song fetches the lyrics.
    recent: Mutex<VecDeque<(String, String)>>,
    next: AsyncMutex<Instant>,
}

impl Lrcred {
    pub fn new(http: Http) -> Self {
        Self::at(http, "https://lrc.red", "https://api.betterlyrics.org")
    }
    fn at(http: Http, base: &str, better: &str) -> Self {
        Self {
            http,
            base: base.into(),
            better: better.into(),
            recent: Mutex::default(),
            next: AsyncMutex::new(Instant::now()),
        }
    }

    /// One request at a time, at least 250 ms apart: both are free community services.
    async fn text(&self, url: String, query: &[(&str, &str)]) -> Result<String> {
        let mut next = self.next.lock().await;
        tokio::time::sleep_until(*next).await;
        let r = self.http.text(self.http.client().get(url).query(query)).await;
        *next = Instant::now() + Duration::from_millis(250);
        r
    }

    async fn ask_better(&self, id: &str) -> Result<String> {
        if let Some(t) =
            self.recent.lock().ok().and_then(|c| c.iter().find(|r| r.0 == id).map(|r| r.1.clone()))
        {
            return Ok(t);
        }
        let mut of = id.split('\t').skip(1);
        let (Some(title), Some(artist)) = (of.next(), of.next()) else {
            return Err(LyricsError::NotFound);
        };
        let mut q = vec![("s", title), ("a", artist)];
        q.extend(of.next().filter(|d| !d.is_empty()).map(|d| ("d", d)));
        let t = self.text(format!("{}/getLyrics", self.better), &q).await.map_err(|e| match e {
            // A song that is not in its cache needs a key, which is not given out.
            LyricsError::Protocol(_) => LyricsError::NotFound,
            e => e,
        })?;
        let a: Answer =
            serde_json::from_str(&t).map_err(|e| LyricsError::Protocol(e.to_string()))?;
        if let Ok(mut c) = self.recent.lock() {
            c.push_back((id.to_string(), a.ttml.clone()));
            while c.len() > 20 {
                c.pop_front();
            }
        }
        Ok(a.ttml)
    }
}

/// The first of several names. The search looks for every word it is given, and no two sources
/// credit a duet in the same way.
fn first_artist(a: &str) -> &str {
    let mut end = a.len();
    for s in [" feat", " ft.", " × ", " x ", "&", "＆", "、", ",", "，", "/", "／", ";"] {
        if let Some(i) = a.find(s).filter(|i| *i > 0) {
            end = end.min(i);
        }
    }
    a[..end].trim()
}

fn valid_isrc(id: &str) -> bool {
    (8..=16).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric())
}

#[async_trait]
impl LyricProvider for Lrcred {
    fn origin(&self) -> LyricOrigin {
        LyricOrigin::Lrcred
    }

    async fn search(&self, q: &SongQuery) -> Result<Vec<LyricCandidate>> {
        let mut by_one = q.clone();
        by_one.artist = q.artist.as_deref().map(|a| first_artist(a).to_string());
        let found = super::search_phrases(&by_one, |p| async move {
            let t = self.text(format!("{}/search.json", self.base), &[("q", &p)]).await?;
            let f: Found =
                serde_json::from_str(&t).map_err(|e| LyricsError::Protocol(e.to_string()))?;
            Ok(f.hits
                .into_iter()
                .filter(|h| valid_isrc(&h.isrc))
                .map(|h| {
                    let ms = h.duration.map(|d| (d * 1000.0) as u32);
                    candidate(LyricOrigin::Lrcred, h.isrc, h.title, h.artist, ms)
                })
                .collect::<Vec<_>>())
        })
        .await;
        let rank = Ranker::new(q);
        let good = found.as_ref().is_ok_and(|v| v.iter().any(|c| rank.score_candidate(c) >= 0.5));
        // Better Lyrics only finds what it has by title, artist and length.
        let (Some(artist), Some(ms), false, false) = (&by_one.artist, q.duration_ms, q.exact, good)
        else {
            return found;
        };
        let secs = (ms / 1000).to_string();
        let id = [ASKED, &q.title, artist, &secs].map(|s| s.replace('\t', " ")).join("\t");
        match self.ask_better(&id).await {
            Ok(t) => {
                // Without names in the answer, the words have to prove that it is this song.
                let credit = q.artist.clone().unwrap_or_default();
                let mut c =
                    candidate(LyricOrigin::Lrcred, id, q.title.clone(), credit, q.duration_ms);
                let raw = formats::parse(&t, LyricFormat::Ttml)?;
                c.has_line_sync = raw.lines.iter().any(|l| l.start_ms.is_some());
                let mut v = vec![c];
                v.extend(found.unwrap_or_default());
                Ok(v)
            }
            Err(e) => {
                tracing::debug!("Better Lyrics: {e}");
                found
            }
        }
    }

    async fn fetch(&self, id: &str) -> Result<RawLyrics> {
        let text = if id.starts_with("bl\t") {
            self.ask_better(id).await?
        } else if valid_isrc(id) {
            self.text(format!("{}/s/{id}.ttml", self.base), &[]).await?
        } else {
            return Err(LyricsError::NotFound);
        };
        let mut raw = formats::parse(&text, LyricFormat::Ttml)?;
        raw.origin = LyricOrigin::Lrcred;
        raw.external_id = Some(id.to_string());
        Ok(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex as StdMutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const SONG: &str = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="y"><head><metadata><ttm:agent type="person" xml:id="v1"/><ttm:agent type="person" xml:id="v2"/><ttm:agent type="group" xml:id="v3"/></metadata></head><body><div><p begin="1.0" end="2.0" ttm:agent="v1">one line</p><p begin="3.0" end="4.0" ttm:agent="v2">two lines</p><p begin="5.0" end="6.0" ttm:agent="v3">three lines</p></div></body></tt>"#;

    /// Answers `/search.json` with `hits`, `/s/…` with the song and, if `better`, `/getLyrics`.
    async fn server(hits: &'static str, better: bool) -> (String, Arc<StdMutex<Vec<String>>>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        let seen = Arc::new(StdMutex::new(vec![]));
        let log = seen.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut b = vec![0; 4096];
                let n = s.read(&mut b).await.unwrap();
                let path = String::from_utf8_lossy(&b[..n]).split(' ').nth(1).unwrap().to_string();
                let (code, body) = if path.starts_with("/search") {
                    ("200 OK", hits.to_string())
                } else if path.starts_with("/s/") {
                    ("200 OK", SONG.to_string())
                } else if better {
                    ("200 OK", serde_json::json!({ "ttml": SONG }).to_string())
                } else {
                    ("401 Unauthorized", "{}".to_string())
                };
                log.lock().unwrap().push(path);
                let head = format!(
                    "HTTP/1.1 {code}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                s.write_all((head + &body).as_bytes()).await.unwrap();
            }
        });
        (at, seen)
    }
    fn provider(at: &str) -> Lrcred {
        Lrcred::at(Http::new(Duration::from_secs(5)).unwrap(), at, at)
    }
    fn parts(r: &RawLyrics) -> Vec<kara_core::Part> {
        r.lines.iter().filter_map(|l| l.part).collect()
    }

    #[tokio::test]
    async fn finds_a_duet_by_its_first_singer() {
        use kara_core::Part::{A, All, B};
        let (at, seen) = server(
            r#"{"hits":[{"isrc":"USUM71813192","title":"Shallow","artist":"Lady Gaga, Bradley Cooper","duration":215.7},{"isrc":"../x","title":"Shallow","artist":"Lady Gaga"}]}"#,
            true,
        )
        .await;
        let p = provider(&at);
        let q = SongQuery::new("Shallow", "Lady Gaga & Bradley Cooper").duration(216_000);
        let v = p.search(&q).await.unwrap();
        assert_eq!(v.iter().map(|c| c.external_id.as_str()).collect::<Vec<_>>(), ["USUM71813192"]);
        assert_eq!(parts(&p.fetch("USUM71813192").await.unwrap()), [A, B, All]);
        let seen = seen.lock().unwrap().clone();
        assert_eq!(seen.len(), 2, "Better Lyrics is not needed: {seen:?}");
        assert!(seen[0].contains("Shallow+Lady+Gaga") && !seen[0].contains("Cooper"), "{seen:?}");
        assert!(p.fetch("../../x").await.is_err());
    }

    #[tokio::test]
    async fn asks_better_lyrics_for_the_rest() {
        let (at, seen) = server(r#"{"hits":[]}"#, true).await;
        let p = provider(&at);
        let q = SongQuery::new("Die With A Smile", "Lady Gaga, Bruno Mars").duration(251_700);
        let v = p.search(&q).await.unwrap();
        assert_eq!((v.len(), v[0].title.as_str()), (1, "Die With A Smile"));
        let n = seen.lock().unwrap().len();
        assert_eq!(p.fetch(&v[0].external_id).await.unwrap().lines.len(), 3);
        assert_eq!(seen.lock().unwrap().len(), n, "kept from the search");
        // After a restart it is asked again.
        assert_eq!(provider(&at).fetch(&v[0].external_id).await.unwrap().lines.len(), 3);
        assert!(seen.lock().unwrap().last().unwrap().ends_with("a=Lady+Gaga&d=251"));
    }

    #[tokio::test]
    async fn a_song_nobody_has_is_no_failure() {
        let (at, _) = server(r#"{"hits":[]}"#, false).await;
        assert!(
            provider(&at)
                .search(&SongQuery::new("No such", "Nobody").duration(1000))
                .await
                .unwrap()
                .is_empty()
        );
    }
}
