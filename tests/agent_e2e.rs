//! Drives the full agent loop against a mock OpenAI-compatible server.

use hermit::agent::{Agent, Outcome};
use hermit::config::Settings;
use hermit::llm::Role;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn sse_tool_call(id: &str, name: &str, args: serde_json::Value) -> String {
    let chunk = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":id,"type":"function",
        "function":{"name":name,"arguments":args.to_string()}}]},"finish_reason":"tool_calls"}]});
    format!("data: {chunk}\n\ndata: [DONE]\n\n")
}

fn sse_text(text: &str) -> String {
    let chunk = json!({"choices":[{"delta":{"content":text},"finish_reason":"stop"}],
        "usage":{"prompt_tokens":10,"completion_tokens":3}});
    format!(": OPENROUTER PROCESSING\n\ndata: {chunk}\n\ndata: [DONE]\n\n")
}

fn sse(body: String) -> ResponseTemplate {
    ResponseTemplate::new(200).insert_header("content-type", "text/event-stream").set_body_string(body)
}

#[tokio::test]
async fn edits_then_fixes_until_verification_passes() {
    let server = MockServer::start().await;
    // Scripted model: each response is served once, in registration order.
    let script = vec![
        ResponseTemplate::new(429).insert_header("retry-after", "0"),
        sse(sse_tool_call("c1", "read_file", json!({"path":"calc.txt"}))),
        sse(sse_tool_call("c2", "edit_file", json!({"path":"calc.txt","old":"2+2=5","new":"2+2=6"}))),
        sse(sse_text("Fixed the sum.")),
        // Verification fails (expects 4) → model is asked to fix.
        sse(sse_tool_call("c3", "edit_file", json!({"path":"calc.txt","old":"2+2=6","new":"2+2=4"}))),
        sse(sse_text("Now correct.")),
    ];
    for r in script {
        Mock::given(method("POST")).and(path("/chat/completions")).respond_with(r).up_to_n_times(1).mount(&server).await;
    }

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::write(root.join("calc.txt"), "2+2=5\n").unwrap();

    let settings = Settings {
        root: root.clone(),
        base_url: server.uri(),
        api_key: Some("test".into()),
        model: "mock-model".into(),
        fallback_models: vec![],
        verify_cmd: Some("grep -q '2+2=4' calc.txt".into()),
        verify: true,
        allow_commands: vec![],
        max_steps: 10,
        max_fix_attempts: 2,
        context_budget_tokens: 60_000,
        command_timeout_secs: 10,
        temperature: None,
        max_tokens: None,
        tool_mode: hermit::config::ToolMode::Auto,
        vision_model: None,
        think: None,
        show_thinking: true,
        yolo: true,
        local: false,
        context_budget_set: false,
    };
    let mut agent = Agent::new(settings).unwrap();
    let outcome = agent.run_turn("make the sum correct").await.unwrap();

    assert_eq!(outcome, Outcome::Verified);
    assert_eq!(std::fs::read_to_string(root.join("calc.txt")).unwrap(), "2+2=4\n");
    assert_eq!(agent.prompt_tokens, 20);

    // Conversation shape: tool results are paired with their calls, and the failure was fed back.
    let tool_ids: Vec<_> = agent.messages.iter().filter(|m| m.role == Role::Tool).filter_map(|m| m.tool_call_id.clone()).collect();
    assert_eq!(tool_ids, ["c1", "c2", "c3"]);
    assert!(agent.messages.iter().any(|m| m.role == Role::User
        && m.content.as_deref().is_some_and(|c| c.starts_with("Automatic verification"))));

    // The request body carried tools and the full history.
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 6);
    let last: serde_json::Value = serde_json::from_slice(&reqs[5].body).unwrap();
    assert_eq!(last["model"], "mock-model");
    assert_eq!(last["tools"].as_array().unwrap().len(), 10);
    assert!(last["stream"].as_bool().unwrap());

    // /undo reverts the whole turn.
    agent.tools.undo.undo().unwrap();
    assert_eq!(std::fs::read_to_string(root.join("calc.txt")).unwrap(), "2+2=5\n");
}

