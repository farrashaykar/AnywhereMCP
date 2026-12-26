"""Identical upstream stdio MCP server for competitive benchmarks.

Every gateway under test launches this same script, so tool implementation,
payloads and semantics are equal across products.
"""

from datetime import datetime, timezone

from mcp.server.fastmcp import FastMCP

mcp = FastMCP("bench-upstream")


@mcp.tool()
def get_current_time() -> str:
    """Return the current UTC time as an ISO 8601 string."""
    return datetime.now(timezone.utc).isoformat()


@mcp.tool()
def echo(text: str) -> str:
    """Return the supplied text unchanged."""
    return text


if __name__ == "__main__":
    mcp.run(transport="stdio")
