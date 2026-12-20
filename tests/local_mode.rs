//! Local-model mode against mock Ollama/llama.cpp-style servers.

use hermit::agent::{Agent, Outcome};
use hermit::config::Settings;
use hermit::local::{apply_from, context_budget, parse_models, pick_model, LocalModel, LocalServer};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn settings(root: &std::path::Path) -> Settings {
    let mut s = Settings::load(root).unwrap();
    s.base_url = "https://openrouter.ai/api/v1".into();
    s.api_key = Some("cloud-key".into());
    s.model = "z-ai/glm-5.3:free".into();
    s.fallback_models = vec!["google/gemma-4-31b-it:free".into()];
    s.vision_model = Some("google/gemma-4-31b-it:free".into());
    s
}

async fn mock_models(ids: &[&str]) -> MockServer {
    let server = MockServer::start().await;
    let data: Vec<_> = ids.iter().map(|id| json!({"id": id, "object": "model"})).collect();
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": data})))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn apply_picks_coding_model_and_cuts_cloud_ties() {
    let dir = tempfile::tempdir().unwrap();
    let server = mock_models(&["llama3.1:8b", "nomic-embed-text", "qwen2.5-coder:7b", "qwen3-coder:30b"]).await;
    let base = format!("{}/v1", server.uri());
    let mut s = settings(dir.path());

    let choice = apply_from(&mut s, None, &[("Ollama", &base)]).await.unwrap();

    assert_eq!(choice.model, "qwen3-coder:30b", "biggest coding model wins, embeddings ignored");
    assert_eq!(s.base_url, base);
    assert_eq!(s.model, "qwen3-coder:30b");
    assert!(s.api_key.is_none(), "no API key in local mode");
    assert!(s.fallback_models.is_empty(), "never silently fall back to the cloud");
    assert!(s.vision_model.is_none(), "cloud vision model must not be used locally");
    assert!(s.local);
    assert_eq!(s.context_budget_tokens, 16_384, "conservative budget when server reports no window");
}

#[tokio::test]
async fn explicit_model_found_on_second_server_with_reported_context() {
    let dir = tempfile::tempdir().unwrap();
    let ollama = mock_models(&["llama3.1:8b"]).await;
    let llama = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [
            {"id": "devstral-small-2507", "meta": {"n_ctx": 131072}}
        ]})))
        .mount(&llama)
        .await;
    let (a, b) = (format!("{}/v1", ollama.uri()), format!("{}/v1", llama.uri()));
    let mut s = settings(dir.path());

    let choice = apply_from(&mut s, Some("devstral-small-2507"), &[("Ollama", &a), ("llama.cpp", &b)])
        .await
        .unwrap();

    assert_eq!(choice.server_name, "llama.cpp");
    assert_eq!(s.base_url, b);
    assert_eq!(s.context_budget_tokens, 60_000, "3/4 of 128k, clamped to the cloud budget");
}

#[tokio::test]
async fn explicit_budget_in_config_is_not_overridden() {
    let dir = tempfile::tempdir().unwrap();
    let server = mock_models(&["qwen3-coder:30b"]).await;
    let base = format!("{}/v1", server.uri());
    let mut s = settings(dir.path());
    s.context_budget_tokens = 8_000;
    s.context_budget_set = true;

    apply_from(&mut s, None, &[("Ollama", &base)]).await.unwrap();

    assert_eq!(s.context_budget_tokens, 8_000);
}

#[tokio::test]
async fn missing_explicit_model_errors_and_leaves_settings_alone() {
    let dir = tempfile::tempdir().unwrap();
    let server = mock_models(&["llama3.1:8b"]).await;
    let base = format!("{}/v1", server.uri());
    let mut s = settings(dir.path());

    let err = apply_from(&mut s, Some("qwen3-coder:30b"), &[("Ollama", &base)]).await.unwrap_err();

    assert!(format!("{err}").contains("llama3.1:8b"), "error lists what is available: {err}");
    assert_eq!(s.base_url, "https://openrouter.ai/api/v1", "failed apply must not half-switch");
    assert!(!s.local);
}

