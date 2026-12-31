# Review a request from another device

Use the desktop console or CLI on the host to start. Both work without accounts
at a messaging provider. For remote decisions, you can also enable Telegram,
WhatsApp Business Platform or a signed webhook. These adapters are experimental. The
test suite uses local replicas of the provider endpoints.

Channel credentials can be entered directly in the desktop console under
**Approvals → Channels → Set up**. Values are written to the private
`service.env` file and never returned to the console. Restart the gateway after
saving, enable the channel switch, then use **Send test notification** to check
delivery. The CLI `secret set` and environment variable paths below remain
available for headless hosts.

![Earlier Night Watch capture of the approval queue in a test workspace with a pending write diff and a registered job request](approvals.png)

*Earlier Night Watch console capture; the current Daylight console keeps the
same approval queue.*

## Who can decide

A request appears only when a tool rule is set to **Ask** and the connection
is eligible to use that tool. An agent cannot approve its own request. The
operator can always reject it or inspect the complete arguments locally.

| Operation | Messaging buttons | Local console or CLI |
| --- | --- | --- |
| Git status, Git diff statistics, workspace root listing | Approve once or reject | Approve once or reject |
| Other directory listings and file reads | Reject by default. Approve once if the path can be shown and sharing is enabled. | Approve once or reject |
| Writes, shared memory, handoffs, jobs, virtual desktop and connectors | Reject only | Approve once or reject |

## Approve from your phone in 2 minutes

This uses Telegram because it needs no inbound port. The desktop console can
stay closed; keep the gateway process running.

1. Create a dedicated bot with BotFather, then get your numeric Telegram user
   ID. In the desktop console open **Approvals → Channels**, expand
   **Set up Telegram**, paste the bot token and owner user ID, and choose
   **Save Telegram**. Values go into the private `service.env` file and are
   never returned to the console. Restart the gateway: choose **Quit** from
   the tray and open the app again, or restart the service. Headless users can
   still run `anywheremcp secret set AMCP_TELEGRAM_TOKEN` and
   `anywheremcp secret set AMCP_TELEGRAM_OWNER`.
2. After restart, enable Telegram with the channel switch in **Approvals →
   Channels**, or run `anywheremcp channels telegram on`. Channels start off.
   Use **Send test notification** to confirm the bot can reach your chat.
3. In **Policies** set `list_files` to **Ask**, or edit the JSON from
   `anywheremcp policy` and apply it with `anywheremcp policy FILE`.
4. Issue a short read-only token and call `list_files`:
   ```sh
   anywheremcp issue phone-test --read-only --minutes 5 --tool list_files
   ```
   Send `list_files` with `{}` from the client. Telegram receives a card.
   Tap **Approve once** or **Reject**. The first valid decision wins. Have the
   agent call `approval_resume` with the request ID to read the result.
5. Restore your preferred `list_files` rule and turn Telegram off when the
   trial is done. The test proves delivery and decision without opening the
   console. Nothing is approved from a model reply, and writes, memory edits
   and jobs still require local review.

By default the provider receives the numeric agent ID, tool name, time remaining
at dispatch, a per-message button identifier and the destination needed to deliver
the alert. The root listing shows a generic workspace label. Alerts omit agent
names, file contents, notes, job arguments, credentials and output.

Setting `AMCP_SHARE_PATHS=true` on the host allows enabled providers to see
eligible relative paths on read requests. Paths must pass the workspace filter,
fit in 180 bytes and use ASCII letters, digits, spaces, dots, hyphens or slashes.
Leave this off if filenames could expose private information. Changing this flag
requires re-enabling the channels after restarting.

## Telegram

1. Create a dedicated bot using Telegram's BotFather. Start a private chat with it.
2. Set `AMCP_TELEGRAM_TOKEN` to the bot token and `AMCP_TELEGRAM_OWNER` to
   your numeric Telegram user ID. Use the owner's ID, not the bot ID.
   `anywheremcp secret set NAME` stores either value with a hidden prompt.
3. Restart the gateway. In **Approvals → Approval channels**, turn on Telegram.
4. Run the test below. If no message arrives, check **Activity** for a failed
   poll or notification. A bot with a webhook or another polling process cannot
   reliably deliver updates here.

