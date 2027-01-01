//! SoundCloud without an API app or a sign-in.
//!
//! SoundCloud now lets only Artist Pro subscribers register an API app, so
//! most people have no client ID and secret. The public pages a browser sees
//! carry what Deckprep needs: each page embeds its data as JSON
//! (`window.__sc_hydration`), and lists tracks and sets as schema.org
//! articles for search engines.
//!
//! * A track page has the track (`sound`): title, uploader, cover, length, genre.
//! * A set page has the set (`playlist`) with its tracks.
//! * A profile page has the user, and its latest tracks as articles.
//! * A profile's sets page lists only some sets as articles; the rest are
//!   loaded by script. [`profile`] returns what the pages give, and the
//!   connected AI can add the others (see `ai::soundcloud_sets`).
//!
//! Only public pages are read, with Deckprep's user agent. A missing page can
//! still answer 200, so a page counts only if its data is there.

use crate::metadata::{soundcloud_list, split_artist_title};
use crate::model::{RemoteTrack, Tags};
use serde_json::Value;

/// Paths under soundcloud.com that aren't profiles.
const NOT_PROFILES: [&str; 12] = ["discover", "search", "you", "charts", "upload", "stations", "feed", "messages", "notifications", "settings", "pages", "terms-of-use"];

/// A soundcloud.com link in one form: https, no "m." or "www.", no query.
/// "on.soundcloud.com" short links are kept as they are (the fetch follows them).
pub fn canonical(link: &str) -> Option<url::Url> {
    let link = link.trim();
    let mut u = if link.contains("://") { url::Url::parse(link) } else { url::Url::parse(&format!("https://{link}")) }.ok()?;
    let host = u.host_str()?.to_ascii_lowercase();
    if host == "on.soundcloud.com" {
        return Some(u);
    }
    if !(host == "soundcloud.com" || host.ends_with(".soundcloud.com")) {
        return None;
    }
    u.set_scheme("https").ok()?;
    u.set_host(Some("soundcloud.com")).ok()?;
    u.set_query(None);
    u.set_fragment(None);
    let path = u.path().trim_end_matches('/').to_string();
    u.set_path(&path);
    Some(u)
}

fn segments(u: &url::Url) -> Vec<String> {
    u.path_segments().map(|s| s.filter(|p| !p.is_empty()).map(str::to_string).collect()).unwrap_or_default()
}

/// The profile a link belongs to: "https://soundcloud.com/name".
pub fn profile_of(link: &str) -> Option<String> {
    let u = canonical(link)?;
    let first = segments(&u).into_iter().next()?;
    (!NOT_PROFILES.contains(&first.as_str())).then(|| format!("https://soundcloud.com/{first}"))
}

/// The JSON entries a page embeds, in order: `{hydratable, data}`.
pub fn hydration(html: &str) -> Vec<Value> {
    let re = regex::Regex::new(r"(?s)window\.__sc_hydration\s*=\s*(\[.*?\])\s*;?\s*</script>").unwrap();
    re.captures(html)
        .and_then(|c| serde_json::from_str::<Vec<Value>>(&c[1]).ok())
        .unwrap_or_default()
}

/// The data of the first entry of one kind ("sound", "playlist", "user").
pub fn hydrated(entries: &[Value], kind: &str) -> Option<Value> {
    entries.iter().find(|e| e["hydratable"] == kind).map(|e| e["data"].clone()).filter(|d| d.is_object())
}

/// A track or set as a page lists it for search engines.
#[derive(Debug, Clone, PartialEq)]
pub struct PageItem {
    pub title: String,
    /// "/user/track" or "/user/sets/name".
    pub path: String,
    pub duration: Option<f64>,
    pub genre: String,
}

