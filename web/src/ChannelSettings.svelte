<script lang="ts">
  import Lock from '@lucide/svelte/icons/lock'
  import { CHANNEL_LABELS, type Channels, type Channel } from './api'
  let {
    channels,
    busy,
    update,
    save,
    test,
  }: {
    channels: Channels
    busy: boolean
    update: (channel: Channel, enabled: boolean) => Promise<unknown>
    save: (
      channel: Channel,
      args: { values?: Record<string, string>; clear?: boolean },
      success: string,
    ) => Promise<boolean>
    test: (channel: Channel) => Promise<boolean>
  } = $props()
  type Field = { key: string; label: string; secret?: boolean; placeholder?: string }
  const providers: {
    id: Channel
    label: string
    switchLabel: string
    note: string
    fields: Field[]
  }[] = [
    {
      id: 'telegram',
      label: 'Telegram',
      switchLabel: CHANNEL_LABELS.telegram,
      note: 'Private bot chat · Long polling',
      fields: [
        {
          key: 'AMCP_TELEGRAM_TOKEN',
          label: 'Bot token',
          secret: true,
          placeholder: '123456:ABC',
        },
        {
          key: 'AMCP_TELEGRAM_OWNER',
          label: 'Owner user ID',
          placeholder: 'Numeric Telegram user ID',
        },
      ],
    },
    {
      id: 'whatsapp',
      label: 'WhatsApp Business',
      switchLabel: CHANNEL_LABELS.whatsapp,
      note: 'Signed webhook · Business Platform',
      fields: [
        { key: 'AMCP_WA_TOKEN', label: 'Cloud API access token', secret: true },
        { key: 'AMCP_WA_PHONE_ID', label: 'Phone number ID' },
        { key: 'AMCP_WA_OWNER', label: 'Recipient WhatsApp ID' },
        { key: 'AMCP_WA_APP_SECRET', label: 'Meta app secret', secret: true },
        { key: 'AMCP_WA_VERIFY_TOKEN', label: 'Webhook verify token', secret: true },
        { key: 'AMCP_WA_VERSION', label: 'Graph API version', placeholder: 'v23.0' },
        { key: 'AMCP_WA_PORT', label: 'Webhook port', placeholder: '8933' },
      ],
    },
    {
      id: 'webhook',
      label: CHANNEL_LABELS.webhook,
      switchLabel: CHANNEL_LABELS.webhook,
      note: 'Dedicated listener · Signed decisions',
      fields: [
        {
          key: 'AMCP_WEBHOOK_URL',
          label: 'HTTPS receiver URL',
          placeholder: 'https://hooks.example.org/decision',
        },
        { key: 'AMCP_WEBHOOK_SECRET', label: 'Signing secret', secret: true },
        { key: 'AMCP_WEBHOOK_PORT', label: 'Listener port', placeholder: '8934' },
      ],
    },
    {
      id: 'ntfy',
      label: CHANNEL_LABELS.ntfy,
      switchLabel: CHANNEL_LABELS.ntfy,
      note: 'Notification only · Review locally',
      fields: [
        {
          key: 'AMCP_NTFY_URL',
          label: 'Private topic URL',
          placeholder: 'https://ntfy.example.org/topic',
        },
      ],
    },
  ]
  function blankDrafts() {
    const drafts: Record<string, string> = {}
    for (const provider of providers) {
      for (const field of provider.fields) drafts[field.key] = ''
    }
    return drafts
  }
  let drafts = $state<Record<string, string>>(blankDrafts())
  let saving = $state<Channel | null>(null)
  async function submit(event: SubmitEvent, id: Channel) {
    event.preventDefault()
    const provider = providers.find((item) => item.id === id)
    if (!provider) return
    const values: Record<string, string> = {}
    for (const field of provider.fields) {
      const value = drafts[field.key] ?? ''
      if (value !== '') values[field.key] = value
    }
    if (!Object.keys(values).length) return
    saving = id
    const ok = await save(
      id,
      { values },
      'Saved to private service.env. Restart the gateway to apply.',
    )
    if (ok) {
      for (const field of provider.fields) drafts[field.key] = ''
    }
    saving = null
  }
  async function clear(id: Channel) {
    if (!confirm('Remove saved credentials for ' + CHANNEL_LABELS[id] + ' and disable it?')) {
      return
    }
    saving = id
    await save(id, { clear: true }, 'Channel configuration cleared. Restart the gateway to apply.')
    saving = null
  }
  async function sendTest(id: Channel) {
    saving = id
    await test(id)
    saving = null
  }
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
        {#if channels[p.id].enabled}
          <div class="channel-test">
            <button
              type="button"
              class="link"
              disabled={busy || saving === p.id}
              onclick={() => sendTest(p.id)}
            >
              Send test notification
            </button>
          </div>
        {/if}
        <details>
          <summary>Set up {p.label}</summary>
          <p>
            Values are written to the private <code>service.env</code> file and never returned to
            this console. Save here, restart the gateway, then enable the channel.
          </p>
          <form class="channel-form" onsubmit={(event) => submit(event, p.id)}>
            {#each p.fields as f}
              <label>
                {f.label}
                <input
                  type={f.secret ? 'password' : 'text'}
                  autocomplete={f.secret ? 'new-password' : 'off'}
                  placeholder={f.placeholder || ''}
                  bind:value={drafts[f.key]}
                />
                <small><code>{f.key}</code></small>
              </label>
            {/each}
            <div class="channel-actions">
              <button class="primary" disabled={busy || saving === p.id}>
                Save {p.label}
              </button>
              {#if channels[p.id].configured}
                <button
                  type="button"
                  class="link danger"
                  disabled={busy || saving === p.id}
                  onclick={() => clear(p.id)}
                >
                  Clear saved
                </button>
              {/if}
            </div>
          </form>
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
  .channel-form {
    margin-top: 8px;
  }
  .channel-form label {
    margin: 10px 0;
  }
  .channel-form input {
    width: 100%;
  }
  .channel-form small {
    margin-top: 3px;
  }
  .channel-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
  }
  .channel-test {
    margin-top: 6px;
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
