<script lang="ts">
  import { untrack } from 'svelte'
  import {
    request,
    type Task,
    type Provider,
    type Model,
    type Settings,
    type Snapshot,
    type ConsoleProps,
  } from './api'
  import RotateCw from '@lucide/svelte/icons/rotate-cw'
  import Cpu from '@lucide/svelte/icons/cpu'
  import MessageSquare from '@lucide/svelte/icons/message-square'
  import { locale, t, type MessageKey } from './i18n'
  let {
    owner,
    ai,
    refresh,
    hardware,
  }: ConsoleProps & { hardware: Snapshot['hardware'] } = $props()
  const tasks: { key: Task; title: MessageKey; icon: typeof Cpu }[] = [
    { key: 'embedding', title: 'models.embedding', icon: Cpu },
    { key: 'chat', title: 'models.chatModel', icon: MessageSquare },
  ]
  let gpu = $state<string | null>(null)
  let ramGb = $derived(
    hardware?.total_memory_mb ? Math.round(hardware.total_memory_mb / 102.4) / 10 : null,
  )
  let gpuUseful = $derived(
    gpu !== null && !/swiftshader|llvmpipe|software|basic render/i.test(gpu),
  )
  let gpuName = $derived(
    gpu
      ? gpu
          .replace(/^ANGLE \(([^,]+), /, '$1 ')
          .replace(/\s*Direct3D.*$/i, '')
          .slice(0, 64)
      : null,
  )
  let tier = $derived.by(() => {
    if (ramGb === null) return null
    if (ramGb >= 24) return '24'
    if (ramGb >= 16) return '16'
    return '8'
  })
  $effect(() => {
    if (typeof document === 'undefined') return
    try {
      const canvas = document.createElement('canvas')
      const gl = (canvas.getContext('webgl') ||
        canvas.getContext('experimental-webgl')) as WebGLRenderingContext | null
      if (!gl) return
      const extension = gl.getExtension('WEBGL_debug_renderer_info')
      const renderer = extension
        ? gl.getParameter(extension.UNMASKED_RENDERER_WEBGL)
        : gl.getParameter(gl.RENDERER)
      if (typeof renderer === 'string' && renderer.trim()) gpu = renderer.trim()
      const lose = gl.getExtension('WEBGL_lose_context')
      lose?.loseContext()
    } catch {
      gpu = null
    }
  })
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
            ? t($locale, 'models.chooseList')
            : t($locale, 'models.noModels')
        } else {
          const result = await request<{ dimensions?: number }>(owner, op, { model, task })
          info = result.dimensions
            ? t($locale, 'models.embedTest', { count: result.dimensions })
            : t($locale, 'models.chatTest')
        }
      } else {
        if (
          op === 'ai' &&
          draft.retention_days > 0 &&
          draft.retention_days !== ai.settings.retention_days &&
          !confirm(t($locale, 'models.retentionConfirm', { days: draft.retention_days }))
        )
          return
        if (op === 'clear_index' && !confirm(t($locale, 'models.clearConfirm'))) return
        const saved = await request<{ settings: Settings }>(owner, op, op === 'ai' ? draft : {})
        if (op === 'ai') draft = saved.settings
        await refresh()
        info = t(
          $locale,
          op === 'ai' ? 'models.saved' : op === 'rebuild' ? 'models.rebuilt' : 'models.cleared',
        )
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
        <h2 class="inline"><Icon size={17} />{t($locale, title)}</h2>
        <p>{t($locale, key === 'chat' ? 'models.chatDesc' : 'models.embedDesc')}</p>
        <label>
          {t($locale, 'models.provider', { task: key })}
          <select
            disabled={!!busy}
            value={model?.provider || ''}
            onchange={(e) => choose(key, e.currentTarget.value as Provider | '')}
          >
            <option value="">{t($locale, 'models.off')}</option><option value="ollama">Ollama</option
            ><option value="compatible">{t($locale, 'models.compatible')}</option>
          </select>
        </label>
        {#if model}
          {const endpoint = $derived(ai.endpoints[key][model.provider])}
          <small class="address">{endpoint.base}</small>
          {#if endpoint.base !== model.endpoint}
            <p role="alert">{t($locale, 'models.serverChanged')}</p>
          {/if}
          <label>
            {t($locale, 'models.modelFor', { task: key })}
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
              {t($locale, key === 'chat' ? 'models.consentChat' : 'models.consentEmbed')}
            </label>
          {/if}
          <div class="actions">
            <button type="button" disabled={!!busy} onclick={() => run('models', key)}>
              {t($locale, 'models.find')}
            </button>
            <button
              type="button"
              disabled={!!busy || !model.name.trim()}
              onclick={() => run('test_model', key)}
            >
              {busy === 'test_model' + key ? t($locale, 'models.testing') : t($locale, 'models.test')}
            </button>
          </div>
        {:else}
          <small class="address">
            {t($locale, key === 'chat' ? 'models.chatDisabled' : 'models.phraseOffline')}
          </small>
        {/if}
      </section>
    {/each}
  </div>
  <section>
    <h2>{t($locale, 'models.memoryIndex')}</h2>
    <div class="fields">
      <label>
        {t($locale, 'models.defaultSearch')}<select bind:value={draft.mode}>
          <option value="keyword">{t($locale, 'models.keyword')}</option>
          <option disabled={!draft.embedding} value="semantic"
            >{t($locale, 'models.semantic')}</option
          >
          <option disabled={!draft.embedding} value="hybrid">{t($locale, 'models.hybrid')}</option>
        </select>
      </label>
      <label>
        {t($locale, 'models.minSimilarity')}<input
          type="number"
          min="0"
          max="1"
          step="0.01"
          required
          bind:value={draft.threshold}
        />
      </label>
      <label>
        {t($locale, 'models.retention')}<input
          type="number"
          min="0"
          max="36500"
          required
          bind:value={draft.retention_days}
        /><small>{t($locale, 'models.retentionHelp')}</small>
      </label>
      <div>
        <strong
          >{t($locale, 'models.indexed', { indexed: ai.indexed, total: ai.total })}</strong
        >
        <small>{ai.dimensions
            ? t($locale, 'models.dimensions', { count: ai.dimensions })
            : t($locale, 'models.noVectors')}</small
        >
        <progress value={ai.indexed} max={Math.max(1, ai.total)}></progress>
      </div>
    </div>
    <div class="split">
      <small>{t($locale, 'models.clearIndexNote')}</small>
      <div class="inline">
        <button
          type="button"
          disabled={!!busy || changed || !ai.indexed}
          onclick={() => run('clear_index')}
        >
          {t($locale, 'models.clearIndex')}
        </button>
        <button
          type="button"
          disabled={!!busy || changed || !draft.embedding || !ai.total}
          onclick={() => run('rebuild')}
        >
          <RotateCw size={14} />{busy === 'rebuild'
            ? t($locale, 'models.rebuilding')
            : t($locale, 'models.rebuild')}
        </button>
      </div>
    </div>
  </section>
  <div class="save panel">
    {#if error}<span role="alert">{error}</span>{:else if info}<span role="status">
        {info}
      </span>{:else}<small>{t($locale, 'models.chooseInstalled')}</small>{/if}
    <button class="primary" disabled={!!busy || !changed}>{t($locale, 'models.saveSettings')}</button>
  </div>
  <details>
    <summary>{t($locale, 'models.connectSummary')}</summary>
    <p>
      {t($locale, 'models.connectIntro')} <code>AMCP_CHAT_BASE_URL</code>
      {t($locale, 'models.connectOr')} <code>AMCP_EMBED_BASE_URL</code>
      {t($locale, 'models.connectPrefix')} <code>/v1</code>. {t($locale, 'models.connectSet')}
      <code>AMCP_CHAT_API_KEY</code> {t($locale, 'models.connectOr')}
      <code>AMCP_EMBED_API_KEY</code> {t($locale, 'models.connectHost')}
    </p>
  </details>
  <details>
    <summary>{t($locale, 'models.guideSummary')}</summary>
    <p>{t($locale, 'models.guideIntro')}</p>
    <p class="quick-pick">{t($locale, 'models.quickPick')}</p>
    <div class="device-detected">
      <strong>{t($locale, 'models.detectedTitle')}</strong>
      {#if ramGb !== null}
        <span
          >{t($locale, 'models.detectedSpecs', { ram: ramGb, cpus: hardware?.cpus ?? '?' })}</span
        >
        <span
          >{gpuUseful && gpuName
            ? t($locale, 'models.detectedGpu', { gpu: gpuName })
            : t($locale, 'models.detectedNoGpu')}</span
        >
        {#if tier}<span class="tier">{t($locale, 'models.detectedTier', { tier })}</span>{/if}
      {:else}
        <span>{t($locale, 'models.detectedUnknown')}</span>
      {/if}
    </div>
    <div class="guide-scroll">
      <table>
        <thead>
          <tr>
            <th>{t($locale, 'models.tableEmbedding')}</th>
            <th>{t($locale, 'models.tableDims')}</th>
            <th>{t($locale, 'models.tableRam')}</th>
            <th>{t($locale, 'models.tableBest')}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td><code>all-minilm</code></td>
            <td>384</td>
            <td>{t($locale, 'models.ramUnder')}</td>
            <td>{t($locale, 'models.allMinilmBest')}</td>
          </tr>
          <tr>
            <td><code>nomic-embed-text</code></td>
            <td>768</td>
            <td>{t($locale, 'models.ramNomic')}</td>
            <td>{t($locale, 'models.nomicBest')}</td>
          </tr>
          <tr>
            <td><code>mxbai-embed-large</code></td>
            <td>1024</td>
            <td>{t($locale, 'models.ramMxbai')}</td>
            <td>{t($locale, 'models.mxbaiBest')}</td>
          </tr>
          <tr>
            <td><code>bge-m3</code></td>
            <td>1024</td>
            <td>{t($locale, 'models.ramBge')}</td>
            <td>{t($locale, 'models.bgeBest')}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <div class="guide-scroll">
      <table>
        <thead>
          <tr>
            <th>{t($locale, 'models.tableChat')}</th>
            <th>{t($locale, 'models.tableParams')}</th>
            <th>{t($locale, 'models.tableRam')}</th>
            <th>{t($locale, 'models.tableDevice')}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td><code>qwen2.5:1.5b</code></td>
            <td>1.5B</td>
            <td>{t($locale, 'models.ramQwen15')}</td>
            <td>{t($locale, 'models.device8')}</td>
          </tr>
          <tr>
            <td><code>llama3.2:3b</code></td>
            <td>3B</td>
            <td>{t($locale, 'models.ramLlama3')}</td>
            <td>{t($locale, 'models.device8')}</td>
          </tr>
          <tr>
            <td><code>qwen2.5:7b</code></td>
            <td>7B</td>
            <td>{t($locale, 'models.ramQwen7')}</td>
            <td>{t($locale, 'models.device16')}</td>
          </tr>
          <tr>
            <td><code>qwen2.5:14b</code></td>
            <td>14B</td>
            <td>{t($locale, 'models.ramQwen14')}</td>
            <td>{t($locale, 'models.device24')}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <ul class="device-list">
      <li class={{ matched: tier === '8' }}>
        <strong>{t($locale, 'models.tier8Title')}</strong> {t($locale, 'models.tier8')}
        {#if tier === '8'}<em>{t($locale, 'models.detectedMatch')}</em>{/if}
      </li>
      <li class={{ matched: tier === '16' }}>
        <strong>{t($locale, 'models.tier16Title')}</strong> {t($locale, 'models.tier16')}
        {#if tier === '16'}<em>{t($locale, 'models.detectedMatch')}</em>{/if}
      </li>
      <li class={{ matched: tier === '24' }}>
        <strong>{t($locale, 'models.tier24Title')}</strong> {t($locale, 'models.tier24')}
        {#if tier === '24'}<em>{t($locale, 'models.detectedMatch')}</em>{/if}
      </li>
    </ul>
    <small>{t($locale, 'models.guideNote')}</small>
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
  .device-list li.matched strong {
    color: var(--accent);
  }
  .device-list li.matched em {
    margin-left: 6px;
    color: var(--accent);
    font-size: 11.5px;
    font-style: normal;
    font-weight: 600;
    white-space: nowrap;
  }
  .device-detected {
    display: grid;
    gap: 2px;
    margin: 12px 0;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--surface-2);
    font-size: 12.5px;
  }
  .device-detected strong {
    color: var(--text);
    font-size: 13px;
  }
  .device-detected span {
    color: var(--sub);
  }
  .device-detected .tier {
    color: var(--accent);
    font-weight: 600;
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
