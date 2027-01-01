//! Spotify links. Spotify only says which song is meant; the recording comes from the YouTube video
//! that fits best. Nothing is ever downloaded from Spotify.

use super::resolve::Sink;
use super::{MediaSource, Shared, YoutubeSource};
use crate::error::{MediaError, Result};
use crate::net::{get_bytes, host_is};
use futures_util::StreamExt;
use kara_core::{ErrorCode, Matched, SearchHit};
use reqwest::Url;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::Semaphore;

const HOST: &str = "open.spotify.com";
/// Videos looked at for one song.
const LOOK_AT: usize = 10;
/// Other videos offered next to the best one.
const OTHERS: usize = 4;
/// Further away from the length on Spotify, it is probably another version.
const CLOSE_MS: u32 = 30_000;
/// Words that announce another version, unless the song itself is called that.
const OTHER_VERSION: [&[&str]; 9] = [
    &["live"],
    &["cover"],
    &["karaoke"],
    &["remix"],
    &["instrumental"],
    &["sped", "up"],
    &["slowed"],
    &["nightcore"],
    &["8d"],
];

/// Words of videos that show the lyrics, which would stand behind those of the stage.
const SHOWS_LYRICS: [&str; 7] = ["lyric", "letra", "paroles", "歌詞", "歌词", "가사", "字幕"];
/// Such a video is chosen only if the others are this much further from the length on Spotify.
const LYRICS_COST_MS: u32 = 8_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub duration_ms: Option<u32>,
}

pub fn is_ours(url: &Url) -> bool {
    host_is(url, HOST)
}

/// What a link names, with its 22-character id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    Song(String),
    Album(String),
    Playlist(String),
}

impl Link {
    fn path(&self) -> String {
        match self {
            Self::Song(id) => format!("track/{id}"),
            Self::Album(id) => format!("album/{id}"),
            Self::Playlist(id) => format!("playlist/{id}"),
        }
    }
}

