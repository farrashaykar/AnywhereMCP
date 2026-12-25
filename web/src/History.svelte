<script lang="ts">
  import { timestamp, type Snapshot } from './api'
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
    action: (op: string, args: unknown, success: string) => Promise<void>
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

<section>
  <div class="split">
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
  <small>
    Up to 100 recent runs. Export includes matching recent events, without arguments or results.
  </small>
  {#each runs as run}
    <div class="row">
      <div class="grow">
        <code>{run.tool}</code>
        <small>#{run.id} · {run.actor} · {timestamp(run.at)}</small>
      </div>
      <small>{run.ms === null ? '—' : run.ms + ' ms'}</small>
      <span class="tag">{run.outcome}</span>
    </div>
  {:else}
    <p>No matching runs.</p>
  {/each}
</section>
<section>
  <div class="split">
    <h2>File recovery</h2>
    <button disabled={busy} onclick={toggle}>
      {history.enabled ? 'Disable and erase' : 'Enable recovery'}
    </button>
  </div>
  <p>Keep the last 20 writes made through this gateway. Rollback checks the file revision first.</p>
  {#each history.checkpoints as item}
    <div class="row">
      <div class="grow">
        <code>{item.path}</code><small>
          {item.actor} · {timestamp(item.at)} · {item.new ? 'Created' : 'Updated'}
        </small>
      </div>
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
    </div>
  {/each}
</section>
