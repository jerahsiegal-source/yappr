"""Run only through llm_tests::python_compat with an isolated baseline archive."""
import os, sys, json, threading
from pathlib import Path
from http.server import HTTPServer, BaseHTTPRequestHandler
from yappr import config, storage, llm, cleanup
import keyring

root = Path(os.environ["YAPPR_DATA_DIR"])
service = sys.argv[1]
assert service.startswith("yappr-compat-") and root.is_dir()
assert Path(config.__file__).resolve().is_relative_to(Path(os.environ["PYTHONPATH"]).resolve())
config.KEYRING_SERVICE = service
s = config.Store(root)
token = "google-refresh-token"
if sys.argv[2] == "read":
    assert s.settings.read_speed == 1.7 and s.settings.google_email == "me@example.com"
    assert s.dictionary == [{"word":"Café", "sounds_like":["cafe"]}]
    assert [x["text"] for x in storage.read_history(root)] == ["Rust", "Python"]
    assert llm.usage_summary(root/"usage.jsonl")["calls"] == 4
    for user in [*config.KEYRING_USERS.values(), token]:
        assert keyring.get_password(service, user) == "rust-λ-" + user
    print("Rust -> Python settings, dictionary, history, usage, 3 WinVault accounts OK")
    sys.exit()
s.settings.google_email = "me@example.com"
s.save_settings()
s.save_dictionary([{"word":"José", "sounds_like":["hose"]}])
storage.append_history(root, {"text":"Python"})
for user in [*config.KEYRING_USERS.values(), token]:
    keyring.set_password(service, user, "python-λ-" + user)
seen = []
class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        seen.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
        msg = {"id":"msg_x","type":"message","role":"assistant","model":"claude-haiku-5-5",
               "content":[{"type":"text","text":"Ok."}],"stop_reason":"end_turn",
               "usage":{"input_tokens":30,"output_tokens":5},
               "choices":[{"message":{"content":"Ok."}}]}
        data = json.dumps(msg).encode()
        self.send_response(200)
        self.send_header("Content-Type","application/json")
        self.send_header("Content-Length",str(len(data)))
        self.end_headers()
        self.wfile.write(data)
server = HTTPServer(("127.0.0.1",0), Handler)
threading.Thread(target=server.serve_forever,daemon=True).start()
base = "http://127.0.0.1:%d" % server.server_port
import anthropic
for provider in ["claude","openai"]:
    client = llm.make_llm(provider,base,"test","claude-haiku-5-5",0.1,0.5,root/"usage.jsonl")
    if provider == "claude":
        client._client = anthropic.Anthropic(api_key="test",base_url=base,max_retries=0)
    client.chat(cleanup.system_prompt(s.dictionary,["Bryan"]),cleanup.user_message("Ask José and Bryan."),kind="dictation",timeout=10,max_tokens=256)
server.shutdown()
(root/"requests.json").write_text(json.dumps(seen))
print("Python baseline", config.__file__, "anthropic",anthropic.__version__)
