//! Track info and cover art from online catalogues, and playlist import.
//!
//! * Deezer and iTunes: search by artist and title, no key needed.
//! * Spotify playlists: the official Web API with your own client id and
//!   secret, or, without them, the first 100 tracks of the public embed page.
//! * SoundCloud playlists: the official API with your own app's client id
//!   and secret.

use crate::matching;
use crate::model::{Candidate, Playlist, RemoteTrack, Tags, TrackItem};
use serde_json::Value;
use std::time::Duration;

pub const USER_AGENT: &str = concat!("Deckprep/", env!("CARGO_PKG_VERSION"), " (+https://github.com/deckprep/deckprep)");

/// Keys the user brought. Empty strings mean "not set".
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Credentials {
    pub spotify_client_id: String,
    pub spotify_client_secret: String,
    pub soundcloud_client_id: String,
    pub soundcloud_client_secret: String,
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(20))
        .build()
        .expect("http client")
}

async fn get_json(c: &reqwest::Client, url: &str) -> Result<Value, String> {
    let r = c.get(url).send().await.map_err(|e| e.to_string())?;
    let status = r.status();
    let v: Value = r.json().await.map_err(|e| format!("{url}: {e}"))?;
    if !status.is_success() {
        return Err(format!("{status}: {}", v.get("error").map(|e| e.to_string()).unwrap_or_default()));
    }
    Ok(v)
}

fn s(v: &Value, path: &[&str]) -> String {
    let mut cur = v;
    for p in path {
        cur = &cur[*p];
    }
    cur.as_str().unwrap_or_default().trim().to_string()
}

fn year_of(date: &str) -> Option<u16> {
    date.get(..4)?.parse().ok().filter(|y| *y > 1800)
}

/// Compilations make poor sources: the album isn't the artist's own.
fn compilation_penalty(album: &str, album_artist: &str) -> f64 {
    let a = album.to_lowercase();
    let various = album_artist.to_lowercase().contains("various");
    let words = ["hits", "#1", "best of", "greatest", "collection", "compilation", "now that", "essential", "anthems", "classics", "ultimate", "party", "summer", "playlist"];
    if various || words.iter().any(|w| a.contains(w)) { 0.08 } else { 0.0 }
}

// ---------- Deezer ----------

fn deezer_candidate(v: &Value) -> Candidate {
    let tags = Tags {
        title: s(v, &["title"]),
        artist: s(v, &["artist", "name"]),
        album: s(v, &["album", "title"]),
        ..Default::default()
    };
    Candidate {
        source: "deezer".into(),
        tags,
        duration: v["duration"].as_f64(),
        artwork_url: Some(s(v, &["album", "cover_xl"])).filter(|u| !u.is_empty()),
        score: 0.0,
        url: Some(s(v, &["link"])).filter(|u| !u.is_empty()),
    }
}

pub async fn deezer_search(c: &reqwest::Client, artist: &str, title: &str) -> Result<Vec<(u64, Candidate)>, String> {
    let q = if artist.is_empty() { title.to_string() } else { format!("artist:\"{artist}\" track:\"{title}\"") };
    let mut url = url::Url::parse("https://api.deezer.com/search").unwrap();
    url.query_pairs_mut().append_pair("q", &q).append_pair("limit", "8");
    let mut v = get_json(c, url.as_str()).await?;
    if v["data"].as_array().map(|a| a.is_empty()).unwrap_or(true) && !artist.is_empty() {
        // Strict search found nothing: try plain words.
        let mut url = url::Url::parse("https://api.deezer.com/search").unwrap();
        url.query_pairs_mut().append_pair("q", &format!("{artist} {title}")).append_pair("limit", "8");
        v = get_json(c, url.as_str()).await?;
    }
    Ok(v["data"].as_array().cloned().unwrap_or_default().iter().map(|t| (t["id"].as_u64().unwrap_or(0), deezer_candidate(t))).collect())
}

/// Fills in what the search result leaves out: track number, ISRC, year,
/// genre, label and album artist.
pub async fn deezer_details(c: &reqwest::Client, track_id: u64, cand: &mut Candidate) -> Result<(), String> {
    let t = get_json(c, &format!("https://api.deezer.com/track/{track_id}")).await?;
    deezer_fill(c, &t, cand).await
}

