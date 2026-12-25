"""Expose one fixed call to a trusted upstream MCP server as a registered job."""

import argparse
import asyncio
import json
from pathlib import Path
from urllib.parse import urlsplit

import httpx
from mcp import ClientSession
from mcp.client.streamable_http import streamable_http_client


def private_file(path):
    file = Path(path).resolve(strict=True)
    if not Path(path).is_absolute() or file.is_relative_to(Path.cwd()):
        raise ValueError("Keep the file outside the workspace")
    return file


async def invoke(args):
    url = urlsplit(args.url)
    if (
        url.scheme != "http"
        or url.hostname != "127.0.0.1"
        or not url.port
        or url.path != "/mcp"
        or url.username
        or url.password
        or url.query
        or url.fragment
    ):
        raise ValueError("Use a loopback MCP server on an explicit port")
    token = private_file(args.token_file).read_text().strip()
    payload = (
        json.loads(private_file(args.arguments).read_text()) if args.arguments else {}
    )
    if not token or not isinstance(payload, dict):
        raise ValueError("Provide a token and a JSON object")
    async with (
        httpx.AsyncClient(
            headers={"Authorization": "Bearer " + token},
            trust_env=False,
            follow_redirects=False,
            timeout=15,
        ) as client,
        streamable_http_client(args.url, http_client=client) as streams,
        ClientSession(streams[0], streams[1]) as session,
    ):
        await session.initialize()
        tools = await session.list_tools()
        names = sorted(tool.name for tool in tools.tools)
        if args.list:
            result = {"tools": names}
        elif args.tool in names:
            reply = await session.call_tool(args.tool, payload)
            if reply.isError:
                raise RuntimeError("Upstream tool failed")
            result = reply.structuredContent
            if result is None:
                result = {"text": [c.text for c in reply.content if c.type == "text"]}
        else:
            raise ValueError("Unknown upstream tool")
    encoded = json.dumps(result, ensure_ascii=False)
    if token in encoded or len(encoded.encode()) >= 96 * 1024:
        raise ValueError("Unsafe or oversized result")
    print(encoded)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("url")
    parser.add_argument("--token-file", required=True)
    target = parser.add_mutually_exclusive_group(required=True)
    target.add_argument("--list", action="store_true")
    target.add_argument("--tool")
    parser.add_argument("--arguments")
    asyncio.run(invoke(parser.parse_args()))