The gateway uses [Telegram long polling](https://core.telegram.org/bots/api#getupdates).
It accepts button callbacks only from the configured sender in that sender's
private chat, on the message the bot sent. No inbound Telegram port is required.

## WhatsApp Business Platform

Use a dedicated Meta app and a Cloud API phone number. The owner's WhatsApp
account receives the buttons. An ordinary WhatsApp account alone cannot host
the integration. Check [Meta's Cloud API documentation](https://developers.facebook.com/docs/whatsapp/cloud-api/)
for access, supported versions and messaging charges.

Set these in the service environment on the host. Keep all credentials out of
the workspace, screenshots and shell history.

| Variable | Value |
| --- | --- |
| `AMCP_WA_TOKEN` | Cloud API access token with permission to send messages |
| `AMCP_WA_PHONE_ID` | Sender's phone number ID from Meta |
| `AMCP_WA_OWNER` | Recipient's WhatsApp ID, digits only including country code |
| `AMCP_WA_VERSION` | Supported Graph API version, in the form `vNN.0` |
| `AMCP_WA_APP_SECRET` | Meta application secret for validating signed callbacks |
| `AMCP_WA_VERIFY_TOKEN` | Separate, random webhook verification string of at least 24 characters |
| `AMCP_WA_PORT` | Optional dedicated loopback listener. Defaults to 8933. |

1. Restart the gateway. The webhook listener starts when configured so Meta
   can verify it before you enable delivery.
2. Route only the public HTTPS path `/webhooks/whatsapp` to the same path
   at `http://127.0.0.1:8933`. Keep the MCP and admin listeners private.
   Pass the original POST body and `X-Hub-Signature-256` header unchanged.
   Disable query logging on this route because the verification GET carries a token.
3. In Meta's webhook settings, use that URL and the same verification token.
   Subscribe to messages for the business account.
4. From the designated recipient's account, message the business number to open
   the customer service window. This adapter sends interactive messages within
   that window. It does not send templates to reopen a closed window.
5. Turn on WhatsApp in the console. Try the test below. If delivery fails,
   check the service window, token, phone number ID and version. Review the
   original request locally while investigating.

The webhook checks the signature, account phone number ID, recipient, original
message ID and button identifier. Plain text cannot approve an action. The gateway ignores duplicate
decisions. A successful webhook HTTP response alone does not confirm a decision.

## Test the flow

Set `list_files` to **Ask** in **Policies**. Issue a read-only token and have
the client call `list_files` with `{}`. Confirm the card names the expected
agent number and operation. Approve it in one place. On the original connection,
call `approval_resume` with the request ID. Repeat the call and check that the
response reports `consumed`. Restore your preferred listing rule afterwards.

The first valid decision wins. A second click, even on another channel, cannot
reverse it. Approval does not execute a tool until the original agent resumes.
The request expires at the earlier of its approval deadline and token expiry.
The gateway accepts up to eight outstanding requests per token and 32 in total.
Identical pending requests share a single ID.

## CLI reference

Run these commands with the same state directory as the daemon.

```sh
anywheremcp channels
anywheremcp channels telegram on
anywheremcp channels whatsapp on
anywheremcp approvals
anywheremcp channels telegram off
anywheremcp channels whatsapp off
```

Use `anywheremcp approve REQUEST_ID` or `anywheremcp reject REQUEST_ID` after
reviewing the request. Do not paste the output of `approvals` into a public issue.

Enabling a channel applies to future requests only. Turning it off invalidates
all of its buttons, including those on messages still in transit. Changing a
recipient disables that route on restart. Restarting expires open requests.
If the provider rejects a send, the gateway records the failure without logging
its HTTP response and leaves the request available locally. Check the local
queue for the authoritative state. Old cards can remain visible in chat.

## Owner chat

Set `AMCP_OWNER_CHAT=true`, select a chat model and restart. Re-enable
the private channels after reviewing their destinations. Send `/ask Summarize
what an MCP scope does`. The selected model receives the prompt. It receives
no shared notes, history or tool definitions through this command. The
provider receives the reply, shortened to 1,800 characters. Avoid sensitive
prompts. Commands require the configured sender and a fresh provider timestamp
within two minutes. The gateway deduplicates message IDs across restarts.

For a named task, create a separate write-capable token scoped exclusively
to registered `run_task` jobs. For instance, issue `anywheremcp issue phone
--write --job lint --minutes 30`. Set `AMCP_CHAT_JOB_TOKEN` to the token
in the host environment. Restart and re-enable the channel. Send `/run lint`.
If the rule is Ask, review the job locally and send `/resume REQUEST_ID`.
The reply reports the outcome and omits job output. Model replies cannot
initiate jobs. A token scoped to other tools or an unrestricted token is
rejected for job commands.

## Signed webhook

Use a dedicated HTTPS receiver. Set `AMCP_WEBHOOK_URL`, a high-entropy
`AMCP_WEBHOOK_SECRET` of at least 32 bytes and optionally `AMCP_WEBHOOK_PORT`
(default 8934). Expose only `POST /webhooks/decision` on this separate
listener. The URL must have no user info, query or fragment. Enable
**Webhook** in the console after restart.

1. The gateway posts a UTF-8 JSON object with `nonce`, `card` and
   `can_approve`. Verify `X-AMCP-Signature` as the hex HMAC-SHA256 of
   ASCII `notify.` followed by the exact request bytes. Use the configured
   secret bytes and a constant-time comparison. Acknowledge with 2xx.
2. Authenticate the reviewer in your integration. Present the card and
   offer approval only if `can_approve` is true. Wait for the human decision.
3. Send `{"nonce":"RECEIVED_NONCE","action":"reject"}` or an eligible
   `approve` decision to the callback. Sign the exact bytes with the same
   procedure using the prefix `decide.`. Set `X-AMCP-Signature` on the POST.
4. HTTP 204 means applied. A 403 means invalid authentication. A 409 means
   the request was unavailable or required local review. Confirm state locally.

The secret is equivalent to decision authority on eligible cards. Rotate it
after a suspected exposure. Never sign an automatic approval from model output.

## ntfy notifications

Set `AMCP_NTFY_URL` to a private HTTPS topic endpoint, restart and enable
**ntfy**. Use a self-hosted server on a private network or a protected relay.
The adapter sends plain text and supplies no authentication headers. Public
topics can disclose activity. Review and decide in the console.

## Live acceptance

Use a disposable checkout with a dedicated test account. Enable just one
provider, select a chat model, enable owner chat and set `list_files` to Ask.
Run `python tests/live_channels.py --home PATH --send-test telegram`.
The test sends a real approval card. Approve from the designated account,
send the requested chat message and check the reply. The script checks a
single resume, checks replay and revokes the trial grant. Repeat with
`whatsapp` after configuring the webhook and opening a service window.
Keep real credentials out of pull request CI.