async fn deezer_fill(c: &reqwest::Client, t: &Value, cand: &mut Candidate) -> Result<(), String> {
    cand.tags.track_number = t["track_position"].as_u64().map(|n| n as u32).filter(|n| *n > 0);
    cand.tags.disc_number = t["disk_number"].as_u64().map(|n| n as u32).filter(|n| *n > 0);
    cand.tags.isrc = s(t, &["isrc"]);
    cand.tags.year = year_of(&s(t, &["release_date"]));
    let names: Vec<String> = t["contributors"].as_array().map(|a| a.iter().map(|x| s(x, &["name"])).collect()).unwrap_or_default();
    if names.len() > 1 {
        cand.tags.artist = names.join(", ");
    }
    if let Some(album_id) = t["album"]["id"].as_u64() {
        if let Ok(a) = get_json(c, &format!("https://api.deezer.com/album/{album_id}")).await {
            cand.tags.album_artist = s(&a, &["artist", "name"]);
            cand.tags.label = s(&a, &["label"]);
            cand.tags.genre = a["genres"]["data"].as_array().and_then(|g| g.first()).map(|g| s(g, &["name"])).unwrap_or_default();
            if cand.tags.year.is_none() {
                cand.tags.year = year_of(&s(&a, &["release_date"]));
            }
        }
    }
    Ok(())
}

pub async fn deezer_by_isrc(c: &reqwest::Client, isrc: &str) -> Result<Candidate, String> {
    let t = get_json(c, &format!("https://api.deezer.com/track/isrc:{isrc}")).await?;
    if t.get("error").is_some() || t["id"].is_null() {
        return Err("not on Deezer".into());
    }
    let mut cand = deezer_candidate(&t);
    deezer_fill(c, &t, &mut cand).await?;
    Ok(cand)
}

// ---------- iTunes ----------

pub async fn itunes_search(c: &reqwest::Client, artist: &str, title: &str) -> Result<Vec<Candidate>, String> {
    let mut url = url::Url::parse("https://itunes.apple.com/search").unwrap();
    url.query_pairs_mut().append_pair("term", &format!("{artist} {title}")).append_pair("entity", "song").append_pair("limit", "8");
    let v = get_json(c, url.as_str()).await?;
    Ok(v["results"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|t| Candidate {
            source: "itunes".into(),
            tags: Tags {
                title: s(t, &["trackName"]),
                artist: s(t, &["artistName"]),
                album_artist: s(t, &["collectionArtistName"]),
                album: s(t, &["collectionName"]),
                track_number: t["trackNumber"].as_u64().map(|n| n as u32),
                disc_number: t["discNumber"].as_u64().map(|n| n as u32),
                genre: s(t, &["primaryGenreName"]),
                year: year_of(&s(t, &["releaseDate"])),
                ..Default::default()
            },
            duration: t["trackTimeMillis"].as_f64().map(|ms| ms / 1000.0),
            // The 100 px URL serves any size asked for.
            artwork_url: Some(s(t, &["artworkUrl100"]).replace("100x100bb", "1400x1400bb")).filter(|u| !u.is_empty()),
            score: 0.0,
            url: Some(s(t, &["trackViewUrl"])).filter(|u| !u.is_empty()),
        })
        .collect())
}

// ---------- Looking a track up ----------

/// What to search for: the proposed tags, or names guessed from the file.
fn query_of(t: &TrackItem) -> (String, String) {
    let (fa, ft) = crate::tags::parse_file_name(&t.file_name);
    let title = if t.proposed.title.is_empty() { ft } else { t.proposed.title.clone() };
    let artist = if t.proposed.artist.is_empty() { fa } else { t.proposed.artist.clone() };
    (artist, title)
}

/// Searches Deezer and iTunes for a track and returns the candidates, best
/// first. The best Deezer hit gets its details filled in.
pub async fn lookup(c: &reqwest::Client, t: &TrackItem) -> Result<Vec<Candidate>, String> {
    let (artist, title) = query_of(t);
    if title.is_empty() {
        return Ok(vec![]);
    }
    let local = Tags { artist: artist.clone(), title: title.clone(), ..Default::default() };
    let duration = (t.info.duration > 0.0).then_some(t.info.duration);
    let (dz, it) = tokio::join!(deezer_search(c, &artist, &title), itunes_search(c, &artist, &title));
    let mut dz = dz.unwrap_or_default();
    // The name order in the file may be the other way round.
    if dz.is_empty() && !artist.is_empty() {
        dz = deezer_search(c, &title, &artist).await.unwrap_or_default();
    }
    let mut all: Vec<(Option<u64>, Candidate)> = dz.into_iter().map(|(i, c)| (Some(i), c)).chain(it.unwrap_or_default().into_iter().map(|c| (None, c))).collect();
    for (_, cand) in &mut all {
        cand.score = (matching::score(&local, duration, &cand.tags, cand.duration) - compilation_penalty(&cand.tags.album, &cand.tags.album_artist)).clamp(0.0, 1.0);
    }
    all.sort_by(|a, b| b.1.score.partial_cmp(&a.1.score).unwrap_or(std::cmp::Ordering::Equal));
    all.truncate(6);
    if let Some((Some(id), best)) = all.iter_mut().find(|(i, _)| i.is_some()) {
        let _ = deezer_details(c, *id, best).await;
    }
    // iTunes has better genres than Deezer's broad ones: lend the best iTunes
    // genre to Deezer hits of the same track.
    let it_genre = all.iter().find(|(_, c)| c.source == "itunes" && c.score > 0.8).map(|(_, c)| c.tags.genre.clone());
    let mut out: Vec<Candidate> = all.into_iter().map(|(_, c)| c).collect();
    if let Some(g) = it_genre.filter(|g| !g.is_empty()) {
        for cand in out.iter_mut().filter(|c| c.source == "deezer" && c.score > 0.8) {
            cand.tags.genre = g.clone();
        }
    }
    Ok(out)
}

