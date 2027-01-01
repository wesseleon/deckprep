//! Optional, bring-your-own-AI help for the cases matching can't settle:
//! file names such as "track03_final_MASTER (bootleg).mp3" that no
//! catalogue finds. Claude reads the names (never the audio) and suggests
//! artist, title and mix. Claude goes through the Anthropic SDK; ChatGPT,
//! Gemini, Mistral, Ollama, LM Studio and any other OpenAI-compatible server
//! go through the chat completions API. Nothing is sent unless the user sets
//! one up and asks for it.
//!
//! For SoundCloud it also finds a profile's sets: SoundCloud's pages list
//! only a few of them, so Claude looks the rest up with web search, limited
//! to soundcloud.com. Other providers have no web access here, so the
//! lookup uses only the sets the pages list.

use anthropic::types::messages::{EffortLevel, MessageCreateParams, MessageParam, OutputConfig, WebSearchTool20260318};
use anthropic::Client;

pub const DEFAULT_MODEL: &str = "claude-opus-5-6";

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Guess {
    /// Index of the file in the request.
    pub index: u32,
    pub artist: String,
    pub title: String,
    /// "Extended Mix", "Bootleg", "" when none.
    pub mix: String,
    /// A DJ genre if the name gives it away, else "".
    pub genre: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct Guesses {
    pub tracks: Vec<Guess>,
}

/// One file to name: its file name, folder and whatever tags it has.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Item {
    pub file_name: String,
    pub folder: String,
    pub artist: String,
    pub title: String,
}

const PROMPT: &str = "You help a DJ tidy the tags of audio files before they go on a USB stick for CDJs. \
For each file below, work out the track's artist, title and mix name from its file name, folder and any tags it already has. \
File names come in many shapes: \"Artist - Title\", \"Title - Artist\", leading track numbers, underscores, words such as \
\"final\", \"master\", \"320\" or download-site names that are not part of the title. Put remix, edit, bootleg or extended \
information in `mix` and keep it out of `title`. Use the artist's usual capitalisation. If a field can't be told from the \
name, leave it empty rather than guessing. Only fill `genre` when the name or folder states one. Return one entry per file, \
with the file's index.";

/// Which AI to ask.
#[derive(Debug, Clone, Default)]
pub struct Provider {
    /// "claude", or anything else for an OpenAI-compatible server.
    pub kind: String,
    pub api_key: String,
    pub model: String,
    /// For OpenAI-compatible servers, e.g. "https://api.mistral.ai/v1".
    pub base_url: String,
}

/// Asks the chosen AI for artist / title / mix for up to 50 files at a time.
pub async fn guess(p: &Provider, items: &[Item]) -> Result<Vec<Guess>, String> {
    if p.kind == "claude" || p.kind.is_empty() {
        return guess_names(&p.api_key, &p.model, items).await;
    }
    if p.base_url.trim().is_empty() {
        return Err("Add the server address in Settings → AI".into());
    }
    if p.model.trim().is_empty() {
        return Err("Add a model name in Settings → AI".into());
    }
    if p.kind == "chatgpt" {
        return guess_responses(p, items).await;
    }
    let local = p.base_url.contains("localhost") || p.base_url.contains("127.0.0.1");
    if p.api_key.trim().is_empty() && !local {
        return Err("Add an API key in Settings → AI to use this".into());
    }
    let client = reqwest::Client::new();
    let url = format!("{}/chat/completions", p.base_url.trim().trim_end_matches('/'));
    let mut out = vec![];
    for (chunk_no, chunk) in items.chunks(50).enumerate() {
        let text = format!(
            "{PROMPT}\n\nAnswer with JSON only, in this shape: {{\"tracks\": [{{\"index\": 0, \"artist\": \"\", \"title\": \"\", \"mix\": \"\", \"genre\": \"\"}}]}}\n\n<files>\n{}\n</files>",
            files_json(chunk_no, chunk)
        );
        let mut req = client.post(&url).json(&serde_json::json!({
            "model": p.model.trim(),
            "messages": [{ "role": "user", "content": text }],
        }));
        if !p.api_key.trim().is_empty() {
            req = req.bearer_auth(p.api_key.trim());
        }
        let res = req.send().await.map_err(|e| if local { format!("Couldn’t reach {}. Is the server running?", p.base_url) } else { e.to_string() })?;
        let status = res.status();
        let v: serde_json::Value = res.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            let msg = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or("request failed");
            return Err(format!("{}: {msg}", status.as_u16()));
        }
        let content = v["choices"][0]["message"]["content"].as_str().unwrap_or_default();
        out.extend(parse_reply(content)?);
    }
    Ok(out)
}

