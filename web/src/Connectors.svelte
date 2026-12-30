<script lang="ts">
  import type { Snapshot } from './api'
  import { locale, t } from './i18n'
  let {
    snapshot,
    action,
    busy,
  }: {
    snapshot: Snapshot
    action: (op: string, args: unknown, success: string) => Promise<unknown>
    busy: boolean
  } = $props()
  let tokens = $state<Record<string, string>>({})
  function update(name: string, op: string) {
    const token = op === 'save' ? tokens[name] : undefined
    tokens[name] = ''
    void action(
      'connector',
      { name, action: op, token },
      t($locale, op === 'save' ? 'connectors.savedMsg' : 'connectors.updatedMsg'),
    )
  }
</script>

{#if Object.keys(snapshot.vault.entries).length}
  <section class="connectors-section">
    <h2>{t($locale, 'connectors.title')}</h2>
    <p>{t($locale, 'connectors.intro')}</p>
    <div class="ledger">
      {#each Object.entries(snapshot.vault.entries) as [id, c]}
        <article class={['entry', { approved: c.enabled }]}>
          <div class="entry-head">
            <strong>{id}</strong>
            <span class={['tag', c.enabled ? 'approved' : '']}>
              {c.enabled ? t($locale, 'connectors.enabled') : t($locale, 'connectors.disabled')}
            </span>
            <span class="right">
              <button
                disabled={busy ||
                  (!c.enabled &&
                    snapshot.jobs[id].connector?.kind === 'github' &&
                    (!snapshot.vault.unlocked || !c.stored))}
                onclick={() => update(id, c.enabled ? 'disable' : 'enable')}
              >
                {c.enabled ? t($locale, 'connectors.disable') : t($locale, 'connectors.enable')}
              </button>
            </span>
          </div>
          <div class="entry-meta">
            {snapshot.jobs[id].connector?.kind} · {snapshot.jobs[id].connector?.repository ||
              snapshot.jobs[id].connector?.view ||
              t($locale, 'connectors.defaultView')}
          </div>
          <p class="entry-summary">{t($locale, 'connectors.reporting')}</p>
          {#if snapshot.jobs[id].connector?.kind === 'github'}
            {#if snapshot.vault.unlocked}
              <div class="connector-token">
                <label>
                  {c.stored
                    ? t($locale, 'connectors.replaceToken')
                    : t($locale, 'connectors.githubToken')}<input
                    type="password"
                    autocomplete="off"
                    bind:value={tokens[id]}
                  />
                </label>
                <button disabled={busy || !tokens[id]} onclick={() => update(id, 'save')}>
                  {t($locale, 'connectors.saveToken')}
                </button>
              </div>
            {:else}<p>{t($locale, 'connectors.vaultHelp')}</p>{/if}
            {#if c.stored}<button
                class="danger small"
                disabled={busy}
                onclick={() =>
                  confirm(t($locale, 'connectors.forgetConfirm')) && update(id, 'forget')}
              >
                {t($locale, 'connectors.forget')}
              </button>{/if}
          {/if}
        </article>
      {/each}
    </div>
  </section>
{/if}
