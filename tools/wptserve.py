# Starts the Web Platform Tests' own server (wptserve, from servo/tests/wpt/tests/tools: nothing
# downloaded) for Phai Browser's runner, so tests that need its Python handlers, its pipes
# (?pipe=header(...)), a second host or its stash can run:
#
#   python tools/wptserve.py            (then, in another shell)
#   $env:PHAI_WPT_BASE = "http://localhost:8000/"; $env:HOST_FILE = "servo-deps/wpt-hosts"
#   servo/target/release/phai-browser.exe --wpt servo/tests/wpt/tests out.jsonl fetch/orb 4
#
# - our own testharnessreport.js (tools/wpt/testharnessreport.js) is mounted over the suite's,
#   so the runner reads every subtest's result as with its own server;
# - no HTTPS (the suite's certificates need the `cryptography` package, not here);
# - the test hosts (www.localhost, www1.localhost...) are written to servo-deps/wpt-hosts for
#   Servo's HOST_FILE, as the system does not resolve them.
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
ROOT = os.path.join(REPO, "servo", "tests", "wpt", "tests")
PORTS = [8000, 8001]

HOSTS = ["localhost", "www.localhost", "www1.localhost", "www2.localhost",
         "xn--n8j6ds53lwwkrqhv28a.localhost", "xn--lve-6lad.localhost",
         "not-web-platform.test", "www.not-web-platform.test", "www1.not-web-platform.test",
         "www2.not-web-platform.test", "xn--n8j6ds53lwwkrqhv28a.not-web-platform.test",
         "xn--lve-6lad.not-web-platform.test"]


def config():
    path = os.path.join(REPO, "servo-deps", "wptserve.json")
    ports = {name: [] for name in ["https", "https-public", "http-public", "http-local", "https-local",
                                    "http-private", "https-private", "ws", "wss", "h2", "webtransport-h3"]}
    ports["http"] = PORTS
    data = {
        "browser_host": "localhost",
        "server_host": "127.0.0.1",
        "alternate_hosts": {"alt": "not-web-platform.test"},
        "ssl": {"type": "none"},
        "check_subdomains": False,
        "ports": ports,
        "aliases": [{"url-path": "/resources/testharnessreport.js",
                     "local-dir": os.path.join(HERE, "wpt")}],
    }
    with open(path, "w", encoding="utf-8") as f:
        json.dump(data, f, indent=1)
    with open(os.path.join(REPO, "servo-deps", "wpt-hosts"), "w", encoding="utf-8") as f:
        f.write("".join(f"127.0.0.1 {host}\n" for host in HOSTS))
    return path


if __name__ == "__main__":
    sys.path.insert(0, os.path.join(ROOT, "tools"))
    os.chdir(ROOT)
    import localpaths  # noqa: F401  (the suite's own third_party packages)
    from serve import serve
    args = serve.get_parser().parse_args(["--config", config()])
    serve.run(**vars(args))
