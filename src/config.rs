//! Configuration: ~/.config/hermit/config.toml, then ./.hermit.toml, then env vars, then CLI flags.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1";
pub const DEFAULT_MODEL: &str = "z-ai/glm-5.3:free";
pub const DEFAULT_FALLBACKS: &[&str] = &[
    "nvidia/nemotron-3-ultra-550b-a55b:free",
    "google/gemma-4-31b-it:free",
];

#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct FileConfig {
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    /// Name of the env var holding the key (default OPENROUTER_API_KEY).
    pub api_key_env: Option<String>,
    pub model: Option<String>,
    pub fallback_models: Option<Vec<String>>,
    pub verify_cmd: Option<String>,
    pub verify: Option<bool>,
    pub allow_commands: Vec<String>,
    pub max_steps: Option<usize>,
    pub max_fix_attempts: Option<usize>,
    pub context_budget_tokens: Option<usize>,
    pub command_timeout_secs: Option<u64>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    /// "auto" (default), "native" or "text".
    pub tool_mode: Option<String>,
    /// false asks reasoning models (qwen3, deepseek-r1, …) to skip thinking: faster,
    /// especially on local models. Default: the model's own default.
    pub think: Option<bool>,
    /// Stream the model's thinking to the terminal (default true). Off just hides it.
    pub show_thinking: Option<bool>,
    /// Model used for turns with images when the main model can't read them.
    pub vision_model: Option<String>,
}

impl FileConfig {
    fn merge(mut self, o: FileConfig) -> Self {
        macro_rules! take {
            ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f; } )* };
        }
        take!(base_url, api_key, api_key_env, model, fallback_models, verify_cmd, verify, max_steps,
              max_fix_attempts, context_budget_tokens, command_timeout_secs, temperature, max_tokens, tool_mode, vision_model, think, show_thinking);
        self.allow_commands.extend(o.allow_commands);
        self
    }
}

/// How tools are offered to the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolMode {
    /// Native tool calling; switch to text automatically if the model rejects it.
    Auto,
    Native,
    /// `<tool_call>` blocks in plain text, for models without native support.
    Text,
}

impl std::str::FromStr for ToolMode {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "auto" => Ok(ToolMode::Auto),
            "native" => Ok(ToolMode::Native),
            "text" => Ok(ToolMode::Text),
            _ => anyhow::bail!("tool_mode must be auto, native or text (got `{s}`)"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub root: PathBuf,
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
    pub fallback_models: Vec<String>,
    pub verify_cmd: Option<String>,
    pub verify: bool,
    pub allow_commands: Vec<String>,
    pub max_steps: usize,
    pub max_fix_attempts: usize,
    pub context_budget_tokens: usize,
    pub command_timeout_secs: u64,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub tool_mode: ToolMode,
    pub vision_model: Option<String>,
    pub think: Option<bool>,
    pub show_thinking: bool,
    pub yolo: bool,
    /// True when running against a local server (`--local` / `/local`):
    /// no API key and no cloud fallback.
    pub local: bool,
    /// True when the user set context_budget_tokens in config, so local
    /// mode's smaller default must not override it.
    pub context_budget_set: bool,
}

pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
        .map(|d| d.join("hermit"))
}

fn load_file(p: &Path) -> Result<FileConfig> {
    match std::fs::read_to_string(p) {
        Ok(s) => toml::from_str(&s).with_context(|| format!("invalid config {}", p.display())),
        Err(_) => Ok(FileConfig::default()),
    }
}

impl Settings {
    pub fn load(root: &Path) -> Result<Self> {
        let mut fc = FileConfig::default();
        if let Some(d) = config_dir() {
            fc = fc.merge(load_file(&d.join("config.toml"))?);
        }
        fc = fc.merge(load_file(&root.join(".hermit.toml"))?);

        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let key_env = fc.api_key_env.clone().unwrap_or_else(|| "OPENROUTER_API_KEY".into());
        let api_key = env("HERMIT_API_KEY").or_else(|| env(&key_env)).or(fc.api_key);

        Ok(Settings {
            root: root.to_path_buf(),
            base_url: env("HERMIT_BASE_URL").or(fc.base_url).unwrap_or_else(|| DEFAULT_BASE_URL.into()),
            api_key,
            model: env("HERMIT_MODEL").or(fc.model).unwrap_or_else(|| DEFAULT_MODEL.into()),
            fallback_models: fc
                .fallback_models
                .unwrap_or_else(|| DEFAULT_FALLBACKS.iter().map(|s| s.to_string()).collect()),
            verify_cmd: fc.verify_cmd,
            verify: fc.verify.unwrap_or(true),
            allow_commands: fc.allow_commands,
            max_steps: fc.max_steps.unwrap_or(40),
            max_fix_attempts: fc.max_fix_attempts.unwrap_or(3),
            context_budget_set: fc.context_budget_tokens.is_some(),
            context_budget_tokens: fc.context_budget_tokens.unwrap_or(60_000),
            command_timeout_secs: fc.command_timeout_secs.unwrap_or(120),
            temperature: fc.temperature,
            max_tokens: fc.max_tokens,
            tool_mode: fc.tool_mode.as_deref().unwrap_or("auto").parse()?,
            vision_model: fc.vision_model,
            think: fc.think,
            show_thinking: fc.show_thinking.unwrap_or(true),
            yolo: false,
            local: false,
        })
    }
}
