<script lang="ts">
  import Copy from '@lucide/svelte/icons/copy'
  import X from '@lucide/svelte/icons/x'
  import { locale, t, type MessageKey } from './i18n'
  let {
    endpoint,
    paused,
    copy,
    onclose,
    addConnection,
    navigate,
  }: {
    endpoint: string
    paused: boolean
    copy: (text: string) => void
    onclose: () => void
    addConnection: () => void
    navigate: (page: string) => void
  } = $props()
  let copied = $state('')
  const terms: [MessageKey, MessageKey][] = [
    ['term.ownerKey', 'term.ownerKeyDesc'],
    ['term.connection', 'term.connectionDesc'],
    ['term.agentToken', 'term.agentTokenDesc'],
    ['term.mcp', 'term.mcpDesc'],
    ['term.local', 'term.localDesc'],
    ['term.rules', 'term.rulesDesc'],
    ['term.lease', 'term.leaseDesc'],
    ['term.kill', 'term.killDesc'],
    ['term.embeddings', 'term.embeddingsDesc'],
    ['term.handoff', 'term.handoffDesc'],
  ]
</script>

<button class="drawer-backdrop" type="button" aria-label={t($locale, 'help.closeGuide')} onclick={onclose}></button>
<div class="drawer help-drawer" role="dialog" aria-modal="true" aria-labelledby="help-title">
  <div class="drawer-head">
    <div>
      <small class="kicker">{t($locale, 'help.kicker')}</small>
      <h2 id="help-title">{t($locale, 'help.title')}</h2>
    </div>
    <button class="icon" type="button" aria-label={t($locale, 'help.close')} onclick={onclose}>
      <X size={18} />
    </button>
  </div>
  <p class="drawer-help">{t($locale, 'help.intro')}</p>

  <section class="help-section">
    <h3>{t($locale, 'help.startTitle')}</h3>
    <ol class="help-steps">
      <li>
        <strong>{t($locale, 'help.step1Title')}</strong>
        <span>{t($locale, 'help.step1')}</span>
        <button type="button" disabled={paused} onclick={addConnection}>
          {t($locale, 'help.addConnection')}
        </button>
      </li>
      <li>
        <strong>{t($locale, 'help.step2Title')}</strong>
        <span>{t($locale, 'help.step2')}</span>
        <div class="endpoint help-endpoint">
          <code>{endpoint}</code>
          <button
            type="button"
            class="icon"
            aria-label={t($locale, 'help.copyAddress')}
            onclick={() => {
              copy(endpoint)
              copied = t($locale, 'help.addressCopied')
            }}
          >
            <Copy size={15} />
          </button>
        </div>
        {#if copied}<small class="copied" aria-live="polite">{copied}</small>{/if}
      </li>
      <li>
        <strong>{t($locale, 'help.step3Title')}</strong>
        <span>{t($locale, 'help.step3')}</span>
        <button
          type="button"
          class="link"
          onclick={() => {
            onclose()
            navigate('Approvals')
          }}
        >
          {t($locale, 'help.openApprovals')}
        </button>
      </li>
    </ol>
  </section>

  <section class="help-section">
    <h3>{t($locale, 'help.webTitle')}</h3>
    <p>{t($locale, 'help.webBody')}</p>
    <button
      type="button"
      onclick={() => {
        onclose()
        navigate('Connections')
      }}
    >
      {t($locale, 'help.openConnections')}
    </button>
  </section>

  <section class="help-section">
    <h3>{t($locale, 'help.wordsTitle')}</h3>
    <dl class="help-terms">
      {#each terms as [term, meaning]}
        <div>
          <dt>{t($locale, term)}</dt>
          <dd>{t($locale, meaning)}</dd>
        </div>
      {/each}
    </dl>
  </section>

  <section class="help-section">
    <h3>{t($locale, 'help.questionsTitle')}</h3>
    <p>
      <strong>{t($locale, 'help.q1Title')}</strong> {t($locale, 'help.q1')}
    </p>
    <p>
      <strong>{t($locale, 'help.q2Title')}</strong> {t($locale, 'help.q2')}
    </p>
    <p>
      <strong>{t($locale, 'help.q3Title')}</strong> {t($locale, 'help.q3')}
    </p>
    <p>{t($locale, 'help.more')}</p>
  </section>
</div>

<style>
  .help-drawer {
    width: min(480px, 100vw);
  }
  .help-section {
    border: 0;
    box-shadow: none;
    padding: 0;
    margin: 20px 0 0;
    background: transparent;
  }
  .help-section h3 {
    margin: 0 0 8px;
    font-size: 13px;
    font-weight: 650;
    letter-spacing: -0.1px;
  }
  .help-section p {
    margin: 0 0 10px;
    font-size: 12.5px;
    line-height: 1.55;
  }
  .help-steps {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 14px;
  }
  .help-steps li {
    font-size: 12.5px;
    line-height: 1.55;
    color: var(--sub);
  }
  .help-steps li > span {
    display: block;
    margin-top: 2px;
  }
  .help-steps li > strong {
    color: var(--text);
    font-weight: 600;
  }
  .help-steps button {
    margin-top: 8px;
  }
  .help-endpoint {
    margin: 8px 0 0;
    padding: 8px 10px;
  }
  .copied {
    margin-top: 4px;
    color: var(--mint);
    font-weight: 500;
  }
  .help-terms {
    margin: 0;
    display: grid;
    gap: 10px;
  }
  .help-terms div {
    display: grid;
    gap: 1px;
  }
  .help-terms dt {
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
  }
  .help-terms dd {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--sub);
  }
</style>