/// Copies a candidate's info into the tags to be written. Tempo and key
/// stay as analysed; empty fields in the candidate leave ours alone.
pub fn apply_candidate(proposed: &mut Tags, c: &Candidate) {
    let t = &c.tags;
    let take = |ours: &mut String, theirs: &String| {
        if !theirs.trim().is_empty() {
            *ours = theirs.trim().to_string();
        }
    };
    take(&mut proposed.title, &t.title);
    take(&mut proposed.artist, &t.artist);
    take(&mut proposed.album_artist, &t.album_artist);
    take(&mut proposed.album, &t.album);
    take(&mut proposed.genre, &t.genre);
    take(&mut proposed.label, &t.label);
    take(&mut proposed.isrc, &t.isrc);
    take(&mut proposed.remixer, &t.remixer);
    if t.track_number.is_some() {
        proposed.track_number = t.track_number;
    }
    if t.disc_number.is_some() {
        proposed.disc_number = t.disc_number;
    }
    if t.year.is_some() {
        proposed.year = t.year;
    }
    if proposed.album_artist.is_empty() {
        proposed.album_artist = proposed.artist.clone();
    }
}

// ---------- Playlists ----------

/// Spotify, Deezer or SoundCloud, from a playlist (or album) link.
pub async fn import_playlist(c: &reqwest::Client, link: &str, creds: &Credentials) -> Result<(String, Vec<RemoteTrack>), String> {
    let u = url::Url::parse(link.trim()).map_err(|_| "That isn't a link".to_string())?;
    let host = u.host_str().unwrap_or_default();
    if host.ends_with("spotify.com") {
        let segs: Vec<&str> = u.path_segments().map(|s| s.filter(|p| !p.is_empty() && !p.starts_with("intl-")).collect()).unwrap_or_default();
        let (kind, id) = match segs.as_slice() {
            [k, id, ..] if *k == "playlist" || *k == "album" => (*k, *id),
            _ => return Err("Paste a Spotify playlist or album link".into()),
        };
        if !creds.spotify_client_id.is_empty() && !creds.spotify_client_secret.is_empty() {
            return spotify_api(c, kind, id, creds).await;
        }
        return spotify_embed(c, kind, id).await;
    }
    if host.ends_with("soundcloud.com") {
        if creds.soundcloud_client_id.is_empty() || creds.soundcloud_client_secret.is_empty() {
            return Err("SoundCloud needs your own API app. Add its client ID and secret in Settings → Services.".into());
        }
        return soundcloud(c, link, creds).await;
    }
    if host.ends_with("deezer.com") {
        let segs: Vec<&str> = u.path_segments().map(|s| s.filter(|p| !p.is_empty()).collect()).unwrap_or_default();
        let pos = segs.iter().position(|p| *p == "playlist" || *p == "album").ok_or("Paste a Deezer playlist or album link")?;
        let id = segs.get(pos + 1).ok_or("Paste a Deezer playlist or album link")?;
        return deezer_playlist(c, segs[pos], id).await;
    }
    Err("Paste a Spotify, Deezer or SoundCloud link".into())
}

