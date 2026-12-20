#!/usr/bin/env python3
"""Scripted mock model for validating the eval harness without an API key.

Behaviour: if the task prompt mentions "median", it writes a correct
src/lib.rs via the write_file tool, then finishes. Every other task gets an
immediate text reply (no changes), so it should FAIL verification. A correct
harness run therefore records exactly one pass (rust-median) and the rest
fails. This proves scoring plumbing only; it says nothing about real models.

Usage: python3 evals/mock_model.py [port]   # default 18080
Then:  python3 evals/run_evals.py --models mock --base-url http://127.0.0.1:18080/v1 \
           --tasks rust-median,py-lru-cache
"""
import json
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

FIX = (
    "pub fn median(xs: &[f64]) -> f64 {\n"
    "    if xs.is_empty() { return 0.0; }\n"
    "    let mut v = xs.to_vec();\n"
    "    v.sort_by(|a, b| a.partial_cmp(b).unwrap());\n"
    "    let n = v.len();\n"
    "    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }\n"
    "}\n"
)


def sse(chunk):
    return f"data: {json.dumps(chunk)}\n\ndata: [DONE]\n\n"


def tool_call(name, args):
    return sse({"choices": [{"delta": {"tool_calls": [{
        "index": 0, "id": "c1", "type": "function",
        "function": {"name": name, "arguments": json.dumps(args)},
    }]}, "finish_reason": "tool_calls"}],
        "usage": {"prompt_tokens": 100, "completion_tokens": 20}})


def text(msg):
    return sse({"choices": [{"delta": {"content": msg}, "finish_reason": "stop"}],
                "usage": {"prompt_tokens": 100, "completion_tokens": 5}})


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        messages = body.get("messages", [])
        prompt = " ".join(str(m.get("content") or "") for m in messages)
        has_tool_result = any(m.get("role") == "tool" for m in messages)
        if "median" in prompt and not has_tool_result:
            payload = tool_call("write_file", {"path": "src/lib.rs", "content": FIX})
        elif "median" in prompt:
            payload = text("Fixed median.")
        else:
            payload = text("Done (mock: no changes made).")
        data = payload.encode()
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 18080
    print(f"mock model on http://127.0.0.1:{port}/v1", flush=True)
    HTTPServer(("127.0.0.1", port), Handler).serve_forever()
