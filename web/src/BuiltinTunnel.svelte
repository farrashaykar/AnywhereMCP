<script lang="ts">
  import type { Snapshot } from './api'
  import { locale, t } from './i18n'
  import type { MessageKey } from './i18n'
  let {
    reverse,
    busy,
    connect,
    disconnect,
    reconnect,
  }: {
    reverse: Snapshot['reverse_tunnel']
    busy: boolean
    connect: (args: { server: string; host: string; code: string }) => Promise<boolean>
    disconnect: (forget: boolean) => Promise<boolean>
    reconnect: () => Promise<boolean>
  } = $props()
  const stateLabels: Record<string, MessageKey> = {
    unconfigured: 'bt.stateNotConfigured',
    disconnected: 'bt.stateDisconnected',
    connecting: 'bt.stateConnecting',
    connected: 'bt.stateConnected',
    reconnecting: 'bt.stateReconnecting',
    stopped: 'bt.stateStopped',
    error: 'bt.stateError',
  }
  let server = $state('')
  let host = $state('')
  let code = $state('')
  let working = $state(false)
  function stateLabel(state: string) {
    return state in stateLabels ? t($locale, stateLabels[state]) : state
  }
  function stateClass(state: string) {
    if (state === 'connected') return 'approved'
    if (state === 'error') return 'denied'
    return 'pending'
  }
  async function submit(event: SubmitEvent) {
    event.preventDefault()
    if (!server.trim() || !host.trim() || !code.trim()) return
    working = true
    const ok = await connect({
      server: server.trim(),
      host: host.trim(),
      code: code.trim(),
    })
    if (ok) code = ''
    working = false
  }
  async function stop(forget: boolean) {
    if (forget && !confirm(t($locale, 'bt.forgetConfirm'))) return
    working = true
    await disconnect(forget)
    working = false
  }
  async function retry() {
    working = true
    await reconnect()
    working = false
  }
</script>

<section class="builtin-tunnel">
  <div class="tunnel-head">
    <div class="grow">
      <strong>{t($locale, 'bt.title')}</strong>
      <small>{t($locale, 'bt.desc')}</small>
    </div>
    {#if reverse.configured}
      <span class={['tag', stateClass(reverse.state)]}>{stateLabel(reverse.state)}</span>
    {/if}
  </div>
  {#if reverse.configured}
    <div class="tunnel-info">
      <div>
        <small>{t($locale, 'bt.publicEndpoint')}</small>
        <code>{reverse.endpoint || t($locale, 'bt.pending')}</code>
      </div>
      <div>
        <small>{t($locale, 'bt.server')}</small>
        <code>{reverse.server || t($locale, 'bt.pending')}</code>
      </div>
    </div>
    {#if reverse.error}
      <p class="tunnel-error" role="alert">{reverse.error}</p>
    {/if}
    <div class="tunnel-actions">
      {#if reverse.state !== 'connected'}
        <button
          type="button"
          class="primary"
          disabled={busy || working}
          onclick={retry}
        >
          {t($locale, 'bt.reconnect')}
        </button>
      {/if}
      <button type="button" disabled={busy || working} onclick={() => stop(false)}>
        {t($locale, 'bt.disconnect')}
      </button>
      <button
        type="button"
        class="link danger"
        disabled={busy || working}
        onclick={() => stop(true)}
      >
        {t($locale, 'bt.forget')}
      </button>
    </div>
  {:else}
    <p class="tunnel-help">{t($locale, 'bt.setupHelp')}</p>
    <details class="tunnel-manual">
      <summary>{t($locale, 'bt.manual')}</summary>
      <p class="tunnel-help">{t($locale, 'bt.manualHelp')}</p>
      <form class="tunnel-form" onsubmit={submit}>
        <label>
          {t($locale, 'bt.serverUrl')}
          <input
            type="url"
            placeholder="wss://mcp.example.org/tunnel"
            autocomplete="off"
            required
            bind:value={server}
          />
        </label>
        <label>
          {t($locale, 'bt.hostname')}
          <input
            type="text"
            placeholder="mcp.example.org"
            autocomplete="off"
            required
            bind:value={host}
          />
        </label>
        <label>
          {t($locale, 'bt.pairingCode')}
          <input
            type="password"
            placeholder={t($locale, 'bt.pairingPlaceholder')}
            autocomplete="new-password"
            required
            bind:value={code}
          />
          <small>{t($locale, 'bt.codeHelp')}</small>
        </label>
        <div class="tunnel-actions">
          <button class="primary" disabled={busy || working}>{t($locale, 'bt.connect')}</button>
        </div>
      </form>
    </details>
  {/if}
</section>

<style>
  .builtin-tunnel {
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 15px;
    margin-top: 16px;
    background: var(--panel);
  }
  .tunnel-head {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .tunnel-head small {
    display: block;
    margin-top: 3px;
    font-weight: 400;
  }
  .tunnel-help {
    margin: 10px 0 0;
    font-size: 12.5px;
  }
  .tunnel-manual {
    margin-top: 12px;
    border-top: 1px solid var(--line);
    padding-top: 10px;
  }
  .tunnel-manual > summary {
    cursor: pointer;
    font-size: 12.5px;
    font-weight: 600;
  }
  .tunnel-form {
    margin-top: 10px;
  }
  .tunnel-form label {
    margin: 10px 0;
  }
  .tunnel-form input {
    width: 100%;
  }
  .tunnel-info {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 10px;
    margin-top: 12px;
  }
  .tunnel-info div {
    min-width: 0;
  }
  .tunnel-info code {
    display: block;
    overflow-wrap: anywhere;
    margin-top: 3px;
  }
  .tunnel-error {
    color: var(--danger);
    font-size: 12.5px;
    margin: 10px 0 0;
    overflow-wrap: anywhere;
  }
  .tunnel-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
  }
</style>