/// A public Deezer playlist or album: no account needed.
async fn deezer_playlist(c: &reqwest::Client, kind: &str, id: &str) -> Result<(String, Vec<RemoteTrack>), String> {
    let head = get_json(c, &format!("https://api.deezer.com/{kind}/{id}")).await?;
    if head.get("error").is_some() {
        return Err("Deezer couldn’t find that playlist. Is it public?".into());
    }
    let name = s(&head, &["title"]);
    let album_cover = s(&head, &["cover_xl"]);
    let mut next = Some(format!("https://api.deezer.com/{kind}/{id}/tracks?limit=100"));
    let mut out = vec![];
    while let Some(url) = next.take() {
        let page = get_json(c, &url).await?;
        for t in page["data"].as_array().cloned().unwrap_or_default() {
            let mut cand = deezer_candidate(&t);
            if cand.artwork_url.is_none() && !album_cover.is_empty() {
                cand.artwork_url = Some(album_cover.clone());
            }
            if kind == "album" {
                cand.tags.album = name.clone();
            }
            out.push(RemoteTrack { source: "deezer".into(), tags: cand.tags, duration: cand.duration, artwork_url: cand.artwork_url, url: cand.url });
        }
        next = page["next"].as_str().map(String::from);
        if out.len() > 5000 {
            break;
        }
    }
    Ok((name, out))
}

async fn spotify_token(c: &reqwest::Client, creds: &Credentials) -> Result<String, String> {
    let r = c
        .post("https://accounts.spotify.com/api/token")
        .basic_auth(&creds.spotify_client_id, Some(&creds.spotify_client_secret))
        .form(&[("grant_type", "client_credentials")])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    v["access_token"].as_str().map(str::to_string).ok_or_else(|| "Spotify didn't accept the client ID and secret".into())
}

