use anyhow::{Context, Result};
use clap::Parser;
use hermit::agent::{Agent, Outcome};
use hermit::config::Settings;
use std::path::PathBuf;

/// A small, fast coding agent. Runs an interactive REPL, or one task with -p.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Run a single task non-interactively and exit
    #[arg(short, long)]
    prompt: Option<String>,
    /// Model id (e.g. z-ai/glm-5.3:free)
    #[arg(short, long)]
    model: Option<String>,
    /// Workspace directory (default: current directory)
    #[arg(short = 'C', long)]
    dir: Option<PathBuf>,
    /// Run shell commands without asking
    #[arg(long)]
    yolo: bool,
    /// Override the check command run after changes
    #[arg(long)]
    verify: Option<String>,
    /// Don't run checks after changes
    #[arg(long)]
    no_verify: bool,
    /// Max model calls per request
    #[arg(long)]
    max_steps: Option<usize>,
    /// Continue the most recent session in this directory
    #[arg(short = 'c', long = "continue")]
    continue_last: bool,
    /// Resume a saved session by id (see /sessions)
    #[arg(long, value_name = "ID")]
    resume: Option<String>,
    /// Use text-based tool calls (for models without native tool support)
    #[arg(long)]
    text_tools: bool,
    /// Start in plan mode: read-only investigation that ends with a plan to approve
    #[arg(long)]
    plan: bool,
    /// With -p, print a final machine-readable JSON summary line (outcome, steps, tokens)
    #[arg(long)]
    json: bool,
    /// Use a local model server (Ollama, llama.cpp, LM Studio): auto-detected,
    /// no API key, no cloud fallback. Optionally name the model.
    #[arg(long, value_name = "MODEL", num_args = 0..=1, conflicts_with = "model")]
    local: Option<Option<String>>,
}

fn main() {
    let cli = Cli::parse();
    // A single-threaded runtime keeps the footprint small; the agent is sequential anyway.
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio runtime");
    match rt.block_on(run(cli)) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            hermit::ui::error(&format!("{e:#}"));
            std::process::exit(1);
        }
    }
}

async fn run(cli: Cli) -> Result<i32> {
    let dir = match cli.dir.clone() {
        Some(d) => d,
        None => std::env::current_dir()?,
    };
    let mut root = dir.canonicalize().with_context(|| format!("no such directory: {}", dir.display()))?;
    // `--resume <exact id>` from another folder: work in the session's original project.
    if let (None, Some(id), Some(sessions)) = (&cli.dir, &cli.resume, hermit::session::dir()) {
        if let Ok(saved) = hermit::session::Session::load(&sessions, id) {
            if saved.root != root && saved.root.is_dir() {
                root = saved.root;
            }
        }
    }
    let mut s = Settings::load(&root)?;
    if let Some(m) = cli.model {
        s.model = m;
    }
    if cli.verify.is_some() {
        s.verify_cmd = cli.verify;
    }
    if cli.no_verify {
        s.verify = false;
    }
    if let Some(n) = cli.max_steps {
        s.max_steps = n;
    }
    if let Some(local_model) = &cli.local {
        let c = hermit::local::apply(&mut s, local_model.as_deref()).await?;
        hermit::ui::notice(&format!(
            "local mode: {} via {} ({}) · context budget {} tokens · nothing leaves this machine",
            c.model, c.server_name, c.base_url, c.context_budget_tokens
        ));
    }
    s.yolo = cli.yolo;
    if cli.text_tools {
        s.tool_mode = hermit::config::ToolMode::Text;
    }

    let mut agent = Agent::new(s)?;
    agent.set_plan_mode(cli.plan);
    let resume_arg = cli.resume.or(cli.continue_last.then(String::new));
    match cli.prompt {
        Some(p) => {
            hermit::repl::banner(&agent);
            if let Some(r) = &resume_arg {
                hermit::repl::resume(&mut agent, r);
            }
            let (p, images) = hermit::repl::attach(&p, &agent.settings.root.clone(), &Default::default());
            let outcome = hermit::repl::turn(&mut agent, &p, images).await;
            agent.save_session();
            hermit::repl::resume_hint(&agent);
            let outcome = outcome?;
            if cli.json {
                let name = match outcome {
                    Outcome::Done => "done",
                    Outcome::Verified => "verified",
                    Outcome::VerifyFailed => "verify_failed",
                    Outcome::Cancelled => "cancelled",
                    Outcome::StepLimit => "step_limit",
                };
                println!(
                    "{{\"outcome\":\"{name}\",\"steps\":{},\"prompt_tokens\":{},\"completion_tokens\":{}}}",
                    agent.model_calls, agent.prompt_tokens, agent.completion_tokens
                );
            }
            if agent.plan_mode && outcome == Outcome::Done {
                println!("{}", hermit::ui::dim("plan only, nothing changed. To implement it: hermit -c -p \"go ahead\""));
            }
            Ok(match outcome {
                Outcome::Done | Outcome::Verified => 0,
                Outcome::Cancelled => 130,
                Outcome::VerifyFailed | Outcome::StepLimit => 2,
            })
        }
        None => {
            hermit::repl::run(&mut agent, resume_arg.as_deref()).await?;
            Ok(0)
        }
    }
}
