"""Opt-in acceptance with a dedicated gateway, a provider and a human reviewer."""

import argparse
import time
import tomllib
from pathlib import Path

import httpx


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--home", type=Path, required=True)
    parser.add_argument("--send-test", choices=["telegram", "whatsapp"], required=True)
    args = parser.parse_args()
    channel = args.send_test
    config = tomllib.loads((args.home / "config.toml").read_text())
    admin = f"http://127.0.0.1:{config['admin_port']}/api/"
    key = (args.home / "admin.key").read_text().strip()
    with httpx.Client(trust_env=False) as client:

        def owner(operation, **values):
            return (
                client.post(
                    admin + operation,
                    headers={"Authorization": "Bearer " + key},
                    json=values,
                )
                .raise_for_status()
                .json()
            )

        state = owner("state")
        active = [
            k
            for k, x in state["channels"].items()
            if isinstance(x, dict) and x["enabled"]
        ]
        if (
            active != [channel]
            or not state["channels"]["owner_chat"]
            or not state["ai"]["settings"]["chat"]
            or state["policy"]["rules"]["list_files"] != "ask"
            or state["policy"]["paused"]
        ):
            raise SystemExit(
                "Use a test workspace with one active channel, owner chat, a model and Ask for list_files."
            )
        start = int(time.time())
        grant = owner(
            "issue",
            name="Live review",
            minutes=4,
            readonly=True,
            scope={"tools": ["list_files"], "jobs": []},
        )

        def call(tool, **params):
            payload = {
                "jsonrpc": "2.0",
                "method": "tools/call",
                "params": {"name": tool, "arguments": params},
                "id": 1,
            }
            resp = client.post(
                f"http://127.0.0.1:{config['mcp_port']}/mcp",
                headers={"Authorization": "Bearer " + grant["token"]},
                json=payload,
            )
            return resp.raise_for_status().json()["result"]["structuredContent"]

        try:
            rid = call("list_files")["id"]
            print(
                f"Approve the list_files card for agent #{grant['id']} in {channel}, then send /ask Reply with hello",
                flush=True,
            )
            for _ in range(90):
                time.sleep(2)
                events = owner("state")["events"]
                if (
                    any(
                        e["actor"] == channel
                        and e["operation"] == "owner_chat"
                        and e["outcome"] == "sent"
                        and e["at"] >= start
                        for e in events
                    )
                    and any(
                        e["actor"] == channel
                        and e["operation"] == f"decision {rid}"
                        and e["outcome"] == "approved"
                        for e in events
                    )
                    and call("approval_status", id=rid)["status"] == "approved"
                ):
                    assert "entries" in call("approval_resume", id=rid)
                    assert call("approval_resume", id=rid)["status"] == "consumed"
                    print(
                        "Chat delivery accepted and approval consumed once. Confirm the reply on the receiving phone."
                    )
                    return
            raise SystemExit("Timed out waiting for a decision and a chat delivery")
        finally:
            owner("revoke", id=grant["id"])


if __name__ == "__main__":
    main()
