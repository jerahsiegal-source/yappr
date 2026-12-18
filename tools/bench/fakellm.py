"""In-process stand-in for an OpenAI-compatible chat API on 127.0.0.1 (same replies as tools/fake_llm.py).

Dictation cleanup gets the dictation back unchanged; a meeting summary gets a fixed fake summary.
Only request sizes and timestamps are recorded (never the text), so no transcript reaches the evidence.
"""
from __future__ import annotations

import json
import re
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class FakeLLM:
    def __init__(self):
        self.requests: list[dict] = []
        outer = self

        class H(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_POST(self):
                n = int(self.headers.get("Content-Length", 0))
                raw = self.rfile.read(n)
                kind = "?"
                user = ""
                try:
                    body = json.loads(raw)
                    msgs = body.get("messages", [])
                    user = msgs[-1]["content"] if msgs else ""
                    if not isinstance(user, str):
                        user = json.dumps(user)
                except Exception:
                    pass
                m = re.search(r"<(dictation|transcript)>(.*)</\1>", user, re.S)
                if m:
                    kind = m.group(1)
                    reply = m.group(2).strip()
                else:
                    kind = "summary"
                    reply = "## Summary\n- (fake summary)\n## Next steps\n- [ ] (fake)"
                outer.requests.append({"t": time.time(), "path": self.path, "bytes": n, "kind": kind})
                out = json.dumps({"choices": [{"message": {"role": "assistant", "content": reply}}],
                                  "usage": {"prompt_tokens": len(user) // 4, "completion_tokens": len(reply) // 4}}).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(out)))
                self.end_headers()
                self.wfile.write(out)

        self.srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
        self.port = self.srv.server_address[1]
        threading.Thread(target=self.srv.serve_forever, name="fake-llm", daemon=True).start()

    @property
    def base_url(self) -> str:
        return f"http://127.0.0.1:{self.port}/v1"

    def close(self) -> None:
        self.srv.shutdown()
