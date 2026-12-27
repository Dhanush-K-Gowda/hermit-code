# Changelog

## 0.3.0 — 2026-12-27

### Added

- Local-model mode: `hermit --local [model]` auto-detects Ollama, llama.cpp
  and LM Studio, picks the best loaded coding model, and runs with no API key
  and no cloud fallback. `/local [model]` switches mid-session; `/models`
  lists local models in local mode. Context budget scales to the local
  model's reported window (16k tokens when unreported).
- Eval benchmark suite (`evals/`): 20 coding tasks across Rust, Python, JS
  and shell with `run_evals.py` and a deterministic mock harness; first
  baseline (`z-ai/glm-5.3:free`) passed 20/20.
- Live thinking: reasoning models' thinking streams dimmed (Ollama/OpenRouter
  `reasoning`, llama.cpp/vLLM/DeepSeek `reasoning_content`) instead of a silent
  spinner. Never kept in history. `show_thinking = false` hides it;
  `think = false` asks the model to skip thinking (`reasoning_effort: "none"`).
- Tool-call progress: while a tool call streams (e.g. `write_file` with a whole
  file), a `✎ write_file · 1.2k chars` line shows it's still working, in both
  native and text tool modes.

### Fixed

- Local mode: Ollama silently drops a tool call it can't parse (typically a
  long `write_file` with HTML/JS content) and returns an empty reply. In local
  mode hermit now switches to text-based tool calls and retries the turn.
- Local mode allows 15 minutes of server silence (was 3): Ollama sends a tool
  call only once it is complete, so writing a large file timed out mid-turn.

## 0.2.0 — 2026-12-19

The default model was dead: OpenRouter retired `poolside/laguna-s-2.1:free`
and `nvidia/nemotron-3-super-120b-a12b:free`, and a 404 from the provider
aborted the turn instead of falling back. Out of the box, v0.1.0 no longer
works. This release fixes that.

### Fixed

- A 404 (model not found) now hands over to the next fallback model
  immediately, without retrying the dead model. Previously any non-429/5xx
  error aborted the turn, so a retired default model broke hermit outright.
- Default model is now `z-ai/glm-5.3:free`; fallbacks are
  `nvidia/nemotron-3-ultra-550b-a55b:free` and
  `google/gemma-4-31b-it:free` (the latter also covers image turns).
  Verified against OpenRouter's live model catalog on 2026-12-19: all three
  are free and support native tool calling.
- README binary size corrected to ~6 MB (the v0.1.0 Linux musl binary is
  5.9 MB, not ~4 MB).

## 0.1.0 — 2026-10-16

First release.

- Terminal coding agent in a single Rust binary: edits files, runs commands,
  and verifies changes with the project's own build/test command, feeding
  failures back to the model until they pass.
- Free OpenRouter models out of the box, with sticky fallback when a model
  is rate-limited; any OpenAI-compatible API (including local Ollama) works.
- Plan mode (read-only investigation, approve before implementing),
  `explore` sub-agents for codebase search, todo tracking, project memory
  in `HERMIT.md`, resumable sessions, context compaction.
- Image input via clipboard paste or file paths, routed to a vision model.
- Text-based tool calls for models without native tool support.
- Safety: workspace-confined paths, command approval prompts, `/undo`.
- Install script with checksum verification; macOS (arm64, x86_64) and
  static Linux (x86_64, arm64) release binaries.
