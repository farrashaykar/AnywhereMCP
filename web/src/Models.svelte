<script lang="ts">
  import { untrack } from 'svelte'
  import {
    request,
    type Task,
    type Provider,
    type Model,
    type Settings,
    type ConsoleProps,
  } from './api'
  import RotateCw from '@lucide/svelte/icons/rotate-cw'
  import Cpu from '@lucide/svelte/icons/cpu'
  import MessageSquare from '@lucide/svelte/icons/message-square'
  let { owner, ai, refresh }: ConsoleProps = $props()
  const tasks = [
    { key: 'embedding', title: 'Embeddings', icon: Cpu },
    { key: 'chat', title: 'Chat model', icon: MessageSquare },
  ] as const
  let draft = $state<Settings>(untrack(() => $state.snapshot(ai.settings)))
  let busy = $state(''),
    error = $state(''),
    info = $state('')
  let names = $state<Record<Task, string[]>>({ embedding: [], chat: [] })
  let changed = $derived(JSON.stringify(draft) !== JSON.stringify(ai.settings))

  function choose(task: Task, provider: Provider | '') {
    draft[task] = provider
      ? { provider, endpoint: ai.endpoints[task][provider].base, name: '', allow_remote: false }
      : null
    names[task] = []
    if (task === 'embedding' && !provider) draft.mode = 'keyword'
    info = error = ''
  }
  async function run(op: string, task?: Task) {
    if (busy) return
    error = info = ''
    busy = op + (task || '')
    try {
      const model = task && draft[task]
      if (task && model) {
        if (op === 'models') {
          const result = await request<{ names: string[] }>(owner, op, {
            provider: model.provider,
            task,
          })
          names[task] = result.names
          if (!model.name && result.names.length === 1) model.name = result.names[0]
          info = result.names.length
            ? 'Choose a model from the list or enter its name.'
            : 'No installed models found.'
        } else {
          const result = await request<{ dimensions?: number }>(owner, op, { model, task })
          info = result.dimensions
            ? 'Embedding test passed · ' + result.dimensions + ' dimensions'
            : 'Chat test passed.'
        }
      } else {
        if (
          op === 'ai' &&
          draft.retention_days > 0 &&
          draft.retention_days !== ai.settings.retention_days &&
          !confirm(
            'Delete all entries older than ' +
              draft.retention_days +
              ' days now and automatically in future?',
          )
        )
          return
        if (
          op === 'clear_index' &&
          !confirm('Remove embeddings? Semantic searches can recreate them.')
        )
          return
        const saved = await request<{ settings: Settings }>(owner, op, op === 'ai' ? draft : {})
        if (op === 'ai') draft = saved.settings
        await refresh()
        info =
          op === 'ai'
            ? 'Settings saved.'
            : op === 'rebuild'
              ? 'Index rebuilt.'
              : 'Index cleared. Notes kept.'
      }
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = ''
    }
  }
</script>

<form
  onsubmit={(e) => {
    e.preventDefault()
    void run('ai')
  }}
