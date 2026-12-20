//! Local-model mode: find an OpenAI-compatible server on this machine
//! (Ollama, llama.cpp, LM Studio) and point hermit at it. No API key, and
//! no cloud fallback — if the local model fails, the turn fails rather than
//! silently sending code to a remote provider.

use crate::config::Settings;
use anyhow::{bail, Result};
use serde_json::Value;
use std::time::Duration;

/// Servers probed, in preference order: (display name, OpenAI-compatible base URL).
pub const CANDIDATES: &[(&str, &str)] = &[
    ("Ollama", "http://localhost:11434/v1"),
    ("llama.cpp", "http://localhost:8080/v1"),
    ("LM Studio", "http://localhost:1234/v1"),
];

/// Context budget when the server reports no context length. Local servers
/// often run far smaller windows than cloud models (Ollama's default is
/// commonly 4k–32k depending on version/VRAM), so this stays conservative;
/// raise it with `context_budget_tokens` in config if your server allows.
pub const DEFAULT_LOCAL_BUDGET: usize = 16_384;

#[derive(Debug, Clone, PartialEq)]
pub struct LocalModel {
    pub id: String,
    /// Context window if the server's /models metadata reports one.
    pub context_length: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct LocalServer {
    pub name: String,
    pub base_url: String,
    pub models: Vec<LocalModel>,
}

/// Probe every candidate's `/models` (short timeout, all at once) and return
/// the servers that answered, in candidate order.
pub async fn detect() -> Vec<LocalServer> {
    detect_from(CANDIDATES).await
}

pub async fn detect_from(candidates: &[(&str, &str)]) -> Vec<LocalServer> {
    let http = match reqwest::Client::builder().timeout(Duration::from_millis(600)).build() {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let probes = candidates.iter().map(|(name, base)| {
        let http = http.clone();
        async move {
            let v: Value = http
                .get(format!("{}/models", base.trim_end_matches('/')))
                .send()
                .await
                .ok()?
                .error_for_status()
                .ok()?
                .json()
                .await
                .ok()?;
            Some(LocalServer {
                name: name.to_string(),
                base_url: base.trim_end_matches('/').to_string(),
                models: parse_models(&v),
            })
        }
    });
    futures_util::future::join_all(probes).await.into_iter().flatten().collect()
}

/// Parse an OpenAI-style `/models` payload. Context length is read from the
/// fields the local servers actually send (`context_length` /
/// `max_context_length` / `max_model_len`, llama.cpp's `meta.n_ctx`).
pub fn parse_models(v: &Value) -> Vec<LocalModel> {
    let ctx = |m: &Value| {
        ["context_length", "max_context_length", "max_model_len"]
            .iter()
            .find_map(|k| m[k].as_u64())
            .or_else(|| m["meta"]["n_ctx"].as_u64())
            .map(|n| n as usize)
            .filter(|n| *n > 0)
    };
    v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| Some(LocalModel { id: m["id"].as_str()?.to_string(), context_length: ctx(m) }))
                .collect()
        })
        .unwrap_or_default()
}

/// Models that can't hold a coding conversation at all.
fn unusable(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    ["embed", "rerank", "whisper", "tts", "clip", "bge-", "mxbai", "nomic"]
        .iter()
        .any(|k| id.contains(k))
}

/// Rough parameter count in billions, parsed from names like
/// `qwen3-coder:30b`, `llama-3.1-8b-instruct`, `gemma3:27b`.
fn params_b(id: &str) -> f32 {
    let id = id.to_ascii_lowercase();
    let bytes = id.as_bytes();
    let mut best = 0.0f32;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'b' && i > 0 && (bytes[i - 1].is_ascii_digit()) {
            // Walk back over the number (digits and one dot).
            let mut j = i;
            while j > 0 && (bytes[j - 1].is_ascii_digit() || bytes[j - 1] == b'.') {
                j -= 1;
            }
            if let Ok(n) = id[j..i].parse::<f32>() {
                // Guard against ids like "bge-m3" or version fragments:
                // a parameter count is a plausible size, not e.g. 2024.
                if (0.1..=1000.0).contains(&n) {
                    best = best.max(n);
                }
            }
        }
    }
    best
}