#[tokio::test]
async fn falls_back_to_next_model_when_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(wiremock::matchers::body_partial_json(json!({"model":"busy"})))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "0"))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(wiremock::matchers::body_partial_json(json!({"model":"backup"})))
        .respond_with(sse(sse_text("hi from backup")))
        .mount(&server)
        .await;

    let dir = tempfile::tempdir().unwrap();
    let mut s = Settings::load(&dir.path().canonicalize().unwrap()).unwrap();
    s.base_url = server.uri();
    s.model = "busy".into();
    s.fallback_models = vec!["backup".into()];
    let mut agent = Agent::new(s).unwrap();
    agent.client.retries = 1;
    let outcome = agent.run_turn("hello").await.unwrap();
    assert_eq!(outcome, Outcome::Done);
    assert_eq!(agent.messages.last().unwrap().content.as_deref(), Some("hi from backup"));
    assert_eq!(agent.client.active_model(), "backup");

    // Sticky: the next turn goes straight to the backup instead of retrying the busy model.
    let busy_hits = |reqs: &[wiremock::Request]| reqs.iter().filter(|r| String::from_utf8_lossy(&r.body).contains("\"busy\"")).count();
    let before = busy_hits(&server.received_requests().await.unwrap());
    assert_eq!(before, 2, "initial try + 1 retry");
    agent.run_turn("again").await.unwrap();
    assert_eq!(busy_hits(&server.received_requests().await.unwrap()), before);

    // Switching model resets it.
    agent.set_model("busy");
    assert_eq!(agent.client.active_model(), "busy");
}

#[tokio::test]
async fn falls_back_when_model_is_gone_404() {
    // Free models get retired: the provider answers 404 for the configured
    // default. The turn must move to the fallback, not fail outright, and
    // must not waste retries on a model that no longer exists.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(wiremock::matchers::body_partial_json(json!({"model":"gone"})))
        .respond_with(ResponseTemplate::new(404).set_body_string(
            r#"{"error":{"message":"No endpoints found for gone","code":404}}"#,
        ))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(wiremock::matchers::body_partial_json(json!({"model":"backup"})))
        .respond_with(sse(sse_text("hi from backup")))
        .mount(&server)
        .await;

    let dir = tempfile::tempdir().unwrap();
    let mut s = Settings::load(&dir.path().canonicalize().unwrap()).unwrap();
    s.base_url = server.uri();
    s.model = "gone".into();
    s.fallback_models = vec!["backup".into()];
    let mut agent = Agent::new(s).unwrap();
    let outcome = agent.run_turn("hello").await.unwrap();
    assert_eq!(outcome, Outcome::Done);
    assert_eq!(agent.messages.last().unwrap().content.as_deref(), Some("hi from backup"));
    assert_eq!(agent.client.active_model(), "backup");

    let reqs = server.received_requests().await.unwrap();
    let gone_hits = reqs.iter().filter(|r| String::from_utf8_lossy(&r.body).contains("\"gone\"")).count();
    assert_eq!(gone_hits, 1, "404 must not be retried against the same model");
}

fn settings_for(server: &MockServer, root: &std::path::Path) -> Settings {
    let mut s = Settings::load(root).unwrap();
    s.base_url = server.uri();
    s.api_key = Some("test".into());
    s.model = "mock-model".into();
    s.fallback_models = vec![];
    s.tool_mode = hermit::config::ToolMode::Auto;
    s.verify_cmd = None;
    s.yolo = true;
    s
}

/// Stream `text` as several content deltas, splitting it at awkward places.
fn sse_text_chunks(text: &str, parts: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let size = chars.len().div_ceil(parts);
    let mut out = String::new();
    for chunk in chars.chunks(size) {
        let piece: String = chunk.iter().collect();
        out.push_str(&format!("data: {}\n\n", json!({"choices":[{"delta":{"content":piece}}]})));
    }
    out.push_str("data: [DONE]\n\n");
    out
}