#[tokio::test]
async fn no_server_gives_install_hint() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = settings(dir.path());
    // Port 9 (discard) on localhost: nothing listens there in practice, and
    // the probe timeout keeps this fast even if something drops packets.
    let err = apply_from(&mut s, None, &[("Ollama", "http://127.0.0.1:9/v1")]).await.unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("no local model server found"), "{msg}");
    assert!(msg.contains("ollama pull qwen3-coder"), "{msg}");
}

#[tokio::test]
async fn server_with_only_embedding_models_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let server = mock_models(&["nomic-embed-text", "mxbai-embed-large"]).await;
    let base = format!("{}/v1", server.uri());
    let mut s = settings(dir.path());

    let err = apply_from(&mut s, None, &[("Ollama", &base)]).await.unwrap_err();
    assert!(format!("{err}").contains("no chat models"), "{err}");
}

#[tokio::test]
async fn agent_turn_runs_against_local_server_without_auth() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "qwen3-coder:30b"}]})))
        .mount(&server)
        .await;
    let chunk = json!({"choices":[{"delta":{"content":"hello from local"},"finish_reason":"stop"}],
        "usage":{"prompt_tokens":5,"completion_tokens":3}});
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(format!("data: {chunk}\n\ndata: [DONE]\n\n")),
        )
        .mount(&server)
        .await;

    let mut s = settings(&root);
    s.root = root;
    s.yolo = true;
    s.verify = false;
    let base = format!("{}/v1", server.uri());
    apply_from(&mut s, None, &[("Ollama", &base)]).await.unwrap();
    let mut agent = Agent::new(s).unwrap();
    assert!(agent.client.fallback_models.is_empty());

    let outcome = agent.run_turn("say hello").await.unwrap();
    assert_eq!(outcome, Outcome::Done);

    let reqs = server.received_requests().await.unwrap();
    let chat = reqs.iter().find(|r| r.url.path() == "/v1/chat/completions").expect("chat request sent");
    assert!(chat.headers.get("authorization").is_none(), "cloud key must not leak to the local server");
    assert!(String::from_utf8_lossy(&chat.body).contains("qwen3-coder:30b"));
}

#[test]
fn pick_prefers_coding_tier_then_size() {
    let server = LocalServer {
        name: "Ollama".into(),
        base_url: "http://localhost:11434/v1".into(),
        models: ["llama3.3:70b", "qwen3:32b", "qwen2.5-coder:7b", "deepseek-coder-v2:16b"]
            .iter()
            .map(|id| LocalModel { id: id.to_string(), context_length: None })
            .collect(),
    };
    // Coding tier beats a bigger general model; within the tier, bigger wins.
    assert_eq!(pick_model(&server, None).unwrap().id, "deepseek-coder-v2:16b");
    assert_eq!(pick_model(&server, Some("llama3.3:70b")).unwrap().id, "llama3.3:70b");
}

#[test]
fn budget_scales_with_reported_window() {
    let m = |ctx| LocalModel { id: "x".into(), context_length: ctx };
    assert_eq!(context_budget(&m(None)), 16_384);
    assert_eq!(context_budget(&m(Some(32_768))), 24_576);
    assert_eq!(context_budget(&m(Some(4_096))), 4_096, "clamped floor for tiny windows");
    assert_eq!(context_budget(&m(Some(262_144))), 60_000, "clamped ceiling");
}

#[test]
fn parse_models_reads_context_metadata_variants() {
    let v = json!({"data": [
        {"id": "a", "context_length": 32768},
        {"id": "b", "max_context_length": 8192},
        {"id": "c", "meta": {"n_ctx": 16384}},
        {"id": "d"},
        {"object": "model"}
    ]});
    let models = parse_models(&v);
    let ctx: Vec<_> = models.iter().map(|m| (m.id.as_str(), m.context_length)).collect();
    assert_eq!(ctx, [("a", Some(32768)), ("b", Some(8192)), ("c", Some(16384)), ("d", None)]);
}
