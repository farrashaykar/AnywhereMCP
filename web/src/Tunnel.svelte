<script lang="ts">
  let {
    local,
    tunnels,
    limit,
    busy,
    save,
  }: {
    local: string
    tunnels: string[]
    limit: number
    busy: boolean
    save: (url: string, mode: 'add' | 'remove') => void
  } = $props()
  let url = $state('')
  let service = $state('custom')
  let origin = $derived(local.slice(0, -4))
</script>

<details>
  <summary>{!tunnels.length ? 'Connect through a tunnel' : 'Manage tunnels'}</summary>
  <p>
    Run your own proxy on the gateway host. Forward only MCP traffic to <code>{local}</code> and preserve
    the public Host and Authorization headers. Keep the dashboard private.
  </p>
  <label>
    Setup guide
    <select bind:value={service}>
      <option value="custom">Existing HTTPS tunnel</option>
      <option value="tailscale">Tailscale Serve</option>
      <option value="cloudflare">Cloudflare Tunnel</option>
    </select>
  </label>
  {#if service === 'tailscale'}
    <p>
      Sign in to Tailscale on both devices. On a dedicated node, run the command below and copy the
      HTTPS name it prints. Allow access only from devices you trust.
    </p>
    <pre>tailscale serve --bg {origin}</pre>
    <small>
      Check routes with <code>tailscale serve status</code>. Remove the route in Tailscale when
      finished.
    </small>
  {:else if service === 'cloudflare'}
    <p>
      In Cloudflare Zero Trust, create a tunnel, install its connector on this host and add a public
      hostname. Select HTTP and set the service to <code>{origin}</code>. Leave the Host override
      empty. Restrict access to trusted clients.
    </p>
  {:else}
    <p>
      Use a dedicated DNS hostname with TLS on port 443. The client must support Streamable HTTP and
      Bearer tokens.
    </p>
  {/if}
  {#each tunnels as host}
    <div class="row">
      <code class="grow">{host}</code>
      <button disabled={busy} onclick={() => save(host, 'remove')}>Forget URL</button>
    </div>
  {/each}
  {#if tunnels.length < limit}
    <form
      onsubmit={(e) => {
        e.preventDefault()
        save(url.trim(), 'add')
      }}
    >
      <label>
        Public MCP URL<input
          type="url"
          bind:value={url}
          placeholder="https://gateway.example.org/mcp"
          required
        />
      </label>
      <div class="actions">
        <button disabled={busy || !url.trim()} class="primary">Save URL</button>
      </div>
    </form>
  {:else}
    <p>
      All {limit} tunnel slots are in use. Raise the limit under Policies or forget an existing URL.
    </p>
  {/if}
  <small>
    Saving registers a hostname. It does not start or stop a tunnel. For a connection check, use a
    short-lived read-only token and call list_files.
  </small>
</details>

<style>
  details {
    border-top: 1px solid var(--border);
    padding-top: 14px;
    margin-top: 14px;
  }
  .actions {
    margin-bottom: 15px;
  }
  label {
    margin: 12px 0;
  }
</style>