#[tokio::test]
async fn switches_to_text_tools_when_model_rejects_native_tools() {
    let server = MockServer::start().await;
    // Any request that carries native tool definitions is rejected like OpenRouter does.
    Mock::given(method("POST"))
        .and(wiremock::matchers::body_string_contains("\"tools\":["))
        .respond_with(ResponseTemplate::new(404).set_body_string(
            r#"{"error":{"message":"No endpoints found that support tool use.","code":404}}"#,
        ))
        .mount(&server)
        .await;
    let call = "I'll fix it.\n<tool_call>\n{\"name\": \"edit_file\", \"arguments\": {\"path\": \"calc.txt\", \"old\": \"2+2=5\", \"new\": \"2+2=4\"}}\n</tool_call>";
    for r in [sse(sse_text_chunks(call, 7)), sse(sse_text("Done."))] {
        Mock::given(method("POST")).and(path("/chat/completions")).respond_with(r).up_to_n_times(1).mount(&server).await;
    }

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::write(root.join("calc.txt"), "2+2=5\n").unwrap();
    let mut s = settings_for(&server, &root);
    s.verify_cmd = Some("grep -q '2+2=4' calc.txt".into());
    let mut agent = Agent::new(s).unwrap();

    let outcome = agent.run_turn("fix the sum").await.unwrap();
    assert_eq!(outcome, Outcome::Verified);
    assert!(agent.text_mode);
    assert_eq!(std::fs::read_to_string(root.join("calc.txt")).unwrap(), "2+2=4\n");

    // History stays in canonical (native) shape…
    let assistant = agent.messages.iter().find(|m| m.role == Role::Assistant).unwrap();
    assert_eq!(assistant.content.as_deref(), Some("I'll fix it."));
    assert_eq!(assistant.tool_calls[0].function.name, "edit_file");
    assert!(agent.messages.iter().any(|m| m.role == Role::Tool));

    // …but text-mode requests carry no tool roles, and the result comes back as <tool_result>.
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 3);
    let last: serde_json::Value = serde_json::from_slice(&reqs[2].body).unwrap();
    assert!(last.get("tools").is_none());
    let msgs = last["messages"].as_array().unwrap();
    assert!(msgs.iter().all(|m| m["role"] != "tool"));
    assert!(msgs[0]["content"].as_str().unwrap().contains("<tool_call>"));
    assert!(msgs.last().unwrap()["content"].as_str().unwrap().starts_with("<tool_result name=\"edit_file\">"));
}

#[tokio::test]
async fn compaction_summarizes_old_turns_and_keeps_recent_ones() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(wiremock::matchers::body_string_contains("You compress the earlier part"))
        .respond_with(sse(sse_text("Goal: fix parser. Done: edited src/parse.rs.")))
        .mount(&server)
        .await;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let mut s = settings_for(&server, &root);
    s.context_budget_tokens = 2_000;
    let mut agent = Agent::new(s).unwrap();
    for i in 0..10 {
        agent.messages.push(hermit::llm::Message::user(format!("request {i}: {}", "x".repeat(1200))));
        agent.messages.push(hermit::llm::Message::tool(format!("c{i}"), "y".repeat(1200)));
    }
    agent.messages.push(hermit::llm::Message::user("latest request"));
    let before = agent.messages.len();

    agent.compact(false).await;

    assert!(agent.messages.len() < before);
    assert_eq!(agent.messages[0].role, Role::System);
    let summary = agent.messages[1].content.as_deref().unwrap();
    assert!(summary.starts_with("[Summary of the earlier conversation"));
    assert!(summary.contains("edited src/parse.rs"));
    assert_eq!(agent.messages.last().unwrap().content.as_deref(), Some("latest request"));
    assert!(agent.messages[2].role != Role::Tool, "kept part must not start with an orphan tool result");
    let reqs = server.received_requests().await.unwrap();
    let body = String::from_utf8_lossy(&reqs[0].body);
    assert!(body.contains("request 0"));
    assert!(!body.contains("\"tools\""));
}

#[tokio::test]
async fn sessions_save_and_resume() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(sse(sse_tool_call("c1", "todo_write", json!({"todos":[{"content":"step one","status":"in_progress"}]}))))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST")).respond_with(sse(sse_text("Planned."))).mount(&server).await;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let sessions = dir.path().join("sessions");
    let mut agent = Agent::new(settings_for(&server, &root)).unwrap();
    agent.sessions_dir = Some(sessions.clone());
    agent.run_turn("plan the refactor").await.unwrap();
    agent.save_session();
    let id = agent.session_id.clone();

    let mut fresh = Agent::new(settings_for(&server, &root)).unwrap();
    fresh.sessions_dir = Some(sessions.clone());
    assert_ne!(fresh.session_id, id);
    let resolved = hermit::session::resolve(&sessions, &root, "").unwrap();
    assert_eq!(resolved, id);
    fresh.resume(hermit::session::Session::load(&sessions, &resolved).unwrap());

    assert_eq!(fresh.session_id, id);
    assert_eq!(fresh.messages.len(), agent.messages.len());
    assert_eq!(fresh.messages[0].role, Role::System);
    assert_eq!(fresh.messages[1].content.as_deref(), Some("plan the refactor"));
    assert_eq!(fresh.tools.todos.len(), 1);
    assert_eq!(hermit::session::list(&sessions, &root)[0].title, "plan the refactor");
}

