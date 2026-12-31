# Getting started without a developer background

This guide is for the person who owns the computer and the workspace. You do
not need to read source code to use AnywhereMCP. You will copy a few commands,
open a local console, create one connection, and paste two values into your AI
client.

Bahasa Indonesia: [Panduan mulai](getting-started.id.md).

## What the pieces are

- **Gateway**: a small program on your computer that can read or change the
  workspace you choose. It keeps listening on this computer only.
- **Console**: the window where you approve requests, manage connections and
  change settings. In the published `v1.0.2` release it opens in your browser at
  `http://127.0.0.1:8932/`. The next desktop app on `main` opens the same console
  already signed in.
- **AI client**: the assistant you already use, such as a coding assistant or a
  chat tool that supports custom MCP servers. It gets its own connection token.
- **Owner key**: the password for the console. It is not the token you give to
  an AI client.

The workspace is just a folder. Start with a new folder that contains nothing
important.

## Before you begin

You need:

1. A computer running Windows 10 or newer, macOS, or Linux. Linux x86-64 with
   glibc 2.39 or newer has the simplest installer. Windows and macOS use the npm
   installer or a release binary.
2. Node.js 18 or newer if you install with npm. Node.js is only needed for the
   installer. The gateway itself is a native program.
3. An AI client that accepts a custom MCP server over Streamable HTTP with a
   Bearer token. Client menus differ, so look for labels such as **MCP**,
   **Custom connector**, **Remote server**, **Streamable HTTP** or **Headers**.
4. Optional: Ollama or another model server if you want semantic memory search
   or local chat. You can skip this and still use approvals and keyword search.

The published `v1.0.2` release includes the local browser console. The desktop
app on `main` is still an unsigned source preview; signed installers are not
published yet. If you do not use a terminal, use the released browser console or
ask someone to run the one-time install for you.

## Step 1: Install once

Open a terminal: **PowerShell** on Windows, or **Terminal** on macOS and Linux.

With Node.js installed, run:

```sh
npm i -g anywheremcp
```

Linux x86-64 also has a one-line installer:

```sh
curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh
```