pub fn link(url: &Url) -> Result<Link> {
    let mut path: Vec<&str> = url.path_segments().into_iter().flatten().collect();
    if path.first().is_some_and(|p| p.starts_with("intl-")) {
        path.remove(0);
    }
    if path.first() == Some(&"embed") {
        path.remove(0);
    }
    // Older links to playlists name their owner.
    if path.first() == Some(&"user") && path.len() > 2 {
        path.drain(..2);
    }
    let make = match path.first() {
        Some(&"track") => Link::Song,
        Some(&"album") => Link::Album,
        Some(&"playlist") => Link::Playlist,
        _ => {
            return Err(MediaError::unsupported(
                "only links to Spotify songs, albums and playlists are supported",
            ));
        }
    };
    path.get(1)
        .filter(|id| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map(|id| make((*id).to_owned()))
        .ok_or_else(|| MediaError::invalid("malformed Spotify link"))
}

/// "Song - Remastered 2011" and "Song - From the film" are filed under "Song" where lyrics are
/// looked up.
fn plain_title(title: &str) -> &str {
    let Some((song, note)) = title.rsplit_once(" - ") else { return title.trim() };
    let note = note.to_lowercase();
    let same = note.contains("remaster") || note.starts_with("from ");
    if same && !song.trim().is_empty() { song.trim() } else { title.trim() }
}

fn changed() -> MediaError {
    MediaError::new(ErrorCode::SourceUnavailable, "Spotify's page has changed")
}

/// What the public page made for embedding in other sites says about its song or list.
fn entity(html: &str) -> Result<Value> {
    let (_, rest) = html.split_once(r#"id="__NEXT_DATA__""#).ok_or_else(changed)?;
    let (_, rest) = rest.split_once('>').ok_or_else(changed)?;
    let (json, _) = rest.split_once("</script>").ok_or_else(changed)?;
    let mut page: Value = serde_json::from_str(json).map_err(|_| changed())?;
    let props = &mut page["props"]["pageProps"];
    // The page itself is sent with status 200. Private playlists look the same.
    if props["status"] == 404 {
        return Err(MediaError::new(ErrorCode::NotFound, "Spotify does not have this"));
    }
    Ok(props["state"]["data"]["entity"].take())
}

fn track(title: &Value, artist: &str, duration: &Value) -> Option<Track> {
    let title = plain_title(title.as_str()?);
    let artist = artist.split_whitespace().collect::<Vec<_>>().join(" ");
    (!title.is_empty() && !artist.is_empty()).then(|| Track {
        title: title.to_owned(),
        artist,
        duration_ms: duration.as_u64().filter(|d| *d > 0).and_then(|d| u32::try_from(d).ok()),
    })
}

pub(crate) fn parse_song(html: &str) -> Result<Track> {
    let song = entity(html)?;
    let artists: Vec<_> = song["artists"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["name"].as_str())
        .collect();
    track(&song["name"], &artists.join(", "), &song["duration"]).ok_or_else(changed)
}

/// The name of a list and its songs. Podcast episodes and files of the owner are `None`. Of long
/// playlists, the page only has the first part and does not say so.
pub(crate) fn parse_list(html: &str) -> Result<(String, Vec<Option<Track>>)> {
    let list = entity(html)?;
    let songs = list["trackList"].as_array().ok_or_else(changed)?;
    let songs = songs
        .iter()
        .map(|s| {
            (s["entityType"] == "track")
                .then(|| track(&s["title"], s["subtitle"].as_str()?, &s["duration"]))
                .flatten()
        })
        .collect();
    Ok((list["name"].as_str().unwrap_or_default().to_owned(), songs))
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

fn has(words: &[String], phrase: &[&str]) -> bool {
    words.windows(phrase.len()).any(|w| w.iter().zip(phrase).all(|(a, b)| a == b))
}

/// The best video, which carries the song's details and the runners-up. Equal ones keep YouTube's
/// order.
pub(crate) fn rank(track: &Track, hits: Vec<SearchHit>) -> Option<SearchHit> {
    let title = words(&track.title);
    let shows = |words: &[String]| words.iter().any(|w| SHOWS_LYRICS.iter().any(|l| w.contains(l)));
    let mut rated: Vec<((bool, bool, u32), SearchHit)> = hits
        .into_iter()
        .map(|h| {
            let video = words(&h.title);
            let other = OTHER_VERSION.iter().any(|p| has(&video, p) && !has(&title, p));
            let off =
                track.duration_ms.map_or(0, |d| h.duration_ms.map_or(u32::MAX, |v| v.abs_diff(d)));
            let cost = if shows(&video) && !shows(&title) { LYRICS_COST_MS } else { 0 };
            ((other, off > CLOSE_MS, off.saturating_add(cost)), h)
        })
        .collect();
    rated.sort_by_key(|r| r.0);
    let mut rated = rated.into_iter();
    let ((other, far, _), mut best) = rated.next()?;
    best.matched = Some(Matched {
        title: track.title.clone(),
        artist: track.artist.clone(),
        duration_ms: track.duration_ms,
        uncertain: other || far,
        others: rated.take(OTHERS).map(|r| r.1).collect(),
    });
    Some(best)
}

#[derive(Clone)]
pub(crate) struct Spotify {
    shared: Arc<Shared>,
    youtube: YoutubeSource,
    page: String,
    /// Every song of a list is a search of its own. However many lists are read, this leaves room
    /// for other people's searches.
    searches: Arc<Semaphore>,
}

impl Spotify {
    pub fn with(shared: Arc<Shared>, youtube: YoutubeSource) -> Self {
        let page = format!("https://{HOST}/embed/");
        Self { shared, youtube, page, searches: Arc::new(Semaphore::new(2)) }
    }

    async fn read(&self, link: &Link) -> Result<String> {
        let s = &self.shared;
        let url = format!("{}{}", self.page, link.path());
        let html = s.gate.run(HOST, |_| get_bytes(s.http.get(&url), 2 << 20)).await?;
        Ok(String::from_utf8_lossy(&html).into_owned())
    }

    /// The video for a song; `None` when YouTube has none.
    async fn video(&self, track: &Track) -> Result<Option<SearchHit>> {
        // Search text is limited to 200 characters; some songs name a dozen singers.
        let query: String = format!("{} {}", track.artist, track.title).chars().take(200).collect();
        Ok(rank(track, self.youtube.search(&query, LOOK_AT).await?))
    }

    /// Hands over a video for every song, in the order of the list.
    pub async fn open(&self, link: &Link, sink: &Sink<'_>) -> Result<()> {
        let html = self.read(link).await?;
        if matches!(link, Link::Song(_)) {
            sink.add(self.video(&parse_song(&html)?).await?);
            return Ok(());
        }
        let (name, mut songs) = parse_list(&html)?;
        sink.list(Some(&name), Some(songs.len()));
        songs.truncate(sink.per_list);
        let mut videos = futures_util::stream::iter(songs)
            .map(|song| async move {
                let Some(song) = song else { return Ok(None) };
                let _turn = self.searches.acquire().await;
                self.video(&song).await
            })
            .buffered(4);
        let (mut found, mut problem) = (false, None);
        while let Some(video) = videos.next().await {
            match video {
                Ok(v) => {
                    found |= v.is_some();
                    sink.add(v);
                }
                // The next song would meet the same. What was found so far stays.
                Err(e)
                    if matches!(
                        e.code,
                        ErrorCode::ToolsMissing
                            | ErrorCode::RateLimited
                            | ErrorCode::Offline
                            | ErrorCode::Cancelled
                    ) =>
                {
                    return Err(e);
                }
                Err(e) => {
                    sink.add(None);
                    problem.get_or_insert(e);
                }
            }
        }
        match problem {
            Some(e) if !found => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{ResolveOptions, Resolved, SourceConfig, Sources};
    use crate::{MediaCache, Tools, ToolsOptions};
    use kara_core::Platform;
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const ID: &str = "3AJwUDP919kvQ9QcozQPxg";

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }
    fn hit(id: &str, title: &str, secs: u32) -> SearchHit {
        SearchHit {
            platform: Platform::Youtube,
            external_id: id.into(),
            url: format!("https://www.youtube.com/watch?v={id}"),
            title: title.into(),
            uploader: "Band".into(),
            duration_ms: Some(secs * 1000),
            thumbnail: None,
            views: None,
            song_id: None,
            album: None,
            list: None,
            matched: None,
        }
    }
    fn song(title: &str, secs: u32) -> Track {
        Track { title: title.into(), artist: "Band".into(), duration_ms: Some(secs * 1000) }
    }
    fn page(props: Value) -> String {
        format!(
            r#"<html><script id="__NEXT_DATA__" type="application/json">{}</script></html>"#,
            json!({"props": {"pageProps": props}})
        )
    }
    fn song_page(name: &str, artists: &[&str], ms: u64) -> String {
        let artists: Vec<_> = artists.iter().map(|a| json!({"name": a})).collect();
        page(
            json!({"state": {"data": {"entity": {"name": name, "artists": artists, "duration": ms}}}}),
        )
    }

    #[test]
    fn reads_links() {
        let song = || Link::Song(ID.into());
        let playlist = || Link::Playlist(ID.into());
        for (path, want) in [
            (format!("track/{ID}?si=x"), song()),
            (format!("intl-de/track/{ID}"), song()),
            (format!("embed/track/{ID}"), song()),
            (format!("album/{ID}"), Link::Album(ID.into())),
            (format!("intl-pt/playlist/{ID}?si=x"), playlist()),
            (format!("user/somebody/playlist/{ID}"), playlist()),
        ] {
            assert_eq!(link(&url(&format!("https://open.spotify.com/{path}"))).unwrap(), want);
        }
        for kind in ["artist", "episode", "show", "user"] {
            let e = link(&url(&format!("https://open.spotify.com/{kind}/{ID}"))).unwrap_err();
            assert_eq!(e.code, ErrorCode::UnsupportedFormat, "{kind}");
        }
        for bad in ["track/short", "track/", "playlist", "album/3AJwUDP919kvQ9QcozQP-g"] {
            let e = link(&url(&format!("https://open.spotify.com/{bad}"))).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput, "{bad}");
        }
        assert!(is_ours(&url("https://open.spotify.com/track/x")));
        for other in ["https://open.spotify.com.evil.test/track/x", "https://spotify.com/track/x"] {
            assert!(!is_ours(&url(other)), "{other}");
        }
    }

    #[test]
    fn reads_the_page() {
        let t = parse_song(&song_page("夜に & <i>", &["A", "B"], 266_773)).unwrap();
        assert_eq!((t.title.as_str(), t.artist.as_str()), ("夜に & <i>", "A, B"));
        assert_eq!(t.duration_ms, Some(266_773));
        let t = parse_song(&song_page("Song - Remastered 2011", &["A"], 1)).unwrap();
        assert_eq!(t.title, "Song");
        let t = parse_song(&song_page("Song - Part Two", &["A"], 1)).unwrap();
        assert_eq!(t.title, "Song - Part Two");
        let code = |h: &str| parse_song(h).unwrap_err().code;
        assert_eq!(code(&page(json!({"status": 404}))), ErrorCode::NotFound);
        for changed in ["<html></html>".to_owned(), page(json!({})), song_page("", &["A"], 1)] {
            assert_eq!(code(&changed), ErrorCode::SourceUnavailable, "{changed}");
        }
    }

    fn list_page(songs: &[(&str, &str)]) -> String {
        let songs: Vec<_> = songs
            .iter()
            .map(|(title, kind)| {
                json!({"title": title, "subtitle": "Band", "duration": 200_000, "entityType": kind})
            })
            .collect();
        page(json!({"state": {"data": {"entity": {"name": "My list", "trackList": songs}}}}))
    }

    #[test]
    fn reads_lists() {
        let html = page(json!({"state": {"data": {"entity": {"name": "L", "trackList": [
            {"title": "A - From “Film”", "subtitle": "X,\u{a0}Y", "duration": 5, "entityType": "track"},
            {"title": "Talk", "subtitle": "Z", "duration": 5, "entityType": "episode"},
            {"title": "My file", "subtitle": "", "duration": 5, "entityType": "track"},
        ]}}}}));
        let (name, songs) = parse_list(&html).unwrap();
        let first = Track { title: "A".into(), artist: "X, Y".into(), duration_ms: Some(5) };
        assert_eq!((name.as_str(), songs), ("L", vec![Some(first), None, None]));
        let code = |h: &str| parse_list(h).unwrap_err().code;
        assert_eq!(code(&page(json!({"status": 404}))), ErrorCode::NotFound);
        assert_eq!(code(&song_page("A", &["B"], 1)), ErrorCode::SourceUnavailable);
    }

    #[test]
    fn picks_the_closest_ordinary_version() {
        let ids = |h: &SearchHit| {
            let others = h.matched.as_ref().unwrap().others.iter().map(|o| o.external_id.clone());
            std::iter::once(h.external_id.clone()).chain(others).collect::<Vec<_>>()
        };
        let best = rank(
            &song("Song", 200),
            vec![
                hit("live", "Song (Live)", 200),
                hit("long", "Song", 260),
                hit("good", "Song", 202),
            ],
        )
        .unwrap();
        assert_eq!(ids(&best), ["good", "long", "live"]);
        let m = best.matched.unwrap();
        assert_eq!((m.title.as_str(), m.artist.as_str(), m.uncertain), ("Song", "Band", false));

        // The word is part of the name, or only part of another word.
        let best = rank(
            &song("Live Forever", 200),
            vec![hit("b", "Other", 215), hit("a", "Band - Live Forever", 200)],
        );
        assert_eq!(best.unwrap().external_id, "a");
        let best =
            rank(&song("Song", 200), vec![hit("b", "Song", 210), hit("a", "Alive - Song", 200)]);
        assert_eq!(best.unwrap().external_id, "a");

        let unsure = |secs, title: &str| {
            rank(&song("Song", 200), vec![hit("a", title, secs)])
                .unwrap()
                .matched
                .unwrap()
                .uncertain
        };
        assert!(!unsure(230, "Song") && unsure(231, "Song") && unsure(200, "Song (Sped Up)"));
        assert!(rank(&song("Song", 200), vec![]).is_none());
        let many = (0..10).map(|i| hit(&i.to_string(), "Song", 200)).collect();
        assert_eq!(ids(&rank(&song("Song", 200), many).unwrap()), ["0", "1", "2", "3", "4"]);
    }

    #[test]
    fn avoids_lyrics_in_the_picture() {
        let best = |title: &str, hits: Vec<SearchHit>| {
            let h = rank(&song(title, 200), hits).unwrap();
            (h.external_id, h.matched.unwrap().uncertain)
        };
        let plain = |secs| hit("plain", "Band - Song", secs);
        for words in
            ["Song (Lyrics)", "Song with lyric", "Song (Letra)", "Song 歌詞付き", "Song 가사"]
        {
            let found = best("Song", vec![hit("text", words, 200), plain(203)]);
            assert_eq!(found, ("plain".into(), false), "{words}");
        }
        // Not at the price of a worse recording, and it is no reason to doubt the version.
        assert_eq!(best("Song", vec![plain(212), hit("text", "Song (Lyrics)", 200)]).0, "text");
        let live = hit("live", "Song (Live)", 200);
        let text = hit("text", "Song (Lyrics)", 228);
        assert_eq!(best("Song", vec![live, text]), ("text".into(), false));
        // The word belongs to the song.
        let named = vec![hit("a", "Band - Lyrics", 201), hit("b", "Band", 203)];
        assert_eq!(best("Lyrics", named).0, "a");
    }

    /// Songs by id: the page of each is made up, and YouTube's answers are remembered ones.
    async fn resolve(text: &str) -> Resolved {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/", l.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut buf = vec![0; 8192];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let path = String::from_utf8_lossy(&buf[..n]).into_owned();
                let body = match path
                    .split(' ')
                    .nth(1)
                    .unwrap()
                    .rsplit('/')
                    .next()
                    .unwrap()
                    .chars()
                    .next()
                    .unwrap()
                {
                    '1' => song_page("One", &["Band"], 200_000),
                    '2' => song_page("Two", &["Band"], 200_000),
                    '3' => song_page("None", &["Band"], 200_000),
                    '5' => list_page(&[
                        ("Two", "track"),
                        ("Talk", "episode"),
                        ("None", "track"),
                        ("One", "track"),
                        ("Two", "track"),
                    ]),
                    _ => page(json!({"status": 404})),
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all((head + &body).as_bytes()).await;
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let mut s = Sources::new(
            Tools::new(dir.path().join("t"), ToolsOptions::default()).unwrap(),
            MediaCache::open(dir.path().join("c")).unwrap(),
            SourceConfig::default(),
        )
        .unwrap();
        s.spotify.page = base;
        let know = |q: &str, hits: &[SearchHit]| {
            s.spotify.shared.remember(Platform::Youtube, q, LOOK_AT, hits);
        };
        know("Band One", &[hit("one", "One", 200), hit("uno", "One (Live)", 200)]);
        know("Band Two", &[hit("two", "Two", 200)]);
        know("Band None", &[]);
        s.resolve(text, &ResolveOptions::default(), &|_| {}).await.unwrap()
    }
    fn address(n: u8) -> String {
        format!("https://open.spotify.com/track/{}", n.to_string().repeat(22))
    }

    #[tokio::test]
    async fn links_become_videos_in_order() {
        let r = resolve(&format!("{}?si=a {} {}", address(2), address(1), address(2))).await;
        let ids: Vec<_> = r.hits.iter().map(|h| h.external_id.as_str()).collect();
        assert_eq!(ids, ["two", "one"]);
        assert_eq!(r.hits[1].matched.as_ref().unwrap().others[0].external_id, "uno");
        assert!(r.hits.iter().all(|h| h.platform == Platform::Youtube));
    }

    #[tokio::test]
    async fn one_bad_link_does_not_stop_the_others() {
        let artist = format!("https://open.spotify.com/artist/{ID}");
        let r = resolve(&format!("{} {artist} {} {}", address(4), address(3), address(1))).await;
        let code = |i: usize| r.links[i].error.as_ref().map(|e| e.code);
        assert_eq!(code(0), Some(ErrorCode::NotFound));
        assert_eq!(code(1), Some(ErrorCode::UnsupportedFormat));
        assert_eq!((code(2), r.links[2].unavailable), (None, 1));
        assert_eq!(r.hits.len(), 1);
    }

    #[tokio::test]
    async fn lists_become_videos_in_order() {
        for kind in ["album", "playlist"] {
            let r = resolve(&address(5).replace("track", kind)).await;
            let ids: Vec<_> = r.hits.iter().map(|h| h.external_id.as_str()).collect();
            assert_eq!(ids, ["two", "one"], "{kind}");
            assert!(r.hits.iter().all(|h| h.matched.is_some()));
            let l = &r.links[0];
            assert_eq!((l.is_list, l.title.as_deref(), l.total), (true, Some("My list"), Some(5)));
            assert_eq!((l.unavailable, l.duplicates, l.error.is_none()), (2, 1, true));
        }
    }

    #[test]
    fn found_in_text() {
        let bare = format!("open.spotify.com/track/{ID}");
        let found = crate::sources::find_links(&format!("歌 https://{bare}?si=x。聽 {bare}"));
        assert_eq!(found, [format!("https://{bare}?si=x"), bare]);
    }
}
