<script lang="ts">
  import Send from '@lucide/svelte/icons/send'
  import MessageCircle from '@lucide/svelte/icons/message-circle'
  import Lock from '@lucide/svelte/icons/lock'
  import type { Channels, Channel } from './api'
  let {
    channels,
    busy,
    update,
  }: {
    channels: Channels
    busy: boolean
    update: (channel: Channel, enabled: boolean) => Promise<void>
  } = $props()
  const providers = [
    {
      id: 'telegram',
      label: 'Telegram',
      icon: Send,
      note: 'Private bot chat · Long polling',
      config: 'AMCP_TELEGRAM_TOKEN\nAMCP_TELEGRAM_OWNER',
    },
    {
      id: 'whatsapp',
      label: 'WhatsApp',
      icon: MessageCircle,
      note: 'Business Platform · Signed webhook',
      config:
        'AMCP_WA_TOKEN\nAMCP_WA_PHONE_ID\nAMCP_WA_OWNER\nAMCP_WA_APP_SECRET\nAMCP_WA_VERIFY_TOKEN\nAMCP_WA_VERSION',
    },
    {
      id: 'webhook',
      label: 'Webhook',
      icon: Send,
      note: 'Signed decisions · Dedicated listener',
      config: 'AMCP_WEBHOOK_URL\nAMCP_WEBHOOK_SECRET\nAMCP_WEBHOOK_PORT',
    },
    {
      id: 'ntfy',
      label: 'ntfy',
      icon: MessageCircle,
      note: 'Notification only · Review locally',
      config: 'AMCP_NTFY_URL',
    },
  ] as const
  function toggle(id: Channel) {
    if (!channels[id].enabled) {
      const disclosure = channels.share_paths
        ? 'Eligible read requests include relative paths.'
        : 'File paths stay private.'
      if (!confirm('Send the agent number, tool name and expiry to this provider? ' + disclosure))
        return
    }
    void update(id, !channels[id].enabled)
  }
</script>

<section>
  <h2>Approval channels</h2>
  <p>
    New requests go to every enabled channel. The first decision wins. You can always review
    requests here or in the CLI.
  </p>
  {#each providers as p}
    <div class="row">
      <div class="tile"><p.icon size={19} /></div>
      <div class="grow">
        <strong>{p.label}</strong>
        <small>{p.note}</small>
        {#if channels[p.id].configured}<small class="state">
            {channels[p.id].enabled ? 'Enabled for new requests' : 'Off'}
          </small>{/if}
      </div>
      {#if channels[p.id].configured}
        <button
          type="button"
          class="switch"
          role="switch"
          aria-label={p.label}
          aria-checked={channels[p.id].enabled}
          disabled={busy}
          onclick={() => toggle(p.id)}
        >
          <span></span>
        </button>
      {:else}
        <span class="tag">Not configured</span>
      {/if}
    </div>
    <details>
      <summary>Set up {p.label}</summary>
      <p>
        Set these environment variables on the host, restart the gateway and enable the channel
        here.
      </p>
      <pre>{p.config}</pre>
      {#if p.id === 'telegram'}
        <small>
          Use a dedicated bot and your numeric user ID. Send the bot a private message before
          enabling it.
        </small>
      {:else if p.id === 'whatsapp'}
        <small>
          Forward only /webhooks/whatsapp to the dedicated listener on port 8933 by default.
          Interactive messages require an active customer service window.
        </small>
      {/if}
    </details>
  {/each}
  {#if channels.owner_chat}<p>
      Owner chat is on. Send /ask in your private Telegram or WhatsApp conversation. Chat shares the
      prompt with your selected model.
    </p>{/if}
  <div class="privacy">
    <Lock size={16} />
    <small>
      {channels.share_paths
        ? 'Eligible read requests may include relative paths.'
        : 'File paths stay local.'} For writes, memory and jobs set to Ask, review and approve locally.
      Alerts omit file contents and tokens.
    </small>
  </div>
</section>

<style>
  .state {
    color: var(--link);
    font-weight: 600;
  }
  .tile {
    display: grid;
    place-items: center;
    padding: 10px;
    background: var(--soft);
    color: var(--link);
    border-radius: 10px;
  }
  .switch {
    border: 0;
    border-radius: 20px;
    width: 42px;
    padding: 3px;
    background: var(--sub);
    justify-content: flex-start;
    flex-shrink: 0;
  }
  .switch:hover:not(:disabled) {
    background: var(--sub);
  }
  .switch[aria-checked='true'] {
    background: var(--accent);
    justify-content: flex-end;
  }
  .switch span {
    border-radius: 50%;
    width: 18px;
    height: 18px;
    background: #fff;
  }
  .privacy {
    display: flex;
    gap: 10px;
    background: var(--bg);
    border-radius: 9px;
    padding: 14px;
    margin-top: 20px;
    color: var(--sub);
  }
  summary {
    cursor: pointer;
    color: var(--link);
    font-size: 13px;
    padding-top: 8px;
  }
  details {
    margin-left: 53px;
  }
  @media (max-width: 580px) {
    details {
      margin-left: 0;
    }
    .tile {
      display: none;
    }
  }
</style>
