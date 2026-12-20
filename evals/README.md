# hermit evals

20 small, self-contained coding tasks measuring what hermit actually does with
a model: fix the bug, implement the spec, refactor without breaking behaviour.
A task passes only if its verify command exits 0 in the directory hermit
edited — hermit's own exit code and self-report don't count.

## Results

Run on 2026-12-21, hermit v0.2.0, one run per task. Raw data:
[`results-2026-12-21.json`](results-2026-12-21.json).

| Model | Pass | Median wall (s) | Median tokens | Median steps |
|---|---|---|---|---|
| `z-ai/glm-5.3:free` | **20/20** | 20.9 | 11,794 | 6 |
| `nvidia/nemotron-3-ultra-550b-a55b:free` | pending | — | — | — |
| `google/gemma-4-31b-it:free` | pending | — | — | — |

glm-5.3 solved every task, 9 of them with hermit's own verify step
confirming the fix (`outcome=verified`). A perfect score also means this
task set is at its ceiling for strong models: it confirms basic
edit/run/verify competence but can't yet rank models or catch small
regressions. Harder tasks are the next step (see Caveats).

## Run it

```sh
cargo build --release   # or use an installed hermit
export OPENROUTER_API_KEY=...        # free key: https://openrouter.ai/keys
python3 evals/run_evals.py --hermit-bin ./target/release/hermit
```

Options: `--models a,b,c`, `--tasks py-lru-cache,js-retry`,
`--base-url http://localhost:11434/v1` (local Ollama, e.g. `--models qwen3-coder`),
`--timeout 300` per task, `--resume` to skip task×model pairs already in
`evals/results.json` (results are written after every run, so a rate-limit
death loses nothing).

Validate the tasks themselves (starter must fail, reference solution in
`evals/solutions/` must pass — solutions are never copied into the agent's
working directory):

```sh
python3 evals/run_evals.py --check
```

Validate the harness without an API key, using the scripted mock model
(it fixes `rust-median` and does nothing on everything else, so a correct
harness records exactly that):

```sh
python3 evals/mock_model.py 18080 &
HERMIT_API_KEY=mock python3 evals/run_evals.py --models mock \
  --base-url http://127.0.0.1:18080/v1 --tasks rust-median,py-lru-cache
```

Runner tests: `python3 evals/test_run_evals.py` (stdlib only, like the runner).

## Methodology

- Each task × model runs in a fresh temp copy of `tasks/<id>/starter/`, via
  `hermit -p "<prompt>" --yolo --json -m <model>`. Hermit's own verify loop
  stays on — that's part of the product being measured.
- Config is isolated (`XDG_CONFIG_HOME` pointed at a temp dir) with
  `fallback_models = []`, so a pass is attributable to the model under test,
  not a silent fallback to another model. User config can't leak in.
- Scoring is the task's verify command (visible tests for bugfixes, hidden
  checks under `tasks/<id>/verify/` for add-function/CLI tasks, tests plus a
  structural check for refactors). Steps/tokens come from hermit's `--json`
  summary line; wall time is measured by the runner.
- Every task is proven non-trivial and solvable by `--check`: starter fails
  verification, reference solution passes.

## Caveats

- Free OpenRouter models are rate-limited and can disappear (that already
  killed hermit's v0.1.0 defaults once); a run may need `--resume` across
  windows, and model ids must be re-verified against the live catalog.
- Single run per task: pass rates have real variance. Treat differences of
  1–2 tasks as noise, not ranking.
- Tasks are small (one sitting, no large codebase navigation). This measures
  basic edit/run/verify competence, not SWE-bench-style work.
- Ceiling effect: glm-5.3 scored 20/20, so the current tasks don't separate
  strong models. Larger refactors, vaguer specs and more files are needed
  for the benchmark to discriminate.
- Requires `python3`, `node` (JS tasks), and `cargo` (Rust tasks) on PATH.

## Tasks

| ID | Category | Task |
|---|---|---|
| `js-debounce` | bugfix | Fix debounce trailing call |
| `js-event-emitter` | add-function | Implement EventEmitter |
| `js-groupby` | add-function | Implement groupBy |
| `js-pagination` | bugfix | Fix paginate off-by-one |
| `js-refactor-reducer` | refactor | Extract duplicated reducer logic |
| `js-retry` | bugfix | Fix async retry |
| `py-business-days` | bugfix | Fix add_business_days |
| `py-cache-ttl` | bugfix | Fix TTL cache expiry |
| `py-cli-wordfreq` | cli | Fix wordfreq CLI |
| `py-csv-parse` | bugfix | Fix quoted CSV field parsing |
| `py-discount` | bugfix | Fix tiered discount rounding |
| `py-interval-merge` | add-function | Implement merge_intervals |
| `py-json-cli` | cli | Implement JSON summary CLI |
| `py-lru-cache` | add-function | Implement LRUCache |
| `py-multi-file-config` | multi-file | Fix settings type across modules |
| `py-refactor-report` | refactor | Extract duplicated report formatting |
| `rust-median` | bugfix | Fix median for unsorted/even inputs |
| `rust-multi-file-stats` | multi-file | Fix cross-module stats crate |
| `rust-roman` | add-function | Implement roman_to_int |
| `shell-backup` | cli | Fix backup script quoting |
