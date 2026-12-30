<script lang="ts">
  import Lock from '@lucide/svelte/icons/lock'
  import { channelLabel, type Channels, type Channel } from './api'
  import { locale, t, type MessageKey } from './i18n'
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
  type Field = { key: string; label: MessageKey; secret?: boolean; placeholder?: string }
  const providers: {
    id: Channel
    note: MessageKey
    fields: Field[]
  }[] = [
    {
      id: 'telegram',
      note: 'channels.noteTelegram',
      fields: [
        {
          key: 'AMCP_TELEGRAM_TOKEN',
          label: 'channels.fieldBotToken',
          secret: true,
          placeholder: '123456:ABC',
        },
        {
          key: 'AMCP_TELEGRAM_OWNER',
          label: 'channels.fieldOwnerId',
          placeholder: 'Numeric Telegram user ID',
        },
      ],
    },
    {
      id: 'whatsapp',
      note: 'channels.noteWhatsapp',
      fields: [
        { key: 'AMCP_WA_TOKEN', label: 'channels.fieldCloudToken', secret: true },
        { key: 'AMCP_WA_PHONE_ID', label: 'channels.fieldPhoneId' },
        { key: 'AMCP_WA_OWNER', label: 'channels.fieldRecipient' },
        { key: 'AMCP_WA_APP_SECRET', label: 'channels.fieldAppSecret', secret: true },
        { key: 'AMCP_WA_VERIFY_TOKEN', label: 'channels.fieldVerifyToken', secret: true },
        { key: 'AMCP_WA_VERSION', label: 'channels.fieldGraphVersion', placeholder: 'v23.0' },
        { key: 'AMCP_WA_PORT', label: 'channels.fieldWebhookPort', placeholder: '8933' },
      ],
    },
    {
      id: 'webhook',
      note: 'channels.noteWebhook',
      fields: [
        {
          key: 'AMCP_WEBHOOK_URL',
          label: 'channels.fieldReceiver',
          placeholder: 'https://hooks.example.org/decision',
        },
        { key: 'AMCP_WEBHOOK_SECRET', label: 'channels.fieldSigning', secret: true },
        { key: 'AMCP_WEBHOOK_PORT', label: 'channels.fieldListener', placeholder: '8934' },
      ],
    },
    {
      id: 'ntfy',
      note: 'channels.noteNtfy',
      fields: [
        {
          key: 'AMCP_NTFY_URL',
          label: 'channels.fieldTopic',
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
    const ok = await save(id, { values }, t($locale, 'channels.savedMsg'))
    if (ok) {
      for (const field of provider.fields) drafts[field.key] = ''
    }
    saving = null
  }
  async function clear(id: Channel) {
    if (!confirm(t($locale, 'channels.clearConfirm', { channel: channelLabel(id, $locale) }))) {
      return
    }
    saving = id
    await save(id, { clear: true }, t($locale, 'channels.clearedMsg'))
    saving = null
  }
  async function sendTest(id: Channel) {
    saving = id
    await test(id)
    saving = null
  }
  function toggle(id: Channel) {
    if (!channels[id].enabled) {
      const disclosure = t(
        $locale,
        channels.share_paths ? 'channels.pathsShared' : 'channels.pathsPrivate',
      )
      if (!confirm(t($locale, 'channels.toggleConfirm', { disclosure }))) return
    }
    void update(id, !channels[id].enabled)
  }
</script>

<section>
  <div class="channels-head">
    <h2>{t($locale, 'channels.title')}</h2>
    <p>{t($locale, 'channels.intro')}</p>
  </div>
  <div class="ledger">
    {#each providers as p}
      <article class={['entry', { approved: channels[p.id].enabled }]}>
        <div class="entry-head">
          <strong>{channelLabel(p.id, $locale)}</strong>
          {#if channels[p.id].configured}
            <span class={['tag', channels[p.id].enabled ? 'approved' : '']}>
              {channels[p.id].enabled ? t($locale, 'channels.enabled') : t($locale, 'channels.off')}
            </span>
          {:else}
            <span class="tag">{t($locale, 'channels.notConfigured')}</span>
          {/if}
          <span class="right">
            {#if channels[p.id].configured}
              <button
                type="button"
                class="switch"
                role="switch"
                aria-label={channelLabel(p.id, $locale)}
                aria-checked={channels[p.id].enabled}
                disabled={busy}
                onclick={() => toggle(p.id)}
              >
                <span></span>
              </button>
            {:else}
              <span class="muted-note">{t($locale, 'channels.setupBelow')}</span>
            {/if}
          </span>
        </div>
        <div class="entry-meta">
          {t($locale, p.note)}
          {#if channels[p.id].configured}
            · {channels[p.id].enabled
              ? t($locale, 'channels.enabledForNew')
              : t($locale, 'channels.off')}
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
              {t($locale, 'channels.sendTest')}
            </button>
          </div>
        {/if}
        <details>
          <summary
            >{t($locale, 'channels.setupLabel', { label: channelLabel(p.id, $locale) })}</summary
          >
          <p>
            {t($locale, 'channels.setupHelp')}
          </p>
          <form class="channel-form" onsubmit={(event) => submit(event, p.id)}>
            {#each p.fields as f}
              <label>
                {t($locale, f.label)}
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
                {t($locale, 'channels.saveLabel', { label: channelLabel(p.id, $locale) })}
              </button>
              {#if channels[p.id].configured}
                <button
                  type="button"
                  class="link danger"
                  disabled={busy || saving === p.id}
                  onclick={() => clear(p.id)}
                >
                  {t($locale, 'channels.clearSaved')}
                </button>
              {/if}
            </div>
          </form>
        </details>
      </article>
    {/each}
  </div>
  {#if channels.owner_chat}<p class="owner-chat">
      {t($locale, 'channels.ownerChat')}
    </p>{/if}
  <div class="privacy">
    <Lock size={16} />
    <small>
      {t($locale, channels.share_paths ? 'channels.privacyShared' : 'channels.privacyLocal')}{t(
        $locale,
        'channels.privacyAgent',
      )}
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
