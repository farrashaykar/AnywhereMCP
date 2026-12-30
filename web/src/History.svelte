<script lang="ts">
  import { runOutcomeLabel, runOutcomeTone, timestamp, toolLabel, type Snapshot } from './api'
  import { locale, t } from './i18n'
  import Download from '@lucide/svelte/icons/download'
  let {
    history,
    events,
    busy,
    action,
  }: {
    history: Snapshot['history']
    events: Snapshot['events']
    busy: boolean
    action: (op: string, args: unknown, success: string) => Promise<unknown>
  } = $props()
  let filter = $state('')
  let runs = $derived(history.runs.filter((r) => !filter || filter === r.actor))
  function toggle() {
    if (
      !confirm(
        t($locale, history.enabled ? 'hist.disableConfirm' : 'hist.enableConfirm'),
      )
    )
      return
    void action(
      'checkpoints',
      { enabled: !history.enabled },
      t($locale, 'msg.recoveryUpdated'),
    )
  }
  function download() {
    const data = JSON.stringify(
      {
        captured_at: new Date().toISOString(),
        runs,
        events: events.filter((e) => !filter || e.actor === filter),
      },
      null,
      2,
    )
    const link = document.createElement('a')
    link.href = URL.createObjectURL(new Blob([data], { type: 'application/json' }))
    link.download = 'anywheremcp-activity.json'
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 1000)
  }
</script>

<section class="activity-section">
  <div class="section-head">
    <h2>{t($locale, 'hist.runs')}</h2>
    <div class="inline">
      <select aria-label={t($locale, 'hist.filterAria')} bind:value={filter}>
        <option value="">{t($locale, 'hist.allConnections')}</option>
        {#each [...new Set(history.runs.map((r) => r.actor))] as actor}
          <option value={actor}>{actor}</option>
        {/each}
      </select>
      <button onclick={download}><Download size={15} /> {t($locale, 'hist.export')}</button>
    </div>
  </div>
  <p class="section-help">{t($locale, 'hist.help')}</p>
  {#if runs.length}
    <div class="ledger">
      {#each runs as run}
        <article class="entry">
          <div class="entry-head">
            <strong>{toolLabel(run.tool)}</strong>
            <code class="tool-raw">{run.tool}</code>
            <span class={['tag', runOutcomeTone(run.outcome)]}
              >{runOutcomeLabel(run.outcome, $locale)}</span
            >
            <span class="right mono">{run.ms === null ? '-' : run.ms + ' ms'}</span>
          </div>
          <div class="entry-meta">
            #{run.id} · {run.actor} · {timestamp(run.at)}
          </div>
        </article>
      {/each}
    </div>
  {:else}
    <div class="ledger">
      <div class="entry entry-empty">
        <div class="entry-summary">{t($locale, 'hist.noRuns')}</div>
      </div>
    </div>
  {/if}
</section>
<section class="activity-section">
  <div class="section-head">
    <h2>{t($locale, 'hist.recovery')}</h2>
    <button disabled={busy} onclick={toggle}>
      {history.enabled ? t($locale, 'hist.disableErase') : t($locale, 'hist.enableRecovery')}
    </button>
  </div>
  <p class="section-help">{t($locale, 'hist.recoveryHelp')}</p>
  {#if history.checkpoints.length}
    <div class="ledger">
      {#each history.checkpoints as item}
        <article class="entry">
          <div class="entry-head">
            <code>{item.path}</code>
            <span class="tag">{item.new ? t($locale, 'hist.created') : t($locale, 'hist.updated')}</span>
            <span class="right">
              <button
                disabled={busy}
                onclick={() =>
                  confirm(
                    t(
                      $locale,
                      item.new
                        ? 'hist.rollbackRemoveConfirm'
                        : 'hist.rollbackRestoreConfirm',
                    ) +
                      '\n' +
                      item.path,
                  ) && action('rollback', { id: item.id }, t($locale, 'msg.writeReverted'))}
              >
                {t($locale, 'hist.rollback')}
              </button>
            </span>
          </div>
          <div class="entry-meta">
            #{item.id} · {item.actor} · {timestamp(item.at)}
          </div>
        </article>
      {/each}
    </div>
  {:else}
    <div class="ledger">
      <div class="entry entry-empty">
        <div class="entry-summary">{t($locale, 'hist.noCheckpoints')}</div>
      </div>
    </div>
  {/if}
</section>

<style>
  .activity-section {
    padding: 0;
    border: 0;
    background: transparent;
    box-shadow: none;
  }
  .section-head .inline {
    gap: 8px;
  }
</style>