>
  <div class="pair">
    {#each tasks as { key, title, icon: Icon }}
      {const model = $derived(draft[key])}
      <section>
        <h2 class="inline"><Icon size={17} />{title}</h2>
        <p>
          {key === 'chat'
            ? 'Answers questions and suggests actions.'
            : 'Finds entries with similar meaning.'}
        </p>
        <label>
          Provider for {key}
          <select
            disabled={!!busy}
            value={model?.provider || ''}
            onchange={(e) => choose(key, e.currentTarget.value as Provider | '')}
          >
            <option value="">Off</option><option value="ollama">Ollama</option><option
              value="compatible"
            >
              LM Studio / OpenAI compatible
            </option>
          </select>
        </label>
        {#if model}
          {const endpoint = $derived(ai.endpoints[key][model.provider])}
          <small class="address">{endpoint.base}</small>
          {#if endpoint.base !== model.endpoint}
            <p role="alert">Server changed. Select Off, then choose this provider again.</p>
          {/if}
          <label>
            Model for {key}
            <input
              required
              disabled={!!busy}
              maxlength="180"
              autocomplete="off"
              placeholder={key === 'chat' ? 'e.g. llama3.2' : 'e.g. nomic-embed-text'}
              bind:value={model.name}
              list={key + '-models'}
            />
          </label>
          <datalist id={key + '-models'}>
            {#each names[key] as name}<option value={name}></option>{/each}
          </datalist>
          {#if endpoint.remote}
            <label class="inline consent">
              <input type="checkbox" required bind:checked={model.allow_remote} />
              Send {key === 'chat'
                ? 'messages, context and enabled tool descriptions'
                : 'shared notes, handoffs and searches'} to this remote server.
            </label>
          {/if}
          <div class="actions">
            <button type="button" disabled={!!busy} onclick={() => run('models', key)}>
              Find models
            </button>
            <button
              type="button"
              disabled={!!busy || !model.name.trim()}
              onclick={() => run('test_model', key)}
            >
              {busy === 'test_model' + key ? 'Testing…' : 'Test model'}
            </button>
          </div>
        {:else}
          <small class="address">
            {key === 'chat' ? 'Chat stays disabled.' : 'Phrase search works offline.'}
          </small>
        {/if}
      </section>
    {/each}
  </div>
  <section>
    <h2>Memory index</h2>
    <div class="fields">
      <label>
        Default search<select bind:value={draft.mode}>
          <option value="keyword">Keyword</option>
          <option disabled={!draft.embedding} value="semantic">Semantic</option>
          <option disabled={!draft.embedding} value="hybrid">Hybrid</option>
        </select>
      </label>
      <label>
        Minimum similarity<input
          type="number"
          min="0"
          max="1"
          step="0.01"
          required
          bind:value={draft.threshold}
        />
      </label>
      <label>
        Retention in days<input
          type="number"
          min="0"
          max="36500"
          required
          bind:value={draft.retention_days}
        /><small>Use 0 to keep entries until manually deleted.</small>
      </label>
      <div>
        <strong>{ai.indexed} of {ai.total} indexed</strong>
        <small>{ai.dimensions ? ai.dimensions + ' dimensions' : 'No stored vectors'}</small>
        <progress value={ai.indexed} max={Math.max(1, ai.total)}></progress>
      </div>
    </div>
    <div class="split">
      <small>Changing embedding models clears vectors and keeps the original text.</small>
      <div class="inline">
        <button
          type="button"
          disabled={!!busy || changed || !ai.indexed}
          onclick={() => run('clear_index')}
        >
          Clear index
        </button>
        <button
          type="button"
          disabled={!!busy || changed || !draft.embedding || !ai.total}
          onclick={() => run('rebuild')}
        >
          <RotateCw size={14} />{busy === 'rebuild' ? 'Rebuilding…' : 'Rebuild'}
        </button>
      </div>
    </div>
  </section>
  <div class="save panel">
    {#if error}<span role="alert">{error}</span>{:else if info}<span role="status">
        {info}
      </span>{:else}<small>Choose an installed model. Credentials stay on the host.</small>{/if}
    <button class="primary" disabled={!!busy || !changed}>Save settings</button>
  </div>
  <details>
    <summary>Connect a model server</summary>
    <p>
      Start Ollama on port 11434 or LM Studio on port 1234. For a different server set <code>
        AMCP_CHAT_BASE_URL
      </code>
      or <code>AMCP_EMBED_BASE_URL</code> including the API prefix, usually <code>/v1</code>. Set
      the corresponding <code>AMCP_CHAT_API_KEY</code> or <code>AMCP_EMBED_API_KEY</code> on the host.
      Restart the gateway after changing the environment.
    </p>
  </details>
  <details>
    <summary>Choose a model and check device requirements</summary>
    <p>
      Models are served by Ollama, LM Studio or another local server. AnywhereMCP does not bundle or
      download one. Keyword search needs no model; semantic search needs an embedding model, and chat
      needs a separate chat model. Figures below are rough estimates for 4-bit chat weights and short
      context. Licenses vary by model, so review them before use.
    </p>
    <p class="quick-pick">
      On an 8 GB laptop without a usable GPU, start with <code>all-minilm</code> for embeddings and
      <code>qwen2.5:1.5b</code> or <code>llama3.2:3b</code> for chat. Skip chat if you only need
      approvals and keyword memory.
    </p>
    <div class="guide-scroll">
      <table>
        <thead>
          <tr>
            <th>Embedding model</th>
            <th>Dimensions</th>
            <th>Approx. RAM</th>
            <th>Best for</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td><code>all-minilm</code></td>
            <td>384</td>
            <td>Under 0.6 GB</td>
            <td>Fast English notes on a small laptop</td>
          </tr>
          <tr>
            <td><code>nomic-embed-text</code></td>
            <td>768</td>
            <td>0.5 to 1 GB</td>
            <td>General English notes and handoffs</td>
          </tr>
          <tr>
            <td><code>mxbai-embed-large</code></td>
            <td>1024</td>
            <td>1 to 1.5 GB</td>
            <td>Better English retrieval, larger vectors</td>
          </tr>
          <tr>
            <td><code>bge-m3</code></td>
            <td>1024</td>
            <td>1.5 to 2.5 GB</td>
            <td>Indonesian and multilingual notes; slower on 2 cores</td>
          </tr>
        </tbody>
      </table>
    </div>
    <div class="guide-scroll">
      <table>
        <thead>
          <tr>
            <th>Chat model</th>
            <th>Params</th>
            <th>Approx. RAM</th>
            <th>Practical device</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td><code>qwen2.5:1.5b</code></td>
            <td>1.5B</td>
            <td>1.5 to 2 GB</td>
            <td>8 GB laptop, CPU only</td>
          </tr>
          <tr>
            <td><code>llama3.2:3b</code></td>
            <td>3B</td>
            <td>2.5 to 3 GB</td>
            <td>8 GB laptop, CPU only</td>
          </tr>
          <tr>
            <td><code>qwen2.5:7b</code></td>
            <td>7B</td>
            <td>5.5 to 6 GB</td>
            <td>16 GB RAM or 6 GB VRAM</td>
          </tr>
          <tr>
            <td><code>qwen2.5:14b</code></td>
            <td>14B</td>
            <td>10 to 12 GB</td>
            <td>24 GB RAM or 8 to 12 GB VRAM</td>
          </tr>
        </tbody>
      </table>
    </div>
    <ul class="device-list">
      <li>
        <strong>8 GB RAM laptop, no useful GPU:</strong> <code>all-minilm</code> or
        <code>nomic-embed-text</code> plus <code>qwen2.5:1.5b</code> or <code>llama3.2:3b</code>. Use
        <code>bge-m3</code> only if you need multilingual retrieval and accept slow rebuilds.
      </li>
      <li>
        <strong>16 GB RAM or 4 to 6 GB VRAM:</strong> <code>bge-m3</code> or
        <code>nomic-embed-text</code> plus <code>qwen2.5:7b</code>.
      </li>
      <li>
        <strong>24 to 32 GB RAM or 8 to 12 GB VRAM:</strong> <code>bge-m3</code> plus
        <code>qwen2.5:14b</code>.
      </li>
    </ul>
    <small>
      Installing Ollama and pulling a model is separate. Pick the model ID from the list after
      clicking Find models, or type it in, then Test model, Save settings and Rebuild the memory
      index. See docs/models.md for the full table and notes.
    </small>
  </details>
</form>

<style>
  .address {
    margin: 12px 0 16px;
    font-family: monospace;
    overflow-wrap: anywhere;
  }
  .consent {
    margin: 15px 0;
  }
  progress {
    accent-color: var(--link);
    height: 9px;
    width: 100%;
    margin-top: 10px;
  }
  .split {
    flex-wrap: wrap;
  }
  .guide-scroll {
    overflow-x: auto;
    margin: 10px 0;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }
  th,
  td {
    text-align: left;
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
    vertical-align: top;
  }
  th {
    color: var(--sub);
    font-weight: 500;
  }
  .device-list {
    margin: 10px 0;
    padding-left: 18px;
    font-size: 12.5px;
  }
  .device-list li {
    margin: 6px 0;
  }
  .quick-pick {
    padding: 9px 11px;
    border-left: 3px solid var(--accent);
    background: var(--bg);
    border-radius: 6px;
    color: var(--text);
    font-size: 12px;
  }
</style>
