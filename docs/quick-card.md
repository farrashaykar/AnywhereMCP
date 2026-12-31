# AnywhereMCP quick card

Print this page or keep it next to the computer. One page, four values, six steps.

## The four values

| Value | Where to find it | Example |
| --- | --- | --- |
| Console address | The desktop app opens its console; on `v1.0.2` open this local address in a browser | `http://127.0.0.1:8932/` |
| Owner key | Run `anywheremcp admin-key` on the host, or open `admin.key` in `~/.anywheremcp` | 64 hex characters |
| MCP address | **Connections** after the gateway starts | `http://127.0.0.1:8931/mcp` |
| Connection token | Shown once when you choose **Create token** | 64 hex characters |

Keep the owner key and connection token off chat messages, notes, screenshots and
public issues.

## Six steps

1. Start the gateway or open the desktop app.
2. Sign in with the owner key if the console asks for it.
3. Open **Connections** and choose **Add connection**. For a first trial use
   **Read only** and a **Timed lease** of 60 minutes.
4. Choose **Create token**. Copy the **MCP address** and the **connection
   token**. Optional: choose **Test connection**.
5. In your AI client's MCP or custom connector settings, paste the MCP address
   and send the connection token as a Bearer token in the `Authorization`
   header.
6. When a request appears under **Approvals** or **Overview**, review the
   evidence and choose **Approve once** or **Reject**.

## Safety in four lines

- One connection per AI client, so you can revoke one without affecting others.
- Check the path and preview before approving a write.
- Keep the owner API local; only the MCP route goes through an HTTPS tunnel you
  control.
- Use the red **Kill switch** if something looks wrong. It revokes every token
  and pauses access.

## If something does not work

| Problem | Check |
| --- | --- |
| Client cannot connect | Is the gateway running? Does the address end with `/mcp`? |
| Requests are rejected | Did you use the connection token, not the owner key? Is the token expired or revoked? |
| Nothing appears in Approvals | Check the tool rule in **Policies**. It may be Allow or Deny. |
| A request expired | Create a new request or raise the approval window in **Policies**. |
| Semantic search is missing | Connect an embedding model in **Models**, or use Keyword search. |

Bahasa Indonesia: [Kartu cepat](quick-card.id.md). More detail:
[Getting started](getting-started.md), [Models and memory](models.md),
[Approval channels](approvals.md).