#[tokio::test]
async fn plan_mode_is_read_only_until_approved() {
    let server = MockServer::start().await;
    let edit = json!({"path":"calc.txt","old":"2+2=5","new":"2+2=4"});
    let script = vec![
        // Planning turn: the model (wrongly) tries to edit, then writes the plan.
        sse(sse_tool_call("p1", "edit_file", edit.clone())),
        sse(sse_text("## Plan\n1. Change `2+2=5` to `2+2=4` in calc.txt\n2. Verify with grep")),
        // Implementation turn after approval.
        sse(sse_tool_call("i1", "edit_file", edit)),
        sse(sse_text("Implemented.")),
    ];
    for r in script {
        Mock::given(method("POST")).and(path("/chat/completions")).respond_with(r).up_to_n_times(1).mount(&server).await;
    }

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::write(root.join("calc.txt"), "2+2=5\n").unwrap();
    let mut s = settings_for(&server, &root);
    s.verify_cmd = Some("grep -q '2+2=4' calc.txt".into());
    let mut agent = Agent::new(s).unwrap();

    agent.set_plan_mode(true);
    let outcome = agent.run_turn("fix the sum").await.unwrap();
    assert_eq!(outcome, Outcome::Done, "no changes, so no verification in plan mode");
    assert_eq!(std::fs::read_to_string(root.join("calc.txt")).unwrap(), "2+2=5\n");
    let refused = agent.messages.iter().find(|m| m.tool_call_id.as_deref() == Some("p1")).unwrap();
    assert!(refused.content.as_deref().unwrap().contains("plan mode is read-only"));

    let reqs = server.received_requests().await.unwrap();
    let first: serde_json::Value = serde_json::from_slice(&reqs[0].body).unwrap();
    let names: Vec<&str> = first["tools"].as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap()).collect();
    assert!(!names.contains(&"edit_file") && names.contains(&"read_file"));
    assert!(first["messages"][1]["content"].as_str().unwrap().contains("[Plan mode"));

    agent.set_plan_mode(false);
    let outcome = agent.run_turn("The plan is approved. Implement it now.").await.unwrap();
    assert_eq!(outcome, Outcome::Verified);
    assert_eq!(std::fs::read_to_string(root.join("calc.txt")).unwrap(), "2+2=4\n");
    let reqs = server.received_requests().await.unwrap();
    let impl_req: serde_json::Value = serde_json::from_slice(&reqs[2].body).unwrap();
    assert_eq!(impl_req["tools"].as_array().unwrap().len(), 10);
}