/// The schema.org articles of one type on a page: "MusicRecording" or "MusicPlaylist".
pub fn page_items(html: &str, kind: &str) -> Vec<PageItem> {
    let article = regex::Regex::new(&format!(r#"(?s)<article[^>]*itemtype="https?://schema\.org/{kind}"[^>]*>(.*?)</article>"#)).unwrap();
    let link = regex::Regex::new(r#"(?s)itemprop="name"[^>]*>\s*<a[^>]*itemprop="url"[^>]*href="([^"]+)"[^>]*>(.*?)</a>"#).unwrap();
    let duration = regex::Regex::new(r#"itemprop="duration"\s+content="([^"]+)""#).unwrap();
    let genre = regex::Regex::new(r#"itemprop="genre"\s+content="([^"]*)""#).unwrap();
    article
        .captures_iter(html)
        .filter_map(|a| {
            let body = &a[1];
            let l = link.captures(body)?;
            Some(PageItem {
                title: unescape(l[2].trim()),
                path: l[1].to_string(),
                duration: duration.captures(body).and_then(|d| iso_duration(&d[1])),
                genre: genre.captures(body).map(|g| unescape(&g[1])).unwrap_or_default(),
            })
        })
        .collect()
}

/// "PT01H05M25S" as seconds.
pub fn iso_duration(s: &str) -> Option<f64> {
    let re = regex::Regex::new(r"^PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+(?:\.\d+)?)S)?$").unwrap();
    let c = re.captures(s.trim())?;
    let n = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
    let secs = n(1) * 3600.0 + n(2) * 60.0 + n(3);
    (secs > 0.0).then_some(secs)
}

fn unescape(s: &str) -> String {
    s.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&#x27;", "'").replace("&lt;", "<").replace("&gt;", ">")
}

/// A page's HTML. A profile that doesn't exist answers 404; other missing pages answer 200.
pub async fn page(c: &reqwest::Client, link: &str) -> Result<String, String> {
    let r = c.get(link).send().await.map_err(|e| e.to_string())?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("SoundCloud can’t find that link. Is the playlist private?".into());
    }
    if !r.status().is_success() {
        return Err(format!("SoundCloud: {}", r.status()));
    }
    r.text().await.map_err(|e| e.to_string())
}

/// A track or set link, read from its public page.
pub async fn link(c: &reqwest::Client, link: &str) -> Result<(String, Vec<RemoteTrack>), String> {
    let u = canonical(link).ok_or("Paste a SoundCloud link")?;
    let html = page(c, u.as_str()).await?;
    from_page(&html)
}

/// A track or set from a page's HTML.
pub fn from_page(html: &str) -> Result<(String, Vec<RemoteTrack>), String> {
    let entries = hydration(html);
    let mut v = if let Some(mut p) = hydrated(&entries, "playlist") {
        p["kind"] = "playlist".into();
        // Long sets embed only the first tracks in full, the rest as bare ids.
        // The page's own list fills in their titles and links.
        let listed = page_items(html, "MusicRecording");
        if let Some(list) = p["tracks"].as_array_mut() {
            for (i, t) in list.iter_mut().enumerate() {
                if t["title"].as_str().unwrap_or_default().is_empty() {
                    if let Some(item) = listed.get(i) {
                        t["title"] = item.title.clone().into();
                        t["permalink_url"] = format!("https://soundcloud.com{}", item.path).into();
                        if let Some(d) = item.duration {
                            t["duration"] = (d * 1000.0).into();
                        }
                        t["genre"] = item.genre.clone().into();
                    }
                }
            }
            list.retain(|t| !t["title"].as_str().unwrap_or_default().is_empty());
        }
        p
    } else if let Some(mut s) = hydrated(&entries, "sound") {
        s["kind"] = "track".into();
        s
    } else {
        return Err("SoundCloud can’t find that link. Is the playlist private?".into());
    };
    // A set's cover stands in for tracks without one of their own.
    let set_art = v["artwork_url"].clone();
    if let Some(list) = v["tracks"].as_array_mut() {
        for t in list.iter_mut() {
            if t["artwork_url"].is_null() && set_art.is_string() {
                t["artwork_url"] = set_art.clone();
            }
        }
    }
    let (name, mut tracks) = soundcloud_list(&v)?;
    tracks.iter_mut().for_each(tidy);
    Ok((name, tracks))
}

/// Labels and DJs upload as "Artist - Title [CAT001]": split that when SoundCloud
/// names no artist of its own.
pub fn tidy(t: &mut RemoteTrack) {
    if let Some((artist, title)) = split_artist_title(&t.tags.title) {
        let cat = regex::Regex::new(r"\s*\[[A-Z0-9]{2,}[0-9]+[A-Z]?\]\s*$").unwrap();
        t.tags.title = cat.replace(&title, "").trim().to_string();
        t.tags.artist = artist;
    }
}

/// A public profile: its name, latest tracks and the sets its pages list.
#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub url: String,
    pub track_count: u64,
    pub set_count: u64,
    /// Set links, "https://soundcloud.com/user/sets/name".
    pub sets: Vec<String>,
    pub tracks: Vec<RemoteTrack>,
}

/// Reads a profile page and its sets and albums pages.
pub async fn profile(c: &reqwest::Client, link: &str) -> Result<Profile, String> {
    let url = profile_of(link).ok_or("Paste your SoundCloud profile link, such as soundcloud.com/yourname")?;
    let html = page(c, &url).await.map_err(|_| "SoundCloud can’t find that profile. Check the link in Settings → SoundCloud.".to_string())?;
    let user = hydrated(&hydration(&html), "user").ok_or("SoundCloud can’t find that profile. Check the link in Settings → SoundCloud.")?;
    let uploader = user["username"].as_str().unwrap_or_default().to_string();
    let mut p = Profile {
        name: uploader.clone(),
        url: user["permalink_url"].as_str().map(str::to_string).unwrap_or(url.clone()),
        track_count: user["track_count"].as_u64().unwrap_or(0),
        set_count: user["playlist_count"].as_u64().unwrap_or(0),
        ..Default::default()
    };
    p.tracks = page_items(&html, "MusicRecording")
        .into_iter()
        .map(|it| {
            let mut t = RemoteTrack {
                source: "soundcloud".into(),
                tags: Tags { title: it.title, artist: uploader.clone(), genre: it.genre, ..Default::default() },
                duration: it.duration,
                artwork_url: None,
                url: Some(format!("https://soundcloud.com{}", it.path)),
            };
            tidy(&mut t);
            t
        })
        .collect();
    for sub in ["sets", "albums"] {
        if let Ok(html) = page(c, &format!("{url}/{sub}")).await {
            for it in page_items(&html, "MusicPlaylist") {
                add_set(&mut p.sets, &format!("https://soundcloud.com{}", it.path));
            }
        }
    }
    Ok(p)
}

/// Adds a set link once, if it is one.
pub fn add_set(sets: &mut Vec<String>, link: &str) {
    let Some(u) = canonical(link) else { return };
    let segs = segments(&u);
    if segs.len() == 3 && segs[1] == "sets" && !sets.iter().any(|s| s == u.as_str()) {
        sets.push(u.to_string());
    }
}

/// A track's cover from its own page, for tracks a profile lists without one.
pub async fn artwork_of(c: &reqwest::Client, track: &str) -> Option<String> {
    let (_, t) = link(c, track).await.ok()?;
    t.into_iter().next()?.artwork_url
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page_with(entries: &str, body: &str) -> String {
        format!("<html><body>{body}<script>window.__sc_hydration = {entries};</script></body></html>")
    }

    #[test]
    fn reads_a_track_page() {
        let html = page_with(
            r#"[{"hydratable":"user","data":{"username":"Disintegrated"}},{"hydratable":"sound","data":{"title":"Erik Burka - Overandout [DD010]","permalink_url":"https://soundcloud.com/d/erik","artwork_url":"https://i1.sndcdn.com/artworks-x-large.jpg","duration":325000,"genre":"Techno","release_date":"2025-04-28T00:00:00Z","user":{"username":"Disintegrated"}}}]"#,
            "",
        );
        let (name, t) = from_page(&html).unwrap();
        assert_eq!(name, "Erik Burka - Overandout [DD010]");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].tags.artist, "Erik Burka");
        assert_eq!(t[0].tags.title, "Overandout");
        assert_eq!(t[0].tags.genre, "Techno");
        assert_eq!(t[0].tags.year, Some(2025));
        assert_eq!(t[0].duration, Some(325.0));
        assert_eq!(t[0].artwork_url.as_deref(), Some("https://i1.sndcdn.com/artworks-x-t500x500.jpg"));
    }

    #[test]
    fn reads_a_set_page_and_fills_bare_tracks_from_the_page_list() {
        let body = r#"<article itemscope itemtype="http://schema.org/MusicRecording"><h2 itemprop="name"><a itemprop="url" href="/u/one">One</a></h2><meta itemprop="duration" content="PT00H05M00S" /></article>
<article itemscope itemtype="http://schema.org/MusicRecording"><h2 itemprop="name"><a itemprop="url" href="/u/two">Kjinn - Two &amp; More</a></h2><meta itemprop="duration" content="PT00H06M30S" /><meta itemprop="genre" content="House" /></article>"#;
        let html = page_with(
            r#"[{"hydratable":"playlist","data":{"title":"Club Recordings","artwork_url":"https://i1.sndcdn.com/artworks-set-large.jpg","tracks":[{"title":"One","permalink_url":"https://soundcloud.com/u/one","duration":300000,"artwork_url":null,"user":{"username":"U"}},{"id":2,"kind":"track"}]}}]"#,
            body,
        );
        let (name, t) = from_page(&html).unwrap();
        assert_eq!(name, "Club Recordings");
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].artwork_url.as_deref(), Some("https://i1.sndcdn.com/artworks-set-t500x500.jpg"));
        assert_eq!((t[1].tags.artist.as_str(), t[1].tags.title.as_str()), ("Kjinn", "Two & More"));
        assert_eq!(t[1].url.as_deref(), Some("https://soundcloud.com/u/two"));
        assert_eq!(t[1].duration, Some(390.0));
        assert_eq!(t[1].tags.genre, "House");
    }

    #[test]
    fn a_page_without_data_is_not_found() {
        assert!(from_page(&page_with(r#"[{"hydratable":"user","data":{"username":"x"}}]"#, "")).unwrap_err().contains("can’t find"));
        assert!(from_page("<html></html>").is_err());
    }

    #[test]
    fn reads_page_lists() {
        let html = r#"<article class="audible" itemscope itemtype="http://schema.org/MusicPlaylist" itemprop="track">
          <h2 itemprop="name"><a itemprop="url" href="/d/sets/live-recordings">Club Recordings</a>
by <a href="/d">D</a></h2><time pubdate>2024-07-25T16:40:28Z</time>
          <meta itemprop="duration" content="PT06H56M16S" /></article>"#;
        let items = page_items(html, "MusicPlaylist");
        assert_eq!(items, vec![PageItem { title: "Club Recordings".into(), path: "/d/sets/live-recordings".into(), duration: Some(6.0 * 3600.0 + 56.0 * 60.0 + 16.0), genre: String::new() }]);
        assert!(page_items(html, "MusicRecording").is_empty());
    }

    #[test]
    fn knows_links() {
        assert_eq!(profile_of("https://m.soundcloud.com/disintegratedd/sets/x?si=1").as_deref(), Some("https://soundcloud.com/disintegratedd"));
        assert_eq!(profile_of("soundcloud.com/x").as_deref(), Some("https://soundcloud.com/x"));
        assert_eq!(profile_of("https://example.com/x"), None);
        assert_eq!(profile_of("https://soundcloud.com/discover"), None);
        let mut sets = vec![];
        add_set(&mut sets, "https://www.soundcloud.com/d/sets/a/");
        add_set(&mut sets, "https://soundcloud.com/d/sets/a?in=x");
        add_set(&mut sets, "https://soundcloud.com/d/track");
        assert_eq!(sets, vec!["https://soundcloud.com/d/sets/a".to_string()]);
        assert_eq!(iso_duration("PT00H05M25S"), Some(325.0));
        assert_eq!(iso_duration("nonsense"), None);
    }


    /// Reads real pages on soundcloud.com: `cargo test -p deckprep-core soundcloud -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn reads_live_pages() {
        let c = crate::metadata::client();
        let (name, t) = link(&c, "https://soundcloud.com/disintegratedd/sets/live-recordings").await.unwrap();
        assert!(!name.is_empty() && !t.is_empty());
        let (_, t) = link(&c, "https://soundcloud.com/disintegratedd/isaiah-b2b-dylan-fogarty").await.unwrap();
        assert!(t[0].artwork_url.is_some());
        let p = profile(&c, "https://soundcloud.com/disintegratedd").await.unwrap();
        assert!(!p.tracks.is_empty() && !p.sets.is_empty());
        assert!(link(&c, "https://soundcloud.com/disintegratedd/sets/no-such-set-xyz").await.is_err());
        // The Import path with no sign-in, app or helper.
        let (_, t) = crate::metadata::import_playlist(&c, "https://soundcloud.com/disintegratedd/sets/live-recordings", &Default::default()).await.unwrap();
        assert!(!t.is_empty());
        let e = crate::metadata::import_playlist(&c, "https://soundcloud.com/disintegratedd/sets/no-such-set-xyz", &Default::default()).await.unwrap_err();
        assert!(e.contains("can’t find"), "{e}");
        println!("{} tracks, sets {:?}, first {:?}", p.tracks.len(), p.sets, p.tracks[0].tags);
    }

}