/// Coding suitability: dedicated code models first, then strong general
/// families, then anything else; bigger (up to a point) breaks ties, since
/// a 32B coder beats its 7B sibling but a 70B is slow on most machines.
fn score(id: &str) -> f32 {
    let id = id.to_ascii_lowercase();
    let tier = if ["coder", "codestral", "devstral", "codegemma", "starcoder", "code-llama", "codellama"]
        .iter()
        .any(|k| id.contains(k))
    {
        100.0
    } else if id.contains("qwen") {
        60.0
    } else if ["deepseek", "llama", "mistral", "gemma", "phi", "gpt-oss"].iter().any(|k| id.contains(k)) {
        30.0
    } else {
        0.0
    };
    tier + params_b(&id).min(40.0)
}

/// Pick a model from one server: the explicit name if given (must exist),
/// else the best coding model by [`score`], else the first usable model.
pub fn pick_model<'a>(server: &'a LocalServer, explicit: Option<&str>) -> Result<&'a LocalModel> {
    if let Some(want) = explicit {
        return server.models.iter().find(|m| m.id == want).ok_or_else(|| {
            anyhow::anyhow!(
                "model `{want}` not found on {} ({}). Available: {}",
                server.name,
                server.base_url,
                server.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(", ")
            )
        });
    }
    server
        .models
        .iter()
        .filter(|m| !unusable(&m.id))
        .max_by(|a, b| score(&a.id).total_cmp(&score(&b.id)))
        .ok_or_else(|| anyhow::anyhow!("{} is running but has no chat models loaded", server.name))
}

/// Context budget for a local model: 3/4 of its reported window (leaving
/// room for the reply), clamped to what hermit uses for cloud models;
/// [`DEFAULT_LOCAL_BUDGET`] when the server reports nothing.
pub fn context_budget(model: &LocalModel) -> usize {
    match model.context_length {
        Some(ctx) => (ctx * 3 / 4).clamp(4_096, 60_000),
        None => DEFAULT_LOCAL_BUDGET,
    }
}

/// What local mode resolved to, for display.
#[derive(Debug)]
pub struct LocalChoice {
    pub server_name: String,
    pub base_url: String,
    pub model: String,
    pub context_budget_tokens: usize,
}

/// Detect a local server and rewrite `settings` to use it: local endpoint,
/// no API key, no fallback chain (never silently fall back to the cloud),
/// no cloud vision model, and a context budget sized for a local window
/// (unless the user set one explicitly in config).
pub async fn apply(settings: &mut Settings, explicit: Option<&str>) -> Result<LocalChoice> {
    apply_from(settings, explicit, CANDIDATES).await
}

pub async fn apply_from(settings: &mut Settings, explicit: Option<&str>, candidates: &[(&str, &str)]) -> Result<LocalChoice> {
    let servers = detect_from(candidates).await;
    let Some(first) = servers.first() else {
        bail!(
            "no local model server found (probed {}). Start one, e.g. install Ollama \
             (https://ollama.com), then `ollama pull qwen3-coder` and retry `hermit --local`. \
             llama.cpp (`llama-server`) and LM Studio work too.",
            candidates.iter().map(|(n, u)| format!("{n} {u}")).collect::<Vec<_>>().join(", ")
        );
    };
    // An explicit model may live on any of the detected servers.
    let server = match explicit {
        Some(want) => servers
            .iter()
            .find(|s| s.models.iter().any(|m| m.id == want))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "model `{want}` not found on any local server. Available: {}",
                    servers
                        .iter()
                        .flat_map(|s| s.models.iter().map(move |m| format!("{} ({})", m.id, s.name)))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?,
        None => servers.iter().find(|s| s.models.iter().any(|m| !unusable(&m.id))).unwrap_or(first),
    };
    let model = pick_model(server, explicit)?.clone();
    if !settings.context_budget_set {
        settings.context_budget_tokens = context_budget(&model);
    }
    settings.base_url = server.base_url.clone();
    settings.model = model.id.clone();
    settings.api_key = None;
    settings.fallback_models = Vec::new();
    settings.vision_model = None;
    settings.local = true;
    Ok(LocalChoice {
        server_name: server.name.clone(),
        base_url: server.base_url.clone(),
        model: model.id,
        context_budget_tokens: settings.context_budget_tokens,
    })
}
