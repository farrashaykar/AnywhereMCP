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
</style>
