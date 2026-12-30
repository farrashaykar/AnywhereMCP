<script lang="ts">
  import { runOutcomeLabel, runOutcomeTone, timestamp, toolLabel, type Snapshot } from './api'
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
        history.enabled
          ? 'Disable recovery and erase all saved file copies?'
          : 'Keep up to 20 previous file versions in the local database? Copies are unencrypted.',
      )
    )
      return
    void action('checkpoints', { enabled: !history.enabled }, 'Recovery settings updated.')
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
    <h2>Tool runs</h2>
    <div class="inline">
      <select aria-label="Filter by connection" bind:value={filter}>
        <option value="">All connections</option>
        {#each [...new Set(history.runs.map((r) => r.actor))] as actor}
          <option value={actor}>{actor}</option>
        {/each}
      </select>
      <button onclick={download}><Download size={15} /> Export activity</button>
    </div>
  </div>
  <p class="section-help">
    Up to 100 recent runs. Export includes matching recent events, without arguments or results.
  </p>
  {#if runs.length}
    <div class="ledger">
      {#each runs as run}
        <article class="entry">
          <div class="entry-head">
            <strong>{toolLabel(run.tool)}</strong>
            <code class="tool-raw">{run.tool}</code>
            <span class={['tag', runOutcomeTone(run.outcome)]}>{runOutcomeLabel(run.outcome)}</span>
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
        <div class="entry-summary">No matching runs. Clear the filter or run a tool.</div>
      </div>
    </div>
  {/if}
</section>
<section class="activity-section">
  <div class="section-head">
    <h2>File recovery</h2>
    <button disabled={busy} onclick={toggle}>
      {history.enabled ? 'Disable and erase' : 'Enable recovery'}
    </button>
  </div>
  <p class="section-help">
    Keep the last 20 writes made through this gateway. Rollback checks the file revision first.
  </p>
  {#if history.checkpoints.length}
    <div class="ledger">
      {#each history.checkpoints as item}
        <article class="entry">
          <div class="entry-head">
            <code>{item.path}</code>
            <span class="tag">{item.new ? 'Created' : 'Updated'}</span>
            <span class="right">
              <button
                disabled={busy}
                onclick={() =>
                  confirm(
                    (item.new
                      ? 'Remove the file created by this write?'
                      : 'Restore the previous version?') +
                      '\n' +
                      item.path,
                  ) && action('rollback', { id: item.id }, 'Write reverted.')}
              >
                Roll back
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
        <div class="entry-summary">
          No file checkpoints yet. Enable recovery before editing if you need rollback.
        </div>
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