fn spotify_track(t: &Value, album: Option<&Value>) -> RemoteTrack {
    let album = album.unwrap_or(&t["album"]);
    let join = |v: &Value| v.as_array().map(|a| a.iter().map(|x| s(x, &["name"])).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    RemoteTrack {
        source: "spotify".into(),
        tags: Tags {
            title: s(t, &["name"]),
            artist: join(&t["artists"]),
            album_artist: join(&album["artists"]),
            album: s(album, &["name"]),
            track_number: t["track_number"].as_u64().map(|n| n as u32),
            disc_number: t["disc_number"].as_u64().map(|n| n as u32),
            year: year_of(&s(album, &["release_date"])),
            label: s(album, &["label"]),
            isrc: s(t, &["external_ids", "isrc"]),
            ..Default::default()
        },
        duration: t["duration_ms"].as_f64().map(|ms| ms / 1000.0),
        artwork_url: album["images"].as_array().and_then(|i| i.first()).map(|i| s(i, &["url"])),
        url: Some(s(t, &["external_urls", "spotify"])).filter(|u| !u.is_empty()),
    }
}

async fn spotify_api(c: &reqwest::Client, kind: &str, id: &str, creds: &Credentials) -> Result<(String, Vec<RemoteTrack>), String> {
    let token = spotify_token(c, creds).await?;
    let get = |url: String| {
        let token = token.clone();
        async move {
            let r = c.get(&url).bearer_auth(token).send().await.map_err(|e| e.to_string())?;
            let status = r.status();
            let v: Value = r.json().await.map_err(|e| e.to_string())?;
            if !status.is_success() {
                return Err(format!("Spotify: {}", s(&v, &["error", "message"])));
            }
            Ok::<Value, String>(v)
        }
    };
    let head = get(format!("https://api.spotify.com/v1/{kind}s/{id}")).await?;
    let name = s(&head, &["name"]);
    let mut out = vec![];
    let mut page = head["tracks"].clone();
    loop {
        for item in page["items"].as_array().cloned().unwrap_or_default() {
            if kind == "album" {
                out.push(spotify_track(&item, Some(&head)));
            } else if item["track"].is_object() {
                out.push(spotify_track(&item["track"], None));
            }
        }
        match page["next"].as_str() {
            Some(next) => page = get(next.to_string()).await?,
            None => break,
        }
    }
    Ok((name, out))
}

/// The public embed page lists up to 100 tracks with title, artists and length.
async fn spotify_embed(c: &reqwest::Client, kind: &str, id: &str) -> Result<(String, Vec<RemoteTrack>), String> {
    let html = c
        .get(format!("https://open.spotify.com/embed/{kind}/{id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;
    let re = regex::Regex::new(r#"(?s)<script id="__NEXT_DATA__" type="application/json">(.*?)</script>"#).unwrap();
    let json = re.captures(&html).and_then(|m| m.get(1)).ok_or("Couldn't read that Spotify page. Add a Spotify client ID and secret in Settings → Services to import through the API.")?;
    let v: Value = serde_json::from_str(json.as_str()).map_err(|e| e.to_string())?;
    let e = &v["props"]["pageProps"]["state"]["data"]["entity"];
    let name = s(e, &["name"]);
    let cover = e["coverArt"]["sources"].as_array().and_then(|a| a.first()).map(|x| s(x, &["url"]));
    let tracks = e["trackList"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|t| RemoteTrack {
            source: "spotify".into(),
            tags: Tags {
                title: s(t, &["title"]),
                artist: s(t, &["subtitle"]).replace('\u{a0}', " "),
                album: if kind == "album" { name.clone() } else { String::new() },
                ..Default::default()
            },
            duration: t["duration"].as_f64().map(|ms| ms / 1000.0),
            artwork_url: if kind == "album" { cover.clone() } else { None },
            url: s(t, &["uri"]).strip_prefix("spotify:track:").map(|id| format!("https://open.spotify.com/track/{id}")),
        })
        .collect();
    Ok((name, tracks))
}

async fn soundcloud(c: &reqwest::Client, link: &str, creds: &Credentials) -> Result<(String, Vec<RemoteTrack>), String> {
    let r = c
        .post("https://secure.soundcloud.com/oauth/token")
        .basic_auth(&creds.soundcloud_client_id, Some(&creds.soundcloud_client_secret))
        .form(&[("grant_type", "client_credentials")])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    let token = v["access_token"].as_str().ok_or("SoundCloud didn't accept the client ID and secret")?.to_string();
    let mut url = url::Url::parse("https://api.soundcloud.com/resolve").unwrap();
    url.query_pairs_mut().append_pair("url", link);
    let r = c.get(url).header("Authorization", format!("OAuth {token}")).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("SoundCloud: {}", r.status()));
    }
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    let name = s(&v, &["title"]);
    let list = if v["kind"] == "track" { vec![v.clone()] } else { v["tracks"].as_array().cloned().unwrap_or_default() };
    let tracks = list
        .iter()
        .map(|t| {
            let meta = &t["publisher_metadata"];
            let artist = Some(s(meta, &["artist"])).filter(|a| !a.is_empty()).unwrap_or_else(|| s(t, &["user", "username"]));
            RemoteTrack {
                source: "soundcloud".into(),
                tags: Tags {
                    title: s(t, &["title"]),
                    artist,
                    album: Some(s(meta, &["album_title"])).filter(|a| !a.is_empty()).unwrap_or_else(|| s(meta, &["release_title"])),
                    genre: s(t, &["genre"]),
                    label: s(t, &["label_name"]),
                    isrc: s(meta, &["isrc"]),
                    year: year_of(&s(t, &["release_date"])).or_else(|| year_of(&s(t, &["created_at"]))),
                    ..Default::default()
                },
                duration: t["duration"].as_f64().map(|ms| ms / 1000.0),
                artwork_url: Some(s(t, &["artwork_url"]).replace("-large.", "-t500x500.")).filter(|u| !u.is_empty()),
                url: Some(s(t, &["permalink_url"])).filter(|u| !u.is_empty()),
            }
        })
        .collect();
    Ok((name, tracks))
}

/// Pairs a playlist's tracks with local files. Each matched file gets the
/// remote track as its top candidate; unmatched remote tracks are listed as
/// missing.
pub fn match_playlist(name: &str, source: &str, link: &str, remote: Vec<RemoteTrack>, tracks: &mut [TrackItem]) -> Playlist {
    let mut ids = vec![];
    let mut missing = vec![];
    let mut taken = std::collections::HashSet::new();
    for r in remote {
        let best = tracks
            .iter()
            .enumerate()
            .filter(|(i, _)| !taken.contains(i))
            .map(|(i, t)| {
                let (fa, ft) = crate::tags::parse_file_name(&t.file_name);
                let by_tags = matching::score(&t.proposed, Some(t.info.duration), &r.tags, r.duration);
                let by_name = matching::score(&Tags { artist: fa, title: ft, ..Default::default() }, Some(t.info.duration), &r.tags, r.duration);
                (i, by_tags.max(by_name))
            })
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        match best {
            Some((i, score)) if score >= 0.72 => {
                taken.insert(i);
                let t = &mut tracks[i];
                ids.push(t.id.clone());
                let cand = Candidate { source: r.source.clone(), tags: r.tags.clone(), duration: r.duration, artwork_url: r.artwork_url.clone(), score, url: r.url.clone() };
                t.candidates.retain(|c| !(c.source == cand.source && c.url == cand.url));
                t.candidates.insert(0, cand);
            }
            _ => missing.push(r),
        }
    }
    Playlist { id: format!("{source}:{link}"), name: name.to_string(), source: source.to_string(), url: Some(link.to_string()), track_ids: ids, missing }
}
