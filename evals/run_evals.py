#!/usr/bin/env python3
"""Eval benchmark for hermit: 20 small coding tasks x models.

For each task x model: copy the starter into a temp dir, run
`hermit -p <prompt> --yolo --json -m <model> -C <dir>`, then run the task's
verify command in that dir. A task passes iff verify exits 0. Hermit's own
exit code is recorded but does not decide the score.

Stdlib only. Examples:
  python3 evals/run_evals.py --check                 # starter fails, reference solution passes
  OPENROUTER_API_KEY=... python3 evals/run_evals.py  # default free models
  python3 evals/run_evals.py --models qwen3-coder --base-url http://localhost:11434/v1
  python3 evals/run_evals.py --tasks py-lru-cache,js-retry --resume
"""
import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

EVALS_DIR = Path(__file__).resolve().parent
DEFAULT_MODELS = [
    "z-ai/glm-5.3:free",
    "nvidia/nemotron-3-ultra-550b-a55b:free",
    "google/gemma-4-31b-it:free",
]


def load_tasks(only=None):
    tasks = []
    for meta_path in sorted((EVALS_DIR / "tasks").glob("*/task.json")):
        meta = json.loads(meta_path.read_text())
        meta["dir"] = meta_path.parent
        if only is None or meta["id"] in only:
            tasks.append(meta)
    if only:
        missing = set(only) - {t["id"] for t in tasks}
        if missing:
            raise SystemExit(f"unknown task id(s): {', '.join(sorted(missing))}")
    return tasks


def run_verify(task, workdir, timeout=180):
    """Run the task's verify command in workdir. Returns (passed, output_tail)."""
    env = dict(os.environ, EVAL_TASK_DIR=str(task["dir"]))
    try:
        proc = subprocess.run(
            task["verify"], shell=True, cwd=workdir, env=env,
            capture_output=True, text=True, timeout=timeout,
        )
        return proc.returncode == 0, (proc.stdout + proc.stderr)[-2000:]
    except subprocess.TimeoutExpired:
        return False, f"verify timed out after {timeout}s"


def fresh_workdir(task):
    workdir = Path(tempfile.mkdtemp(prefix=f"hermit-eval-{task['id']}-"))
    shutil.copytree(task["dir"] / "starter", workdir, dirs_exist_ok=True)
    return workdir


def parse_json_summary(output):
    """Extract hermit's --json summary line (last JSON object line), or {}."""
    for line in reversed(output.splitlines()):
        line = line.strip()
        if line.startswith("{") and '"outcome"' in line:
            try:
                return json.loads(line)
            except json.JSONDecodeError:
                continue
    return {}


def hermit_env(base_url):
    """Isolated config: no user config, and fallback_models=[] so a pass is
    attributable to the model under test, not a silent fallback."""
    config_home = Path(tempfile.mkdtemp(prefix="hermit-eval-config-"))
    cfg = config_home / "hermit"
    cfg.mkdir(parents=True)
    (cfg / "config.toml").write_text("fallback_models = []\n")
    env = dict(os.environ, XDG_CONFIG_HOME=str(config_home))
    if base_url:
        env["HERMIT_BASE_URL"] = base_url
    return env


def run_one(task, model, hermit_bin, base_url, timeout):
    workdir = fresh_workdir(task)
    env = hermit_env(base_url)
    cmd = [hermit_bin, "-p", task["prompt"], "--yolo", "--json",
           "-m", model, "-C", str(workdir)]
    start = time.monotonic()
    timed_out = False
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True,
                              timeout=timeout, env=env)
        exit_code, output = proc.returncode, proc.stdout + proc.stderr
    except FileNotFoundError:
        exit_code, output = None, f"hermit binary not found: {hermit_bin}"
    except subprocess.TimeoutExpired as e:
        timed_out = True
        exit_code = None
        output = (e.stdout or b"").decode(errors="replace") if isinstance(e.stdout, bytes) else (e.stdout or "")
    wall = time.monotonic() - start
    summary = parse_json_summary(output)
    # No --json summary and no timeout means hermit never finished a run:
    # bad binary/flag, API error (404, 429), crash. That says nothing about
    # the model, so record it as a harness error instead of a model failure.
    error = None if (summary or timed_out) else (
        f"hermit exited {exit_code} without a summary: "
        + (output.strip().splitlines() or ["(no output)"])[-1][:200])
    passed, verify_out = run_verify(task, workdir)
    if error:
        passed = False
    result = {
        "task": task["id"], "model": model, "passed": passed, "error": error,
        "hermit_exit": exit_code, "timed_out": timed_out,
        "wall_seconds": round(wall, 1),
        "outcome": summary.get("outcome"),
        "steps": summary.get("steps"),
        "prompt_tokens": summary.get("prompt_tokens"),
        "completion_tokens": summary.get("completion_tokens"),
    }
    if not passed:
        result["verify_output_tail"] = verify_out
        result["hermit_output_tail"] = output[-2000:]
    shutil.rmtree(workdir, ignore_errors=True)
    return result


