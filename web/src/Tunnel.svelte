<script lang="ts">
  import { locale, t } from './i18n'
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
  <summary
    >{!tunnels.length ? t($locale, 'tunnel.connectThrough') : t($locale, 'tunnel.manage')}</summary
  >
  <p>
    {t($locale, 'tunnel.intro', { local })}
  </p>
  <label>
    {t($locale, 'tunnel.setupGuide')}
    <select bind:value={service}>
      <option value="custom">{t($locale, 'tunnel.existingHttps')}</option>
      <option value="tailscale">{t($locale, 'tunnel.tailscale')}</option>
      <option value="cloudflare">{t($locale, 'tunnel.cloudflare')}</option>
    </select>
  </label>
  {#if service === 'tailscale'}
    <p>{t($locale, 'tunnel.tailscaleHelp')}</p>
    <pre>tailscale serve --bg {origin}</pre>
    <small>{t($locale, 'tunnel.tailscaleNote')}</small>
  {:else if service === 'cloudflare'}
    <p>{t($locale, 'tunnel.cloudflareHelp', { origin })}</p>
  {:else}
    <p>{t($locale, 'tunnel.customHelp')}</p>
  {/if}
  {#if tunnels.length < limit}
    <form
      onsubmit={(e) => {
        e.preventDefault()
        save(url.trim(), 'add')
      }}
    >
      <label>
        {t($locale, 'tunnel.publicUrl')}<input
          type="url"
          bind:value={url}
          placeholder="https://gateway.example.org/mcp"
          required
        />
      </label>
      <div class="actions">
        <button class="primary" disabled={busy || !url.trim()}>{t($locale, 'tunnel.saveUrl')}</button>
      </div>
    </form>
  {:else}
    <p>{t($locale, 'tunnel.slotsFull', { count: limit })}</p>
  {/if}
  <small>{t($locale, 'tunnel.note')}</small>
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