Both installers download the official release binary and check its SHA-256
checksum. If a download fails or the checksum does not match, stop and retry
from the [releases page](https://github.com/farrashaykar/AnywhereMCP/releases).

To check the install, run:

```sh
anywheremcp --version
```

If the command is not found on Linux or macOS, add `~/.local/bin` to your PATH
or reopen the terminal.

## Step 2: Prepare a trial folder and start

In the terminal, create a new folder and start the gateway from it:

```sh
mkdir anywheremcp-trial
cd anywheremcp-trial
anywheremcp init .
```

Put one harmless file in that folder, for example `hello.txt` with the text
`Hello from the workspace`. Then start the gateway:

```sh
anywheremcp start
```

Keep this terminal window open while you use AnywhereMCP. On `v1.0.2`, `start`
prints the console address and opens it in your browser. If your browser does
not open, visit:

```text
http://127.0.0.1:8932/
```

On the desktop preview from `main`, open the desktop app instead. It reads the
owner key from the private state directory and signs in without typing the key.
Build and launch notes are in [Desktop app](../desktop/README.md).

## Step 3: Sign in to the console

Open a second terminal window, in any folder, and run:

```sh
anywheremcp admin-key
```

Copy the single line it prints and paste it into the console sign-in page. This
is the **owner key**. It stays on this computer. Never paste it into an AI
client, a note, a chat message or a screenshot.

In the desktop app, sign-in is automatic when the key file is valid. If the app
shows a path instead, the owner key file `admin.key` is in the private state
folder, usually `~/.anywheremcp`.

## Step 4: Add your first connection

In the console:

1. Choose **Connections**, then **Add connection**.
2. Give it a name you will recognize, such as `Trial assistant`.
3. Keep **Access** on **Read only** for the first test.
4. Keep **Lifetime** on **Timed lease** and use 60 minutes.
5. Choose **Create token**.
6. Copy both values shown in the panel:
   - the **MCP address**, usually `http://127.0.0.1:8931/mcp`;
   - the **connection token**. It is shown only once.
7. Optional: choose **Test connection** to check that the token is valid and
   see whether a read tool is allowed. It does not create an approval request.

If you close the panel before copying the token, you cannot see it again.
Revoke that connection and create a new one.

## Step 5: Connect your AI client

In your AI client's settings, find the place to add a custom MCP server or
remote connector. Use these values:

| Setting | Value |
| --- | --- |
| Transport or type | Streamable HTTP |
| Server address or URL | The MCP address copied from the console, usually `http://127.0.0.1:8931/mcp` |
| Authorization header | `Bearer` followed by one space and the connection token |

Some clients ask for a token in a separate field. In that case paste only the
connection token there. Other clients ask you to add a header named
`Authorization`; its value is `Bearer YOUR_TOKEN`.

Do not paste the owner key into the client. Do not put the token in a chat
message. If you share a screenshot or paste logs, hide both the token and the
owner key.

This local address works only on the same computer. For a remote client you
need an HTTPS tunnel or proxy that you control; see
[Connect a hosted AI web app](connect-ai-web.md),
[Built-in reverse tunnel](tunnel.md) and
[Connect a client](access.md#bring-a-tunnel).

## Step 6: Try one request and approve it

Ask your AI client to list the files in the workspace, or to read `hello.txt`.
The client sends a tool request to the gateway. Open **Overview** or
**Approvals** in the console.

A request that needs you waits with a summary and, for file changes, a preview.
Choose **Approve once** or **Reject**. The first decision wins. If you do
nothing, the request expires after the approval window, which starts at five
minutes. An AI agent cannot approve its own request.

After approval, the client continues and shows the result. Confirm the outcome
under **Overview** or **Activity**.

## Step 7: Finish the trial

When you are done:

1. Open **Connections** and choose **Revoke** on the trial connection.
2. Stop the gateway with `Ctrl+C` in the terminal window where it is running.
3. Close the browser tab. On the desktop app, choose **Quit** from the tray menu.

The trial folder stays on your computer. Delete it when you no longer need it.

## Everyday safety

- Use a separate connection for each AI client so you can revoke one without
  affecting the others.
- Prefer **Read only** and a short timed lease when you try a new client.
- Check the path and the preview before approving a write.
- Keep the owner key and connection tokens out of prompts, notes, screenshots
  and public issues.
- Keep the owner console local. Only the MCP address should be published through
  an HTTPS route you control.
- Point the gateway at a real checkout only after the trial works and you have
  read [Security](../SECURITY.md).

The red **Kill switch** in the console header stops everything at once. It
revokes every token, clears open requests, stops managed jobs, pauses access and
disables schedules, channels and connectors. The lock survives a restart. Steps
to recover are in [Emergency stop](access.md#emergency-stop).

## Optional add-ons

| If you want | Open | Read |
| --- | --- | --- |
| Approve requests from your phone | **Approvals**, then **Channels** | [Phone approvals in 2 minutes](approvals.md#approve-from-your-phone-in-2-minutes) |
| Search notes by meaning or chat locally | **Models** | [Model choices and device requirements](models.md#model-choices-and-hardware) |
| Keep notes and handoffs between sessions | **Memory** | [Models and memory](models.md) |
| Run the same jobs on a schedule | **Workflows** | [Jobs and workflows](workflows.md) |
| Reach the gateway from another network | **Connections** | [Built-in reverse tunnel](tunnel.md) or [Connect a client](access.md#bring-a-tunnel) |
| Use a web or hosted AI client | **Connections** | [Remote client and OAuth setup](access.md#use-an-oauth-authorization-server) |

Jobs and workflows are the most advanced area. They use fixed commands chosen
by whoever set up the gateway in `jobs.toml`. You can run existing workflows
without editing that file. **Job setup helper** on **Workflows** can validate
and save one new fixed-command job for you; restart the gateway afterward, then
change its rule under **Policies**. A technical helper is still useful for
Docker jobs, native connectors and custom adapters.

## If something does not work

| What you see | What to check |
| --- | --- |
| The AI client says it cannot connect | The address must include `/mcp` and use `http://127.0.0.1:8931/mcp` on the same computer. Is the gateway terminal still open? |
| The client connects but every request is rejected | Check that you pasted the connection token, not the owner key, and that the connection was not revoked or expired. |
| Nothing appears under Approvals | The tool rule may be **Allow** or **Deny**. Open **Policies** and check the rule. The client may also have used a tool that does not need approval. |
| A request expired | Create a new request from the client, or raise the approval window under **Policies** before the next request. |
| The browser console does not open | Open `http://127.0.0.1:8932/` manually. Make sure `anywheremcp start` is still running and the port was not changed. |
| Semantic search is unavailable | Connect an embedding model under **Models**, or switch memory search to **Keyword**. Keyword search needs no model. |
| A model is too slow or the computer swaps | Pick a smaller model. The guide in **Models** lists memory needs and suggestions for 8 GB laptops. |
| The tunnel will not connect | Check the server URL, the public hostname and that the pairing code came from `anywheremcp tunnel serve` and was not used before. See [Tunnel](tunnel.md). |
| You lost the owner key | On the gateway host, run `anywheremcp admin-key` or open `admin.key` in the private state folder. If the key was exposed, stop the gateway and replace it before continuing. |

## Words you will see in the console

| Word | Plain meaning |
| --- | --- |
| Connection | One AI client and the token it uses. Revoking a connection affects only that client. |
| Agent token | The secret value a client sends with each request. It is different from the owner key. |
| Lease | The time before a token expires. A timed lease ends on its own. No lease lasts until revoked. |
| Allow, Ask, Deny | Allow runs directly, Ask waits for your decision, Deny blocks the call. |
| Handoff | A short summary one assistant leaves for the next session. |
| Embeddings | An optional model that helps search find related meaning instead of exact words. |
| Loopback or local only | The service accepts connections from this computer only, not from the internet. |

The **Help & guide** button in the console sidebar repeats this walkthrough and
the glossary while the app is open.

## Where the files live

The workspace is the folder you chose. Settings, the owner key, notes, tokens
and audit records live in a private state folder outside the workspace, usually
`~/.anywheremcp`. Never copy `admin.key` or tokens into a client, note or
prompt. More detail is in [Security](../SECURITY.md) and
[Architecture](ARCHITECTURE.md).

For the next level of detail, see [Connect a client](access.md),
[Review a request from another device](approvals.md) and
[Models and memory](models.md). The usability review behind this guide is in
[Usability audit](USABILITY-AUDIT.md).
