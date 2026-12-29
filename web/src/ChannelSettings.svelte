<script lang="ts">
  import Lock from '@lucide/svelte/icons/lock'
  import { CHANNEL_LABELS, type Channels, type Channel } from './api'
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
      switchLabel: CHANNEL_LABELS.telegram,
      note: 'Private bot chat · Long polling',
      config: 'AMCP_TELEGRAM_TOKEN\nAMCP_TELEGRAM_OWNER',
    },
    {
      id: 'whatsapp',
      label: 'WhatsApp Business',
      switchLabel: CHANNEL_LABELS.whatsapp,
      note: 'Signed webhook · Business Platform',
      config:
        'AMCP_WA_TOKEN\nAMCP_WA_PHONE_ID\nAMCP_WA_OWNER\nAMCP_WA_APP_SECRET\nAMCP_WA_VERIFY_TOKEN\nAMCP_WA_VERSION',
    },
    {
      id: 'webhook',
      label: CHANNEL_LABELS.webhook,
      switchLabel: CHANNEL_LABELS.webhook,
      note: 'Dedicated listener · Signed decisions',
      config: 'AMCP_WEBHOOK_URL\nAMCP_WEBHOOK_SECRET\nAMCP_WEBHOOK_PORT',
    },
    {
      id: 'ntfy',
      label: CHANNEL_LABELS.ntfy,
      switchLabel: CHANNEL_LABELS.ntfy,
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
  <div class="channels-head">
    <h2>Approval channels</h2>
    <p>
      Optional and off by default. Enabled channels push eligible requests to your phone while the
      console is closed, then take the first decision. They receive the agent number, tool name and
      expiry; eligible read requests may include relative paths. Writes, memory edits and jobs stay
      locally reviewable. Adapters are experimental.
    </p>
  </div>
  <div class="ledger">
    {#each providers as p}
      <article class={['entry', { approved: channels[p.id].enabled }]}>
        <div class="entry-head">
          <strong>{p.label}</strong>
          {#if channels[p.id].configured}
            <span class={['tag', channels[p.id].enabled ? 'approved' : '']}>
              {channels[p.id].enabled ? 'Enabled' : 'Off'}
            </span>
          {:else}
            <span class="tag">Not configured</span>
          {/if}
          <span class="right">
            {#if channels[p.id].configured}
              <button
                type="button"
                class="switch"
                role="switch"
                aria-label={p.switchLabel}
                aria-checked={channels[p.id].enabled}
                disabled={busy}
                onclick={() => toggle(p.id)}
              >
                <span></span>
              </button>
            {:else}
              <span class="muted-note">Set up below</span>
            {/if}
          </span>
        </div>
        <div class="entry-meta">
          {p.note}
          {#if channels[p.id].configured}
            · {channels[p.id].enabled ? 'Enabled for new requests' : 'Off'}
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
      </article>
    {/each}
  </div>
  {#if channels.owner_chat}<p class="owner-chat">
      Owner chat is on. Send /ask in your private Telegram or WhatsApp conversation. Chat shares the
      prompt with your selected model.
    </p>{/if}
  <div class="privacy">
    <Lock size={16} />
    <small>
      {channels.share_paths
        ? 'File paths are shared because path sharing is enabled.'
        : 'File paths stay local unless path sharing is enabled.'} An agent can never approve its own
      request.
    </small>
  </div>
</section>

<style>
  .channels-head {
    margin-bottom: 14px;
  }
  .channels-head p {
    margin: 6px 0 0;
    font-size: 12.5px;
    max-width: 74ch;
  }
  .switch {
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    width: 42px;
    min-height: 24px;
    height: 24px;
    padding: 2px;
    background: var(--bg);
    justify-content: flex-start;
    flex-shrink: 0;
  }
  .switch:hover:not(:disabled) {
    background: var(--bg);
    border-color: var(--faint);
  }
  .switch[aria-checked='true'] {
    background: var(--accent);
    border-color: var(--accent);
    justify-content: flex-end;
  }
  .switch span {
    border-radius: 50%;
    width: 18px;
    height: 18px;
    background: #fff;
  }
  .muted-note {
    color: var(--faint);
    font-size: 12px;
  }
  .entry details {
    margin-top: 10px;
  }
  .entry summary {
    font-size: 12.5px;
  }
  .entry details p {
    margin: 8px 0;
    font-size: 12px;
  }
  .entry details pre {
    margin: 8px 0;
  }
  .owner-chat {
    font-size: 12.5px;
    margin: 14px 0 0;
  }
  .privacy {
    display: flex;
    align-items: center;
    gap: 10px;
    background: var(--mint-tint);
    border-radius: 9px;
    padding: 13px 15px;
    margin-top: 16px;
    color: var(--mint-ink);
  }
  .privacy small {
    color: inherit;
    font-size: 12px;
  }
  @media (max-width: 580px) {
    .entry-head {
      flex-wrap: wrap;
    }
    .entry-head .right {
      margin-left: auto;
    }
  }
</style>