/// Signed in with ChatGPT: OpenAI's Responses API on the user's plan. It must stream and
/// not store; a reply counts only once `response.completed` arrives.
async fn guess_responses(p: &Provider, items: &[Item]) -> Result<Vec<Guess>, String> {
    if p.model.trim().is_empty() {
        return Err("Pick a model in Settings → AI".into());
    }
    let client = reqwest::Client::new();
    let mut out = vec![];
    for (chunk_no, chunk) in items.chunks(50).enumerate() {
        let body = serde_json::json!({
            "model": p.model.trim(),
            "instructions": PROMPT,
            "input": [{ "role": "user", "content": format!(
                "Answer with JSON only, in this shape: {{\"tracks\": [{{\"index\": 0, \"artist\": \"\", \"title\": \"\", \"mix\": \"\", \"genre\": \"\"}}]}}\n\n<files>\n{}\n</files>",
                files_json(chunk_no, chunk)
            ) }],
            "stream": true,
            "store": false,
        });
        let res = client.post(format!("{}/responses", p.base_url.trim_end_matches('/'))).bearer_auth(p.api_key.trim()).json(&body).send().await.map_err(|e| e.to_string())?;
        let status = res.status();
        let text = res.text().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            return Err(chatgpt_error(v["error"]["code"].as_str().unwrap_or_default(), v["error"]["message"].as_str().unwrap_or("request failed"), status.as_u16()));
        }
        out.extend(parse_reply(&responses_text(&text)?)?);
    }
    Ok(out)
}

/// The text of a streamed Responses reply (server-sent events).
pub fn responses_text(sse: &str) -> Result<String, String> {
    let mut text = String::new();
    for data in sse.lines().filter_map(|l| l.strip_prefix("data:")).map(str::trim) {
        let Ok(ev) = serde_json::from_str::<serde_json::Value>(data) else { continue };
        match ev["type"].as_str().unwrap_or_default() {
            "response.output_text.delta" => text.push_str(ev["delta"].as_str().unwrap_or_default()),
            "response.completed" => return Ok(text),
            "response.failed" | "error" => {
                let e = if ev["response"]["error"].is_object() { &ev["response"]["error"] } else { &ev["error"] };
                return Err(chatgpt_error(e["code"].as_str().unwrap_or_default(), e["message"].as_str().unwrap_or("request failed"), 0));
            }
            _ => {}
        }
    }
    Err("ChatGPT stopped before it finished. Try again.".into())
}

fn chatgpt_error(code: &str, message: &str, status: u16) -> String {
    match code {
        "subscription_sharing_usage_limit_exceeded" => "You've reached the limit for using your ChatGPT plan in apps. Manage usage at chatgpt.com/settings/usage.".into(),
        "subscription_sharing_usage_unavailable" => "Your ChatGPT plan can't be used in apps right now. Manage usage at chatgpt.com/settings/usage.".into(),
        _ if status == 401 => "ChatGPT signed you out. Sign in again in Settings → AI.".into(),
        _ if status > 0 => format!("{status}: {message}"),
        _ => message.to_string(),
    }
}

/// The prompt for one batch, for models this crate doesn't call itself (Apple Intelligence).
pub fn prompt_for(first_index: usize, chunk: &[Item]) -> String {
    let list: Vec<serde_json::Value> = chunk
        .iter()
        .enumerate()
        .map(|(i, it)| serde_json::json!({ "index": first_index + i, "file": it.file_name, "folder": it.folder, "artistTag": it.artist, "titleTag": it.title }))
        .collect();
    format!(
        "{PROMPT}\n\nAnswer with JSON only, in this shape: {{\"tracks\": [{{\"index\": 0, \"artist\": \"\", \"title\": \"\", \"mix\": \"\", \"genre\": \"\"}}]}}\n\n<files>\n{}\n</files>",
        serde_json::to_string(&list).unwrap()
    )
}

