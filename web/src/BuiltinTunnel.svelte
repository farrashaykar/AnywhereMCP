<script lang="ts">
  import type { Snapshot } from './api'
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
  const stateLabels: Record<string, string> = {
    unconfigured: 'Not configured',
    disconnected: 'Disconnected',
    connecting: 'Connecting',
    connected: 'Connected',
    reconnecting: 'Reconnecting',
    stopped: 'Stopped',
    error: 'Error',
  }
  let server = $state('')
  let host = $state('')
  let code = $state('')
  let working = $state(false)
  function stateLabel(state: string) {
    return stateLabels[state] || state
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
    if (forget && !confirm('Stop the tunnel, delete the saved credential and unregister the hostname?'))
      return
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
      <strong>Built-in reverse tunnel</strong>
      <small>
        Publish only the MCP listener through your own VPS. The owner API stays on loopback.
      </small>
    </div>
    {#if reverse.configured}
      <span class={['tag', stateClass(reverse.state)]}>{stateLabel(reverse.state)}</span>
    {/if}
  </div>
  {#if reverse.configured}
    <div class="tunnel-info">
      <div>
        <small>Public endpoint</small>
        <code>{reverse.endpoint || 'Pending'}</code>
      </div>
      <div>
        <small>Server</small>
        <code>{reverse.server || 'Pending'}</code>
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
          Reconnect
        </button>
      {/if}
      <button type="button" disabled={busy || working} onclick={() => stop(false)}>
        Disconnect
      </button>
      <button
        type="button"
        class="link danger"
        disabled={busy || working}
        onclick={() => stop(true)}
      >
        Forget
      </button>
    </div>
  {:else}
    <p class="tunnel-help">
      Run <code>anywheremcp tunnel serve</code> on a VPS with a TLS certificate, then enter the
      server address and its one-time pairing code. See <code>docs/tunnel.md</code>.
    </p>
    <form class="tunnel-form" onsubmit={submit}>
      <label>
        Server URL
        <input
          type="url"
          placeholder="wss://mcp.example.org/tunnel"
          autocomplete="off"
          required
          bind:value={server}
        />
      </label>
      <label>
        Public hostname
        <input
          type="text"
          placeholder="mcp.example.org"
          autocomplete="off"
          required
          bind:value={host}
        />
      </label>
      <label>
        Pairing code
        <input
          type="password"
          placeholder="64-character one-time code"
          autocomplete="new-password"
          required
          bind:value={code}
        />
        <small>The code is consumed once; the saved connection is written to private state.</small>
      </label>
      <div class="tunnel-actions">
        <button class="primary" disabled={busy || working}>Connect tunnel</button>
      </div>
    </form>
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
