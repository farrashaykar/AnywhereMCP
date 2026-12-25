# Find a decision from another session

The gateway stores notes and handoffs in the workspace's private SQLite
database. You can search it by phrase without running a model. A second
client can see what the first client saved if both have the relevant tool
permissions. Model conversations themselves stay in the current browser tab.

## Start locally

1. In **Memory**, choose **New entry**. Save “Our database uses SQLite for
   persistent storage.” Search for `SQLite` in Keyword mode.
2. Start a model server. For example, if you use Ollama, install an embedding
   model with `ollama pull all-minilm`. Pick a separate chat model such as
   `qwen2.5:0.5b` for a small local trial. Review each model's license first.
3. Under **Models**, select Ollama for embeddings. Click **Find models** and
   choose the installed model ID from the name field. **Test model** embeds a
   short test string and reports the vector length. Repeat for chat if desired.
4. Select **Hybrid**, keep the initial similarity threshold of 0.30 and
   **Save settings**. Click **Rebuild**. The indexed count should match the
   number of notes and handoffs.
5. Try “Where is the data saved?” in **Memory**. Switch to **Chat**, check
   **Include memory** and ask which database the project uses. Expand
   **Shared context** to inspect the exact excerpts supplied to the model.

If a small model gives an inconsistent answer or loses track of an earlier
turn, check the source text and try a stronger model. A supplied excerpt
shows what went into the prompt. It cannot prove what the model relied on.

<details>
<summary>Model settings on a phone-sized screen</summary>

<img src="models-mobile.png" alt="Embedding and chat provider controls in the dark theme" width="330">

</details>

## Model servers and privacy

| Setting on the host | Default | Purpose |
| --- | --- | --- |
| `AMCP_OLLAMA_URL` | `http://127.0.0.1:11434` | Native Ollama server |
| `AMCP_OLLAMA_MODEL` | unset | Initial local chat choice, until you save settings |
| `AMCP_EMBED_BASE_URL` | `http://127.0.0.1:1234/v1` | OpenAI-compatible embeddings, including LM Studio |
| `AMCP_CHAT_BASE_URL` | `http://127.0.0.1:1234/v1` | OpenAI-compatible chat completions |
| `AMCP_EMBED_API_KEY`, `AMCP_CHAT_API_KEY` | unset | Separate Bearer credentials for compatible servers |

Set these on the gateway process and restart it. Never put credentials in
URLs. The selected endpoint is stored with the model. Changing the host
address requires reselecting the provider. Remote endpoints require HTTPS
and confirmation before inference. **Find models** contacts the chosen
server and can send its configured API key. A local proxy can still forward
your data elsewhere. Check its configuration.

Enabling embeddings permits indexing **all shared entries**, including
handoffs, and sending search text to the embedding provider. The gateway
can update the index on a semantic request from an authorized agent.
Only results of the requested kind return to that agent. Disabling the
embedding provider deletes the stored vectors. Keyword mode alone changes
the default query method and leaves the selected model available.

**Include memory** adds up to three excerpts of up to 1,200 characters each.
The search uses the first 128 characters of the message. Chat also sends up
to six prior question and answer pairs. Clear chat before changing topics
if a previous response quoted a note. Deleting a note cannot retract text
already sent to a service or displayed in a tab.

**Suggest tools** sends tool schemas and registered job names. A model with
function calling can propose an action. Check the name and all arguments.
Submit it using a separate scoped agent token. For an Ask rule, approve or
reject it under **Approvals**, then return to chat and resume with the same
token. The gateway displays the result locally. It never automatically
feeds that tool output or the token back to the model.

## Retrieval and maintenance

| Mode | How it ranks | If the model is offline |
| --- | --- | --- |
| Keyword | FTS5 phrase matches with BM25 ranking | Works locally |
| Semantic | Cosine similarity of normalized vectors, filtered by the selected threshold | Returns an error |
| Hybrid | Reciprocal rank fusion of both lists, with one result per entry | Labels the fallback and returns phrase matches |

An empty query returns the newest entries. MCP clients can set `mode` to
`keyword`, `semantic` or `hybrid` on `memory_search` and `handoff_read`.
Omit it to use the owner's default. The threshold is a similarity score,
not a confidence estimate. Calibrate it on examples from your own project.

A search can fill up to 32 missing entries. For a larger backlog, use
**Rebuild** first. A rebuild handles up to 10,000 entries, 8,192 dimensions
and 64 MiB of vectors in one pass. It replaces the old index only after
successful inference. Selecting a different embedding model clears the
old vectors immediately. Rebuild after changing the weights behind an
unchanged model ID. **Clear index** preserves notes. A later semantic
search can index them again.

Retention defaults to 0 days, which keeps entries until deletion. A positive
value applies to notes and handoffs on save, at startup and every minute.
Export first if necessary. JSON exports are unencrypted. Common token
formats are rejected on save, but the filter cannot recognize every secret.

## CLI

Run these against a running gateway with the same state directory.

```sh
anywheremcp models
anywheremcp index
anywheremcp search "database" --mode hybrid
anywheremcp chat "Which database do we use?" --context
anywheremcp index --clear
```

To change settings headlessly, save the `settings` object from
`anywheremcp models` as JSON, edit it and run `anywheremcp models settings.json`.
Use the exact base URL returned by the provider listing. Each CLI chat
invocation starts a separate conversation.