#[tokio::test]
async fn main_agent_delegates_to_explore_subagent() {
    let server = MockServer::start().await;
    let main_agent = || wiremock::matchers::body_string_contains("You are hermit, an autonomous coding agent");
    let sub_agent = || wiremock::matchers::body_string_contains("read-only research sub-agent");

    // Main agent: delegates, then answers from the report.
    let main_script = vec![
        sse(sse_tool_call("m1", "explore", json!({"task":"Find where tokens are validated and report the file and line.","description":"find token validation"}))),
        sse(sse_text("Tokens are validated in src/auth.rs.")),
    ];
    for r in main_script {
        Mock::given(method("POST")).and(main_agent()).respond_with(r).up_to_n_times(1).mount(&server).await;
    }
    // Sub-agent: grep, read, try an edit (refused), then report.
    let sub_script = vec![
        sse(sse_tool_call("s1", "grep", json!({"pattern":"fn validate_token"}))),
        sse(sse_tool_call("s2", "read_file", json!({"path":"src/auth.rs"}))),
        sse(sse_tool_call("s3", "edit_file", json!({"path":"src/auth.rs","old":"true","new":"false"}))),
        sse(sse_text("`validate_token` is defined in src/auth.rs:2 and returns true for non-empty tokens.")),
    ];
    for r in sub_script {
        Mock::given(method("POST")).and(sub_agent()).respond_with(r).up_to_n_times(1).mount(&server).await;
    }

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let code = "// auth\npub fn validate_token(t: &str) -> bool { !t.is_empty() && true }\n";
    std::fs::write(root.join("src/auth.rs"), code).unwrap();
    let mut agent = Agent::new(settings_for(&server, &root)).unwrap();

    let outcome = agent.run_turn("where are tokens validated?").await.unwrap();
    assert_eq!(outcome, Outcome::Done);
    assert_eq!(std::fs::read_to_string(root.join("src/auth.rs")).unwrap(), code, "sub-agent must not edit");

    // Main context holds only the report, not the sub-agent's file reads.
    let report = agent.messages.iter().find(|m| m.tool_call_id.as_deref() == Some("m1")).unwrap();
    let report = report.content.as_deref().unwrap();
    assert!(report.starts_with("Sub-agent report (4 steps):"));
    assert!(report.contains("src/auth.rs:2"));
    assert!(!agent.messages.iter().any(|m| m.content.as_deref().is_some_and(|c| c.contains("!t.is_empty()"))));
    assert_eq!(agent.messages.last().unwrap().content.as_deref(), Some("Tokens are validated in src/auth.rs."));
    assert_eq!(agent.model_calls, 6);

    // The sub-agent got read-only tools only, and its own conversation.
    let reqs = server.received_requests().await.unwrap();
    let sub: Vec<serde_json::Value> = reqs
        .iter()
        .map(|r| serde_json::from_slice::<serde_json::Value>(&r.body).unwrap())
        .filter(|b| b["messages"][0]["content"].as_str().unwrap().contains("research sub-agent"))
        .collect();
    assert_eq!(sub.len(), 4);
    let names: Vec<&str> = sub[0]["tools"].as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"grep") && names.contains(&"read_file"));
    for banned in ["edit_file", "write_file", "remember", "todo_write", "explore"] {
        assert!(!names.contains(&banned), "{banned} offered to sub-agent");
    }
    assert_eq!(sub[0]["messages"][1]["content"], "Find where tokens are validated and report the file and line.");
    let refused = sub[3]["messages"].as_array().unwrap().iter().find(|m| m["tool_call_id"] == "s3").unwrap();
    assert!(refused["content"].as_str().unwrap().contains("read-only"));
    // The main agent offers explore.
    let main_first: serde_json::Value = serde_json::from_slice(&reqs[0].body).unwrap();
    assert!(main_first["tools"].as_array().unwrap().iter().any(|t| t["function"]["name"] == "explore"));
}

fn catalog(models: &[(&str, bool)]) -> ResponseTemplate {
    let data: Vec<serde_json::Value> = models
        .iter()
        .map(|(id, vision)| json!({
            "id": id,
            "supported_parameters": ["tools"],
            "architecture": {"input_modalities": if *vision { json!(["text","image"]) } else { json!(["text"]) }}
        }))
        .collect();
    ResponseTemplate::new(200).set_body_json(json!({ "data": data }))
}

const IMG: &str = "data:image/png;base64,iVBORw0KGgo=";

#[tokio::test]
async fn image_turns_go_to_a_vision_model() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).and(path("/models"))
        .respond_with(catalog(&[("mock-model", false), ("other/text:free", false), ("vis/model:free", true)]))
        .mount(&server).await;
    Mock::given(method("POST")).respond_with(sse(sse_text("The button is misaligned."))).mount(&server).await;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let mut agent = Agent::new(settings_for(&server, &root)).unwrap();
    agent.sessions_dir = Some(dir.path().join("sessions"));
    agent.run_turn_with_images("what's wrong in [Image #1]?", vec![IMG.into()]).await.unwrap();

    let reqs = server.received_requests().await.unwrap();
    let chat: Vec<serde_json::Value> = reqs.iter().filter(|r| r.method.as_str() == "POST")
        .map(|r| serde_json::from_slice(&r.body).unwrap()).collect();
    assert_eq!(chat.len(), 1);
    assert_eq!(chat[0]["model"], "vis/model:free", "routed to the vision model");
    let user = &chat[0]["messages"][1]["content"];
    assert_eq!(user[0], json!({"type":"text","text":"what's wrong in [Image #1]?"}));
    assert_eq!(user[1]["image_url"]["url"], IMG);
    assert_eq!(reqs.iter().filter(|r| r.method.as_str() == "GET").count(), 1, "catalog fetched once");

    // Sessions keep a note, not the image data.
    agent.save_session();
    let saved = std::fs::read_to_string(dir.path().join("sessions").join(format!("{}.json", agent.session_id))).unwrap();
    assert!(!saved.contains("base64"));
    assert!(saved.contains("[1 image attached (not saved in the session)]"));

    // A text-only turn without images in context uses the normal model again.
    agent.reset();
    agent.run_turn("hello").await.unwrap();
    let last: serde_json::Value = serde_json::from_slice(&server.received_requests().await.unwrap().last().unwrap().body).unwrap();
    assert_eq!(last["model"], "mock-model");
}

