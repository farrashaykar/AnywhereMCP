# Connect data without giving an agent a shell

Use a native connector when the client needs a short, predictable answer.
For example, a release reviewer can see ten commit subjects and an inventory
summary without gaining access to SQL or the full repository history.

## Configure a source

Put the definitions you need in `jobs.toml` in the **private state directory**.
The absolute database path below is an example. Point it at an existing file
or omit that section. Native jobs use `connector_call` and `seconds = 10`.
Keep executable paths, arguments and container options out of these entries.

```toml
[commits]
tool = "connector_call"
seconds = 10
connector = { kind = "git_log" }

[stock]
tool = "connector_call"
seconds = 10
connector = { kind = "sqlite", database = "/srv/reports/inventory.db", view = "public_stock" }

[project]
tool = "connector_call"
seconds = 10
connector = { kind = "github", repository = "example/project" }
```

1. Run `anywheremcp doctor` and restart. Open **Jobs → Connectors**.
2. Review the source and enable the connection. For GitHub, save a credential
   first. A new or changed definition starts disabled.
3. Under **Policies**, change `connector_call` from **Deny** to **Ask**.
4. Issue a narrow token with `anywheremcp issue reviewer --write --job commits
   --minutes 10`. The write-capable flag permits requests for jobs. The
   explicit scope restricts this token to the selected job.
5. Call `connector_call` with `{"name":"commits"}`. Review the request locally
   and resume it with the same token.

**Git** uses the system Git executable in the trusted workspace. It returns
abbreviated hashes and subjects. Review repository configuration and commit
messages before sharing them.

**SQLite** opens the configured database read-only. Create the reporting view
yourself, for instance `CREATE VIEW public_stock AS SELECT sku, quantity FROM
inventory`. Choose the columns and order in that view. Results are limited to
100 rows, a roughly 96 KiB response budget and two seconds of query execution.
The connector rejects binary values, arbitrary SQL and direct table names.
Use a trusted reporting copy. Avoid pointing at a database writable by agents.

**GitHub** calls the repository metadata endpoint on `api.github.com` with
redirects disabled. It returns the default branch, open issue count (which can
include pull requests) and push timestamp. Grant read access to metadata on
one repository. The connector has no push, issue editing or merge operation.

## Keep credentials separate

Generate 32 random bytes with `openssl rand -hex 32`. Store that single hex
value in your service's secret manager as `AMCP_VAULT_KEY`. Keep a protected
backup separate from the gateway database. Never put it in the shared tree.

The local console accepts a GitHub token once. The database stores the
credential encrypted with ChaCha20-Poly1305 and a random nonce. The job name
and destination bind the record to a particular connector. The console
shows whether a credential exists. It never retrieves it in cleartext.
The key being present does not prove it can open existing records.

To rotate the token, save a replacement and enable the connector again. To
replace the vault key, provision the new key, restart and enter each token
again. **Forget token** disables the connector and deletes the stored record.
Also revoke the credential with its provider. The vault covers native GitHub
tokens. Other service keys come from the host environment. Keep them private.

For a different service, use a [fixed job](workflows.md), a local
[MCP bridge](../sdk/README.md) or the [developer guide](development.md).
