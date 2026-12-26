"""Like-for-like gateway comparison on one runner. Best-effort adapters.

Same upstream stdio server (tests/echo_server.py), same Streamable HTTP client,
same payloads, three trials. Products that cannot be started or configured are
recorded as blocked with the reason and a reproduction procedure; no number is
invented for them. Image digests and runner specs are recorded for every run.
"""

import json
import os
import platform
import statistics
import subprocess
import sys
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from time import perf_counter

import httpx

HERE = Path(__file__).resolve().parent
ECHO = HERE / "echo_server.py"
TOKEN = "eval-compare-token"
TRIALS = 3


def run(*args, **kw):
    return subprocess.run(args, capture_output=True, text=True, **kw)


def docker(*args):
    return run("docker", *args)


def digest(image):
    pull = docker("pull", "-q", image)
    if pull.returncode != 0:
        raise Blocked(f"cannot pull {image}: {pull.stderr.strip()[:200]}")
    inspect = docker("inspect", "--format", "{{index .RepoDigests 0}}", image)
    return inspect.stdout.strip() or image


class Blocked(Exception):
    pass


def wait_http(url, headers=None, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            reply = httpx.get(url, headers=headers or {}, timeout=2, trust_env=False)
            if reply.status_code < 500:
                return
        except httpx.HTTPError:
            pass
        time.sleep(1)
    raise Blocked(f"{url} never became ready")


def container_rss_kib(name):
    stats = docker("stats", "--no-stream", "--format", "{{.MemUsage}}", name)
    if stats.returncode != 0:
        return None
    value = stats.stdout.split("/")[0].strip()
    try:
        number, unit = value.split()
        factor = {"KiB": 1, "MiB": 1024, "GiB": 1024 * 1024, "kB": 1, "MB": 1024, "GB": 1024 * 1024}
        return round(float(number) * factor.get(unit, 1))
    except ValueError:
        return None


def start_docker_gateway():
    image = "docker/mcp-gateway:v0.44.3"
    reference = digest(image)
    config = HERE / "competitive-docker.yaml"
    config.write_text(
        "servers:\n"
        "  eval:\n"
        "    command:\n"
        f"      - {sys.executable}\n"
        f"      - {ECHO}\n"
    )
    name = "eval-docker-gw"
    docker("rm", "-f", name)
    started = docker(
        "run", "-d", "--name", name, "-p", "8811:8811",
        "-v", "/var/run/docker.sock:/var/run/docker.sock",
        "-v", f"{config}:/config/servers.yaml:ro",
        "-e", f"MCP_GATEWAY_AUTH_TOKEN={TOKEN}",
        "-e", "DOCKER_MCP_IN_CONTAINER=1",
        image,
        "--transport=streaming", "--port=8811", "--servers=eval",
        "--config=/config/servers.yaml",
    )
    if started.returncode != 0:
        raise Blocked(f"docker gateway start failed: {started.stderr.strip()[:200]}")
    wait_http("http://127.0.0.1:8811/health")
    return name, "http://127.0.0.1:8811/mcp", {"Authorization": f"Bearer {TOKEN}"}, reference


def start_bifrost():
    image = "maximhq/bifrost:latest"
    reference = digest(image)
    config = HERE / "competitive-bifrost.json"
    config.write_text(json.dumps({
        "client": {"port": 8080, "host": "0.0.0.0"},
        "mcp_servers": [
            {"name": "eval", "connection_type": "stdio",
             "command": sys.executable, "args": [str(ECHO)]},
        ],
    }))
    name = "eval-bifrost"
    docker("rm", "-f", name)
    started = docker(
        "run", "-d", "--name", name, "-p", "8080:8080",
        "-v", f"{config}:/app/config.json:ro",
        image,
    )
    if started.returncode != 0:
        raise Blocked(f"bifrost start failed: {started.stderr.strip()[:200]}")
    wait_http("http://127.0.0.1:8080/health")
    return name, "http://127.0.0.1:8080/mcp", {}, reference


def start_obot():
    image = "ghcr.io/obot-platform/obot:v0.30.0"
    reference = digest(image)
    name = "eval-obot"
    docker("rm", "-f", name)
    started = docker(
        "run", "-d", "--name", name, "-p", "8080:8080",
        "-v", "obot-eval-data:/data",
        "-v", "/var/run/docker.sock:/var/run/docker.sock",
        "-e", "OBOT_SERVER_ENABLE_AUTHENTICATION=true",
        "-e", f"OBOT_BOOTSTRAP_TOKEN={TOKEN}",
        image,
    )
    if started.returncode != 0:
        raise Blocked(f"obot start failed: {started.stderr.strip()[:200]}")
    wait_http("http://127.0.0.1:8080/api/healthz")
    raise Blocked(
        "Obot requires IdP/local-provider setup plus vMCP and server registration "
        "through its API before an MCP endpoint exists; automated configuration is "
        "not implemented here. Procedure: docs.obot.ai/v0.30.0 installation + "
        "mcp-gateway connect-clients, then point the same client at /mcp-connect/{id}."
    )


PRODUCTS = {
    "docker-mcp-gateway": start_docker_gateway,
    "bifrost": start_bifrost,
    "obot": start_obot,
}


def parse_reply(reply):
    if reply.status_code != 200:
        raise Blocked(f"HTTP {reply.status_code}: {reply.text[:200]}")
    if "text/event-stream" in reply.headers.get("content-type", ""):
        for line in reply.text.splitlines():
            if line.startswith("data:"):
                return json.loads(line[5:].strip())
        raise Blocked("SSE response without a data line")
    return reply.json()


def measure(base, headers):
    client = httpx.Client(trust_env=False, timeout=30, headers={
        **headers, "Accept": "application/json, text/event-stream",
    })
    payload = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "evaluation", "version": "1"},
    }}
    began = perf_counter()
    reply = client.post(base, json=payload)
    init_ms = 1000 * (perf_counter() - began)
    if "result" not in parse_reply(reply):
        raise Blocked(f"initialize rejected: {reply.text[:200]}")
    session = reply.headers.get("mcp-session-id")
    if session:
        client.headers["mcp-session-id"] = session
    lat = []
    for _ in range(30):
        began = perf_counter()
        call = client.post(base, json={"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                                       "params": {"name": "echo", "arguments": {"text": "ping"}}})
        lat.append(1000 * (perf_counter() - began))
        if "result" not in parse_reply(call):
            raise Blocked(f"tools/call rejected: {call.text[:200]}")
    with ThreadPoolExecutor(8) as pool:
        began = perf_counter()
        codes = list(pool.map(lambda _: client.post(base, json={
            "jsonrpc": "2.0", "id": 3, "method": "tools/list",
        }).status_code, range(200)))
        elapsed = perf_counter() - began
    client.close()
    return {
        "initialize_ms": round(init_ms, 3),
        "tool_call": {
            "p50_ms": round(statistics.median(lat), 3),
            "p95_ms": round(sorted(lat)[int(0.95 * (len(lat) - 1))], 3),
            "max_ms": round(max(lat), 3),
        },
        "tools_list_rps": round(200 / elapsed, 1),
        "tools_list_non200": sum(c != 200 for c in codes),
    }


class Competitive(unittest.TestCase):
    def test_compare(self):
        results = {}
        for product, starter in PRODUCTS.items():
            entry = {"product": product, "trials": []}
            name = None
            try:
                name, base, headers, reference = starter()
                entry["image"] = reference
                entry["idle_rss_kib"] = container_rss_kib(name)
                for _ in range(TRIALS):
                    try:
                        trial = measure(base, headers)
                    except (httpx.HTTPError, ValueError, KeyError) as exc:
                        raise Blocked(f"measurement failed: {exc}") from exc
                    trial["peak_rss_kib"] = container_rss_kib(name)
                    entry["trials"].append(trial)
                entry["status"] = "measured"
            except Blocked as exc:
                entry["status"] = "blocked"
                entry["reason"] = str(exc)
            finally:
                if name:
                    docker("rm", "-f", name)
            results[product] = entry
        out = Path(os.environ.get("AMCP_EVAL_COMPARE_OUT", "evaluation-results/competitive"))
        out.mkdir(parents=True, exist_ok=True)
        report = {
            "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "platform": platform.platform(),
            "cpu_count": os.cpu_count(),
            "upstream": "tests/echo_server.py (identical stdio server for every product)",
            "transport": "Streamable HTTP",
            "trials": TRIALS,
            "products": results,
        }
        (out / "competitive.json").write_text(json.dumps(report, indent=2) + "\n")
        print(json.dumps({k: v["status"] for k, v in results.items()}))
        self.assertTrue(any(v["status"] == "measured" for v in results.values()),
                        "no product could be measured; see reasons in competitive.json")


if __name__ == "__main__":
    unittest.main()