#[tokio::test]
async fn images_are_stripped_when_no_vision_model_exists() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).and(path("/models")).respond_with(catalog(&[("mock-model", false)])).mount(&server).await;
    Mock::given(method("POST")).respond_with(sse(sse_text("I can't see images."))).mount(&server).await;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let mut agent = Agent::new(settings_for(&server, &root)).unwrap();
    agent.run_turn_with_images("look", vec![IMG.into(), IMG.into()]).await.unwrap();

    let reqs = server.received_requests().await.unwrap();
    let post = reqs.iter().find(|r| r.method.as_str() == "POST").unwrap();
    let body: serde_json::Value = serde_json::from_slice(&post.body).unwrap();
    assert_eq!(body["model"], "mock-model");
    assert_eq!(body["messages"][1]["content"], "look\n[2 images not sent: the model can't read images]");
    // The conversation itself still holds the images (e.g. for a later /model switch).
    assert_eq!(agent.messages[1].images.len(), 2);
}

#[test]
fn attach_turns_paths_and_pasted_images_into_placeholders() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    // 1x1 PNG
    let png: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01,
        0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41,
        0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    std::fs::write(root.join("shot one.png"), png).unwrap();
    let clip = hermit::repl::Clipboard::default();
    let (text, images) = hermit::repl::attach("compare 'shot one.png' with this", &root, &clip);
    assert_eq!(text, "compare [Image #1] with this");
    assert_eq!(images.len(), 1);
    assert!(images[0].starts_with("data:image/png;base64,"));
    let (text, images) = hermit::repl::attach("no images here", &root, &clip);
    assert_eq!((text.as_str(), images.len()), ("no images here", 0));
}

#[tokio::test]
async fn think_false_asks_the_model_not_to_reason() {
    let server = MockServer::start().await;
    // Only a request carrying reasoning_effort=none gets an answer; anything else 404s.
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(wiremock::matchers::body_partial_json(json!({"reasoning_effort": "none"})))
        .respond_with(ResponseTemplate::new(200).set_body_raw(sse_text_chunks("Quick answer.", 2), "text/event-stream"))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let mut s = settings_for(&server, dir.path());
    s.think = Some(false);
    let mut agent = Agent::new(s).unwrap();

    assert_eq!(agent.run_turn("hi").await.unwrap(), Outcome::Done);
    assert_eq!(agent.messages.last().unwrap().content.as_deref(), Some("Quick answer."));
}

/// What Ollama sends when its tool-call parser swallows the model's output.
fn sse_empty_stop() -> ResponseTemplate {
    sse(concat!(
        "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":\"\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n"
    )
    .to_string())
}

#[tokio::test]
async fn local_empty_reply_retries_with_text_tools() {
    let server = MockServer::start().await;
    // Native-tool requests get Ollama's "dropped tool call" reply: nothing at all.
    Mock::given(method("POST"))
        .and(wiremock::matchers::body_string_contains("\"tools\":["))
        .respond_with(sse_empty_stop())
        .mount(&server)
        .await;
    let call = "<tool_call>\n{\"name\": \"write_file\", \"arguments\": {\"path\": \"t.html\", \"content\": \"<p class=\\\"x\\\">hi</p>\"}}\n</tool_call>";
    for r in [sse(sse_text_chunks(call, 5)), sse(sse_text("Created t.html."))] {
        Mock::given(method("POST")).and(path("/chat/completions")).respond_with(r).up_to_n_times(1).mount(&server).await;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let mut s = settings_for(&server, &root);
    s.local = true;
    let mut agent = Agent::new(s).unwrap();

    assert_eq!(agent.run_turn("make t.html").await.unwrap(), Outcome::Done);
    assert!(agent.text_mode, "switched for the rest of the session");
    assert_eq!(std::fs::read_to_string(root.join("t.html")).unwrap(), "<p class=\"x\">hi</p>");
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn cloud_empty_reply_is_not_retried() {
    let server = MockServer::start().await;
    Mock::given(method("POST")).and(path("/chat/completions")).respond_with(sse_empty_stop()).mount(&server).await;
    let dir = tempfile::tempdir().unwrap();
    let mut agent = Agent::new(settings_for(&server, dir.path())).unwrap();

    assert_eq!(agent.run_turn("hi").await.unwrap(), Outcome::Done);
    assert!(!agent.text_mode);
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}
