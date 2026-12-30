//! One-click sign-in for services: the browser opens the service's own sign-in page,
//! and the service sends the browser back to a one-time page on this computer
//! (127.0.0.1), which hands the app a code. No key to copy, nothing typed into the app.

use base64::Engine;
use sha2::Digest;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// The port the services send the browser back to. Fixed, because some services
/// (Spotify) only accept a redirect address that was registered in advance.
pub const PORT: u16 = 43117;
pub const REDIRECT: &str = "http://127.0.0.1:43117/callback";
const WAIT_SECS: u64 = 300;

/// A PKCE pair: the secret verifier and its S256 challenge.
pub fn pkce() -> (String, String) {
    let verifier = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

/// Waits for the service to send the browser back, and returns the `code` it carries.
/// `open` opens the sign-in page once the app is listening.
pub async fn wait_for_code(open: impl FnOnce() -> Result<(), String>, state: Option<&str>) -> Result<String, String> {
    wait_for_reply(open, state).await.map(|q| q.get("code").cloned().unwrap_or_default())
}

/// The same, returning every parameter of the reply (some services send more than the code).
pub async fn wait_for_reply(open: impl FnOnce() -> Result<(), String>, state: Option<&str>) -> Result<std::collections::HashMap<String, String>, String> {
    let listener = TcpListener::bind(("127.0.0.1", PORT))
        .await
        .map_err(|_| format!("Another app is using port {PORT}, which sign-in needs. Close it and try again."))?;
    open()?;
    let wait = async {
        loop {
            let (mut sock, _) = listener.accept().await.map_err(|e| e.to_string())?;
            let mut buf = vec![0u8; 8192];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let line = req.lines().next().unwrap_or("");
            let target = line.split_whitespace().nth(1).unwrap_or("");
            if !target.starts_with("/callback") {
                let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                continue;
            }
            let url = url::Url::parse(&format!("http://127.0.0.1{target}")).map_err(|e| e.to_string())?;
            let get = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.to_string());
            let result = match (get("code"), get("error")) {
                (_, Some(err)) => Err(if err == "access_denied" { "Sign-in was cancelled.".to_string() } else { format!("The service said: {err}") }),
                (Some(_), None) if state.is_none() || get("state").as_deref() == state => Ok(url.query_pairs().map(|(k, v)| (k.to_string(), v.to_string())).collect::<std::collections::HashMap<_, _>>()),
                (Some(_), None) => Err("The sign-in reply didn’t match. Try again.".to_string()),
                (None, None) => Err("The sign-in reply had no code. Try again.".to_string()),
            };
            let (title, text) = match &result {
                Ok(_) => ("Connected", "You’re signed in. You can close this tab and go back to Deckprep."),
                Err(_) => ("Not connected", "Sign-in didn’t finish. Go back to Deckprep to try again."),
            };
            let page = format!("<!doctype html><meta charset=utf-8><title>{title}</title><body style=\"font:15px -apple-system,system-ui,sans-serif;display:grid;place-items:center;height:90vh;color:#333\"><div style=\"text-align:center\"><h1 style=\"font-size:22px\">{title}</h1><p>{text}</p></div>");
            let _ = sock
                .write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len()).as_bytes())
                .await;
            return result;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(WAIT_SECS), wait).await.map_err(|_| "Sign-in timed out. Try again.".to_string())?
}

/// OpenRouter: any app may ask for a key this way, no registration needed. Returns the
/// user's new key (keep it in the keychain).
pub async fn openrouter(open: impl FnOnce(&str) -> Result<(), String>) -> Result<String, String> {
    let (verifier, challenge) = pkce();
    let url = format!("https://openrouter.ai/auth?callback_url={}&code_challenge={challenge}&code_challenge_method=S256", urlencode(REDIRECT));
    let code = wait_for_code(|| open(&url), None).await?;
    #[derive(serde::Deserialize)]
    struct Reply {
        key: String,
    }
    let res = reqwest::Client::new()
        .post("https://openrouter.ai/api/v1/auth/keys")
        .json(&serde_json::json!({ "code": code, "code_verifier": verifier, "code_challenge_method": "S256" }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("OpenRouter refused the sign-in ({}).", res.status()));
    }
    Ok(res.json::<Reply>().await.map_err(|e| e.to_string())?.key)
}