/// Reads the guesses out of a model's text reply.
pub fn parse_reply(content: &str) -> Result<Vec<Guess>, String> {
    let json = match (content.find('{'), content.rfind('}')) {
        (Some(a), Some(b)) if b > a => &content[a..=b],
        _ => return Err("The AI didn't return names".into()),
    };
    serde_json::from_str::<Guesses>(json).map(|g| g.tracks).map_err(|e| format!("The AI didn't return names: {e}"))
}

fn files_json(chunk_no: usize, chunk: &[Item]) -> String {
    let list: Vec<serde_json::Value> = chunk
        .iter()
        .enumerate()
        .map(|(i, it)| serde_json::json!({ "index": chunk_no * 50 + i, "file": it.file_name, "folder": it.folder, "artistTag": it.artist, "titleTag": it.title }))
        .collect();
    serde_json::to_string_pretty(&list).unwrap()
}

/// Asks Claude for artist / title / mix for up to 50 files at a time.
pub async fn guess_names(api_key: &str, model: &str, items: &[Item]) -> Result<Vec<Guess>, String> {
    if api_key.trim().is_empty() {
        return Err("Add an Anthropic API key in Settings → AI to use this".into());
    }
    let client = Client::new(api_key.trim()).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for (chunk_no, chunk) in items.chunks(50).enumerate() {
        let text = format!("{PROMPT}\n\n<files>\n{}\n</files>", files_json(chunk_no, chunk));
        let params = MessageCreateParams::new(if model.is_empty() { DEFAULT_MODEL } else { model }, [MessageParam::user(text)], 16000)
            .output_config(OutputConfig::new().effort(EffortLevel::Low));
        let reply = client.messages().parse::<Guesses>(params).await.map_err(|e| e.to_string())?;
        match reply.parsed_output {
            Ok(g) => out.extend(g.tracks),
            Err(e) => return Err(format!("Claude didn't return names: {e}")),
        }
    }
    Ok(out)
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SetLinks {
    /// Links such as "https://soundcloud.com/name/sets/set-name".
    pub sets: Vec<String>,
}

/// The public sets (playlists and albums) of a SoundCloud profile, looked up by Claude
/// with web search on soundcloud.com. Other providers can't search the web here: none.
pub async fn soundcloud_sets(p: &Provider, profile: &str, known: &[String]) -> Result<Vec<String>, String> {
    if !(p.kind == "claude" || p.kind.is_empty()) {
        return Ok(vec![]);
    }
    if p.api_key.trim().is_empty() {
        return Err("Add an Anthropic API key in Settings → AI to use this".into());
    }
    let client = Client::new(p.api_key.trim()).map_err(|e| e.to_string())?;
    let text = format!(
        "List the public sets (playlists and albums) of the SoundCloud profile {profile}. \
Search soundcloud.com for them. Only include links of the form {profile}/sets/<name> that belong to this profile; \
leave out anything you can't find a page for. These are already known: {}.",
        if known.is_empty() { "none".to_string() } else { known.join(", ") }
    );
    let model = if p.model.is_empty() { DEFAULT_MODEL } else { p.model.as_str() };
    let params = MessageCreateParams::new(model, [MessageParam::user(text)], 16000)
        .output_config(OutputConfig::new().effort(EffortLevel::Low))
        .add_tool(WebSearchTool20260318::new().allowed_domains(vec!["soundcloud.com".to_string()]).max_uses(5));
    let reply = client.messages().parse::<SetLinks>(params).await.map_err(|e| e.to_string())?;
    reply.parsed_output.map(|l| l.sets).map_err(|e| format!("Claude didn't return sets: {e}"))
}

#[cfg(test)]
mod responses_tests {
    use super::*;
    #[test]
    fn reads_a_streamed_reply_only_once_completed() {
        let done = "event: x\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"{\\\"tracks\\\": [\"}\n\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"]}\"}\n\ndata: {\"type\":\"response.completed\"}\n";
        assert_eq!(responses_text(done).unwrap(), "{\"tracks\": []}");
        let cut = "data: {\"type\":\"response.output_text.delta\",\"delta\":\"hi\"}\n";
        assert!(responses_text(cut).is_err());
        let limit = "data: {\"type\":\"response.failed\",\"response\":{\"error\":{\"code\":\"subscription_sharing_usage_limit_exceeded\",\"message\":\"x\"}}}\n";
        assert!(responses_text(limit).unwrap_err().contains("chatgpt.com/settings/usage"));
    }
}
