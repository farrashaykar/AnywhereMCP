"""Identical upstream MCP server for competitive evaluations.

Every gateway under test connects to this same server (stdio locally, or the
eval-upstream container over Streamable HTTP), so tool implementation,
payloads and semantics are equal across products.
"""

import sys
from datetime import datetime, timezone

from mcp.server.fastmcp import FastMCP

mcp = FastMCP("eval-upstream")


@mcp.tool()
def get_current_time() -> str:
    """Return the current UTC time as an ISO 8601 string."""
    return datetime.now(timezone.utc).isoformat()


@mcp.tool()
def echo(text: str) -> str:
    """Return the supplied text unchanged."""
    return text


if __name__ == "__main__":
    if "--http" in sys.argv:
        mcp.settings.host = "0.0.0.0"
        mcp.settings.port = int(sys.argv[sys.argv.index("--http") + 1])
        mcp.run(transport="streamable-http")
    else:
        mcp.run(transport="stdio")