/// Deckprep's app at Spotify. A client ID is public: with PKCE no secret ships in the app.
pub const SPOTIFY_CLIENT_ID: &str = "164656c770c7495a8aac46493d5038df";
const SPOTIFY_SCOPES: &str = "playlist-read-private playlist-read-collaborative";

#[derive(serde::Deserialize)]
struct SpotifyTokens {
    access_token: String,
    refresh_token: Option<String>,
}

async fn spotify_tokens(form: &[(&str, &str)]) -> Result<SpotifyTokens, String> {
    let res = reqwest::Client::new().post("https://accounts.spotify.com/api/token").form(form).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(if res.status() == reqwest::StatusCode::BAD_REQUEST {
            "Spotify signed you out. Sign in again in Settings → Services.".into()
        } else {
            format!("Spotify refused the sign-in ({}).", res.status())
        });
    }
    res.json().await.map_err(|e| e.to_string())
}

/// Spotify: sign in in the browser, so your own (and private) playlists can be read.
/// Returns the refresh token (keep it in the keychain).
pub async fn spotify(open: impl FnOnce(&str) -> Result<(), String>) -> Result<String, String> {
    let (verifier, challenge) = pkce();
    let state = uuid::Uuid::new_v4().simple().to_string();
    let url = format!(
        "https://accounts.spotify.com/authorize?response_type=code&client_id={SPOTIFY_CLIENT_ID}&scope={}&redirect_uri={}&state={state}&code_challenge_method=S256&code_challenge={challenge}",
        urlencode(SPOTIFY_SCOPES),
        urlencode(REDIRECT)
    );
    let code = wait_for_code(|| open(&url), Some(&state)).await?;
    let t = spotify_tokens(&[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", REDIRECT), ("client_id", SPOTIFY_CLIENT_ID), ("code_verifier", &verifier)]).await?;
    t.refresh_token.ok_or_else(|| "Spotify sent no refresh token. Try again.".into())
}

/// A fresh access token from the saved refresh token, and the new refresh token when
/// Spotify replaced it (save that one instead).
pub async fn spotify_access(refresh: &str) -> Result<(String, Option<String>), String> {
    let t = spotify_tokens(&[("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", SPOTIFY_CLIENT_ID)]).await?;
    Ok((t.access_token, t.refresh_token.filter(|r| r != refresh)))
}

/// Deckprep's sign-in helper (worker/ in this repo): it adds the SoundCloud client secret,
/// which can't ship in an open-source app. Empty until it is deployed;
/// DECKPREP_AUTH_URL overrides it for testing.
pub const AUTH_WORKER: &str = "";

fn auth_worker() -> Result<String, String> {
    let url = std::env::var("DECKPREP_AUTH_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| AUTH_WORKER.to_string());
    if url.is_empty() {
        return Err("SoundCloud sign-in isn't set up in this version of Deckprep yet.".into());
    }
    Ok(url.trim_end_matches('/').to_string())
}

/// Whether this build can sign in to SoundCloud (and import public links without your own app).
pub fn soundcloud_ready() -> bool {
    auth_worker().is_ok()
}

#[derive(serde::Deserialize)]
struct SoundCloudTokens {
    access_token: String,
    refresh_token: Option<String>,
}

async fn soundcloud_tokens(body: serde_json::Value) -> Result<SoundCloudTokens, String> {
    let res = reqwest::Client::new().post(format!("{}/soundcloud/token", auth_worker()?)).json(&body).send().await.map_err(|e| e.to_string())?;
    if res.status() == reqwest::StatusCode::BAD_REQUEST {
        return Err("SoundCloud signed you out. Sign in again in Settings → Services.".into());
    }
    if !res.status().is_success() {
        return Err(format!("SoundCloud sign-in isn't available right now ({}).", res.status()));
    }
    res.json().await.map_err(|e| e.to_string())
}

/// SoundCloud: sign in in the browser (PKCE); the helper adds the secret to the code.
/// Returns the refresh token (keep it in the keychain).
pub async fn soundcloud(open: impl FnOnce(&str) -> Result<(), String>) -> Result<String, String> {
    let worker = auth_worker()?;
    let v: serde_json::Value = reqwest::get(format!("{worker}/soundcloud/client")).await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let client = v["client_id"].as_str().filter(|c| !c.is_empty()).ok_or("SoundCloud sign-in isn't available right now.")?.to_string();
    let (verifier, challenge) = pkce();
    let state = uuid::Uuid::new_v4().simple().to_string();
    let url = format!(
        "https://secure.soundcloud.com/authorize?client_id={}&redirect_uri={}&response_type=code&code_challenge={challenge}&code_challenge_method=S256&state={state}",
        urlencode(&client),
        urlencode(REDIRECT)
    );
    let code = wait_for_code(|| open(&url), Some(&state)).await?;
    let t = soundcloud_tokens(serde_json::json!({ "code": code, "code_verifier": verifier })).await?;
    t.refresh_token.ok_or_else(|| "SoundCloud sent no refresh token. Try again.".into())
}

/// A fresh access token from the saved refresh token, and the new refresh token when
/// SoundCloud replaced it (it does on every refresh: save that one instead).
pub async fn soundcloud_access(refresh: &str) -> Result<(String, Option<String>), String> {
    let t = soundcloud_tokens(serde_json::json!({ "refresh_token": refresh })).await?;
    Ok((t.access_token, t.refresh_token.filter(|r| r != refresh)))
}

/// A public SoundCloud link through the helper, without signing in. Playlists come with all tracks.
pub async fn soundcloud_public(link: &str) -> Result<serde_json::Value, String> {
    let mut url = url::Url::parse(&format!("{}/soundcloud/resolve", auth_worker()?)).map_err(|e| e.to_string())?;
    url.query_pairs_mut().append_pair("url", link);
    let res = reqwest::get(url).await.map_err(|e| e.to_string())?;
    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("SoundCloud can't find that link. Is the playlist private?".into());
    }
    if !res.status().is_success() {
        return Err(format!("SoundCloud: {}", res.status()));
    }
    res.json().await.map_err(|e| e.to_string())
}

/// ChatGPT: OpenAI's sign-in for open-source apps, which lets Fix Names run on the user's
/// ChatGPT plan. No client secret: the first sign-in registers Deckprep on its own and
/// OpenAI hands back a client ID, which is kept with the refresh token.
pub const CHATGPT_RESOURCE: &str = "https://api.openai.com/v1";
const CHATGPT_AUTH: &str = "https://auth.openai.com/api/accounts";
const CHATGPT_SCOPES: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";

/// What a ChatGPT sign-in leaves in the keychain (as JSON).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct ChatGptLogin {
    pub client_id: String,
    pub refresh_token: String,
    /// Stable for this install, opaque to OpenAI.
    pub host_id: String,
}

#[derive(serde::Deserialize)]
struct ChatGptTokens {
    access_token: String,
    refresh_token: Option<String>,
    #[serde(default)]
    scope: String,
}

async fn chatgpt_tokens(form: &[(&str, &str)]) -> Result<ChatGptTokens, String> {
    let res = reqwest::Client::new().post(format!("{CHATGPT_AUTH}/oauth/token")).form(form).send().await.map_err(|e| e.to_string())?;
    if res.status().is_client_error() {
        return Err("ChatGPT signed you out. Sign in again in Settings → AI.".into());
    }
    if !res.status().is_success() {
        return Err(format!("ChatGPT sign-in isn't available right now ({}).", res.status()));
    }
    res.json().await.map_err(|e| e.to_string())
}

/// Signs in with ChatGPT in the browser. Pass the earlier login to sign in again with the
/// same registration. Returns the login to keep.
pub async fn chatgpt(open: impl FnOnce(&str) -> Result<(), String>, earlier: Option<ChatGptLogin>) -> Result<ChatGptLogin, String> {
    let host_id = earlier.as_ref().map(|l| l.host_id.clone()).filter(|h| !h.is_empty()).unwrap_or_else(|| format!("urn:uuid:{}", uuid::Uuid::new_v4()));
    let known = earlier.map(|l| l.client_id).filter(|c| !c.is_empty());
    let (verifier, challenge) = pkce();
    let state = uuid::Uuid::new_v4().simple().to_string();
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    let mut url = format!(
        "{CHATGPT_AUTH}/authorize?client_id={}&ext_agent_host_id={}&response_type=code&redirect_uri={}&scope={}&resource={}&state={state}&nonce={nonce}&code_challenge={challenge}&code_challenge_method=S256",
        urlencode(known.as_deref().unwrap_or("dynamic_agent_client")),
        urlencode(&host_id),
        urlencode(REDIRECT),
        urlencode(CHATGPT_SCOPES),
        urlencode(CHATGPT_RESOURCE),
    );
    if known.is_none() {
        url.push_str("&agent_name_hint=Deckprep");
    }
    let reply = wait_for_reply(|| open(&url), Some(&state)).await?;
    let client_id = reply.get("client_id").cloned().or(known).ok_or("ChatGPT didn't register Deckprep. Try again.")?;
    let code = reply.get("code").cloned().unwrap_or_default();
    let t = chatgpt_tokens(&[
        ("grant_type", "authorization_code"),
        ("client_id", &client_id),
        ("code", &code),
        ("code_verifier", &verifier),
        ("redirect_uri", REDIRECT),
        ("resource", CHATGPT_RESOURCE),
    ])
    .await?;
    if !t.scope.split_whitespace().any(|s| s == "chatgpt.tokens.use.direct") {
        return Err("ChatGPT didn't allow Deckprep to use your plan. Plan use needs ChatGPT Plus or Pro.".into());
    }
    let refresh_token = t.refresh_token.ok_or("ChatGPT sent no refresh token. Try again.")?;
    Ok(ChatGptLogin { client_id, refresh_token, host_id })
}

/// A fresh access token. The refresh token changes every time: keep the returned login.
pub async fn chatgpt_access(login: &ChatGptLogin) -> Result<(String, ChatGptLogin), String> {
    let t = chatgpt_tokens(&[
        ("grant_type", "refresh_token"),
        ("client_id", &login.client_id),
        ("refresh_token", &login.refresh_token),
        ("resource", CHATGPT_RESOURCE),
    ])
    .await?;
    let next = ChatGptLogin { refresh_token: t.refresh_token.unwrap_or_else(|| login.refresh_token.clone()), ..login.clone() };
    Ok((t.access_token, next))
}

/// The models this ChatGPT account may use, by slug, in OpenAI's order.
pub async fn chatgpt_models(access: &str) -> Result<Vec<String>, String> {
    let v: serde_json::Value = reqwest::Client::new()
        .get(format!("{CHATGPT_RESOURCE}/models"))
        .bearer_auth(access)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Ok(v["data"]
        .as_array()
        .map(|a| a.iter().filter(|m| m["visibility"].as_str().map_or(true, |x| x == "list")).filter_map(|m| m["slug"].as_str().or(m["id"].as_str()).map(str::to_string)).collect())
        .unwrap_or_default())
}

/// Finds a model server running on this computer: Ollama, then LM Studio.
/// Returns (provider id, first model name).
pub async fn local_ai() -> Option<(&'static str, String)> {
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_millis(800)).build().ok()?;
    for (id, url) in [("ollama", "http://localhost:11434/v1/models"), ("lmstudio", "http://localhost:1234/v1/models")] {
        if let Ok(r) = client.get(url).send().await {
            if let Ok(v) = r.json::<serde_json::Value>().await {
                let model = v["data"].as_array().and_then(|a| a.first()).and_then(|m| m["id"].as_str()).unwrap_or("").to_string();
                return Some((id, model));
            }
        }
    }
    None
}

pub fn urlencode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn pkce_challenge_is_s256_of_the_verifier() {
        let (v, c) = super::pkce();
        assert!(v.len() >= 43);
        assert_eq!(c.len(), 43);
        assert!(!c.contains('=') && !c.contains('+') && !c.contains('/'));
    }
}
