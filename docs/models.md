# Find a decision from another session

The gateway stores notes and handoffs in the workspace's private SQLite
database. You can search it by phrase without running a model. A second
client can see what the first client saved if both have the relevant tool
permissions. Model conversations themselves stay in the open console window
(the desktop app, or the browser tab in the `v1.0.2` console); they are not
added to shared memory.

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

## Model choices and hardware

AnywhereMCP does not bundle a model or download one. Anything listed below is
served by Ollama, LM Studio or another OpenAI-compatible server you run. Pick
one embedding model and, separately, one chat model under **Models**. Keyword
search needs neither. Model sizes, RAM use and licenses vary by provider and
quantization; treat the numbers below as planning estimates and test on your
own hardware.

### Embedding models

Embedding models are small enough for most CPUs. They run during indexing,
rebuilds and semantic searches, not during every keyword query.

| Model ID (Ollama) | Dimensions | Download / working RAM | Best for | Notes |
| --- | ---: | --- | --- | --- |
| `all-minilm` | 384 | ~46 MB / under 0.6 GB | English notes, fast trial on a small laptop | Smallest and fastest option; English-focused |
| `nomic-embed-text` | 768 | ~274 MB / 0.5 to 1 GB | General English notes and handoffs | Strong baseline, larger vectors than MiniLM |
| `mxbai-embed-large` | 1024 | ~670 MB / 1 to 1.5 GB | Higher-quality English retrieval | Larger vectors, slower rebuild on 2 cores |
| `bge-m3` | 1024 | ~1.2 GB / 1.5 to 2.5 GB | Indonesian and multilingual notes | Better multilingual meaning; noticeably slower on a 2-core CPU |

### Chat models

Chat is optional and separate from embeddings. The estimates assume a typical
4-bit quantization, a short conversation and modest context. Longer context,
larger quantization or keeping two models loaded uses more memory.

| Model ID (Ollama) | Parameters | Download / working RAM | Practical device | Best for |
| --- | ---: | --- | --- | --- |
| `qwen2.5:1.5b` | 1.5B | ~1 GB / 1.5 to 2 GB | 8 GB RAM laptop, CPU only | Quick local chat, Indonesian and English short answers |
| `llama3.2:3b` | 3B | ~2 GB / 2.5 to 3 GB | 8 GB RAM laptop, CPU only | Better English answers while staying light |
| `qwen2.5:7b` | 7B | ~4.7 GB / 5.5 to 6 GB | 16 GB RAM or ~6 GB VRAM | Stronger Indonesian reasoning and longer answers |
| `qwen2.5:14b` | 14B | ~9 GB / 10 to 12 GB | 24 GB RAM or 8 to 12 GB VRAM | Higher quality; slow or swapping on 8 GB machines |

### Recommended device tiers

| Device | Suggested embedding | Suggested chat | Why |
| --- | --- | --- | --- |
| 8 GB RAM, 2 to 4 CPU cores, no usable GPU | `all-minilm` or `nomic-embed-text`; `bge-m3` only if multilingual quality matters and slow rebuilds are acceptable | `qwen2.5:1.5b` or `llama3.2:3b` | Keeps enough RAM for Windows, the desktop app and Ollama. Avoid 7B+ chat. |
| 16 GB RAM or 4 to 6 GB VRAM | `bge-m3` or `nomic-embed-text` | `qwen2.5:7b` or an 8B model at 4-bit | Comfortable for everyday chat and multilingual retrieval |
| 24 to 32 GB RAM or 8 to 12 GB VRAM | `bge-m3` or `mxbai-embed-large` | `qwen2.5:14b` at 4-bit | Better reasoning; the embedding model still runs fine on CPU |
| 64 GB RAM or 24 GB VRAM | `bge-m3` | 32B class at 4-bit or a smaller 70B quantization | Larger local models; expect longer load and decode times |

For this machine class (Intel Core i3-7020U, 2 cores / 4 threads, 7.9 GB RAM,
no useful GPU, Windows 10): start with `all-minilm` plus `qwen2.5:1.5b` or
`llama3.2:3b`. If most notes are Indonesian and you can tolerate slower
rebuilds, use `bge-m3` for embeddings and keep chat at 1.5B to 3B. Install
Ollama separately, pull the chosen model, then in **Models** select the
provider, choose or type the model ID, run **Test model**, **Save settings**
and **Rebuild** the memory index.

The **Models** page also reads the host's local hardware snapshot (`hardware`
in the owner state: total RAM in MB and CPU threads) plus a local GPU check,
then shows the detected specs, a suggested tier and highlights the matching
row in the guide below. The summary stays on the host.

Changing the embedding model clears stored vectors and keeps the notes, so
plan a rebuild. Vector storage is small: roughly 1.5 KB per note at 384
dimensions and 4 KB per note at 1024 dimensions, on top of the text and
SQLite overhead. A 10,000-note workspace is still well under 100 MB of
vectors at either size.

<details>
<summary>Model settings on a phone-sized screen</summary>

<img src="models-mobile.png" alt="Earlier v1.0.0 console capture showing embedding and chat provider controls in the dark theme" width="330">

Earlier console capture from v1.0.0; the current Daylight console keeps the
same provider, test and memory-index controls.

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
value prunes older notes and handoffs when settings are saved, at startup and
every minute. Export first if necessary. JSON exports are unencrypted. Common
token formats are rejected on save, but the filter cannot recognize every
secret.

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
Use the exact base URL from the `endpoints` object returned by
`anywheremcp models`. Each CLI chat invocation starts a separate conversation.