def check_tasks(tasks):
    """Prove every task is solvable and non-trivial: starter must FAIL verify,
    starter + reference solution (evals/solutions/<id>) must PASS."""
    failures = []
    for task in tasks:
        workdir = fresh_workdir(task)
        starter_passed, _ = run_verify(task, workdir)
        solution = EVALS_DIR / "solutions" / task["id"]
        shutil.copytree(solution, workdir, dirs_exist_ok=True)
        # copytree preserves mtimes; cargo would skip rebuilding overlaid files.
        for p in solution.rglob("*"):
            if p.is_file():
                os.utime(workdir / p.relative_to(solution), None)
        solution_passed, out = run_verify(task, workdir)
        shutil.rmtree(workdir, ignore_errors=True)
        ok = (not starter_passed) and solution_passed
        print(f"{'ok  ' if ok else 'FAIL'} {task['id']}: "
              f"starter={'pass' if starter_passed else 'fail'} "
              f"solution={'pass' if solution_passed else 'fail'}")
        if not ok:
            failures.append(task["id"])
            if not solution_passed:
                print(out)
    return failures


def summarize(results):
    """Pass rate counts only scored runs; harness errors are shown separately
    so a broken run can't masquerade as a weak model."""
    lines = ["| Model | Pass | Errors | Median wall (s) | Median tokens |",
             "|---|---|---|---|---|"]
    models = sorted({r["model"] for r in results})
    for model in models:
        rs = [r for r in results if r["model"] == model and not r.get("error")]
        errors = sum(1 for r in results if r["model"] == model and r.get("error"))
        passed = sum(1 for r in rs if r["passed"])
        walls = [r["wall_seconds"] for r in rs]
        tokens = [(r["prompt_tokens"] or 0) + (r["completion_tokens"] or 0)
                  for r in rs if r["prompt_tokens"] is not None]
        med_wall = f"{statistics.median(walls):.1f}" if walls else "-"
        med_tok = f"{int(statistics.median(tokens))}" if tokens else "-"
        lines.append(f"| `{model}` | {passed}/{len(rs)} | {errors} | {med_wall} | {med_tok} |")
    return "\n".join(lines)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--models", default=",".join(DEFAULT_MODELS),
                    help="comma-separated model ids")
    ap.add_argument("--tasks", help="comma-separated task ids (default: all)")
    ap.add_argument("--base-url", help="OpenAI-compatible base URL, e.g. http://localhost:11434/v1 for Ollama")
    ap.add_argument("--hermit-bin", default=os.environ.get("HERMIT_BIN", "hermit"))
    ap.add_argument("--timeout", type=int, default=300, help="per-task hermit timeout, seconds")
    ap.add_argument("--out", default=str(EVALS_DIR / "results.json"))
    ap.add_argument("--resume", action="store_true",
                    help="skip task x model pairs already in --out")
    ap.add_argument("--max-rate-limited", type=int, default=3,
                    help="stop after this many 429 errors in a row (quota is gone; "
                         "rerun later with --resume). 0 = never stop")
    ap.add_argument("--check", action="store_true",
                    help="only verify starter-fails / solution-passes for each task")
    args = ap.parse_args(argv)

    tasks = load_tasks(args.tasks.split(",") if args.tasks else None)
    if args.check:
        failures = check_tasks(tasks)
        print(f"\n{len(tasks) - len(failures)}/{len(tasks)} tasks valid")
        return 1 if failures else 0

    models = [m.strip() for m in args.models.split(",") if m.strip()]
    results = []
    done = set()
    if args.resume and Path(args.out).exists():
        results = json.loads(Path(args.out).read_text()).get("results", [])
        # Errored runs get retried; only scored runs count as done.
        results = [r for r in results if not r.get("error")]
        done = {(r["task"], r["model"]) for r in results}

    rate_limited = 0
    try:
        for model in models:
            for task in tasks:
                if (task["id"], model) in done:
                    continue
                print(f"run  {model} {task['id']} ...", flush=True)
                result = run_one(task, model, args.hermit_bin, args.base_url, args.timeout)
                results.append(result)
                status = "ERROR" if result["error"] else ("PASS" if result["passed"] else "fail")
                print(f"     {status} ({result['wall_seconds']}s, outcome={result['outcome']})")
                if result["error"]:
                    print(f"     {result['error']}")
                # Write after every run so a rate-limit death loses nothing.
                Path(args.out).write_text(json.dumps(
                    {"results": results}, indent=2) + "\n")
                is_429 = bool(result["error"]) and "429" in result["error"]
                rate_limited = rate_limited + 1 if is_429 else 0
                if args.max_rate_limited and rate_limited >= args.max_rate_limited:
                    print(f"\nstopping: {rate_limited} rate-limited runs in a row. "
                          "Rerun later with --resume.")
                    raise StopIteration
    except (KeyboardInterrupt, StopIteration) as e:
        if isinstance(e, KeyboardInterrupt):
            print("\ninterrupted; completed runs are saved, rerun with --resume")

    print("\n" + summarize(results))
    print(f"\nFull results: {args.out}")
    errored = sum(1 for r in results if r.get("error"))
    if errored:
        print(f"{errored} run(s) hit harness errors (not scored); "
              "fix the cause and rerun with --resume to retry them")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
