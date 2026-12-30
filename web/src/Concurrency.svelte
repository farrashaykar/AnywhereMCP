<script lang="ts">
  import { untrack } from 'svelte'
  import type { Snapshot } from './api'
  import { locale, t } from './i18n'
  let {
    snapshot,
    action,
    busy,
  }: {
    snapshot: Snapshot
    busy: boolean
    action: (op: string, args: unknown, success: string) => Promise<unknown>
  } = $props()
  let limits = $state(untrack(() => $state.snapshot(snapshot.concurrency.limits)))
  let shared = $derived(limits.agents > 1)
  let dirty = $derived(JSON.stringify(limits) !== JSON.stringify(snapshot.concurrency.limits))
  function single() {
    limits.agents = 1
    limits.calls = 1
    limits.idle_seconds = 60
  }
  function multiple() {
    limits.agents = 8
    limits.calls = 8
    limits.idle_seconds = 0
  }
</script>

<section>
  <div class="split">
    <h2>{t($locale, 'conc.title')}</h2>
    <div class="mode">
      <button aria-pressed={!shared} onclick={single}>{t($locale, 'conc.oneAgent')}</button>
      <button aria-pressed={shared} onclick={multiple}>{t($locale, 'conc.multipleAgents')}</button>
    </div>
  </div>
  <p>{t($locale, 'conc.intro')}</p>
  <form
    onsubmit={(e) => {
      e.preventDefault()
      void action('limits', limits, t($locale, 'conc.saved'))
    }}
  >
    <div class="fields">
      <label>
        {t($locale, 'conc.activeAgents')}
        <select disabled={!shared} bind:value={limits.agents}>
          {#each [1, 2, 3, 4, 5, 6, 7, 8] as n}<option disabled={shared && n === 1} value={n}>
              {n}
            </option>{/each}
        </select>
        <small>
          {shared
            ? t($locale, 'conc.activeAgentsShared')
            : t($locale, 'conc.activeAgentsSingle')}
        </small>
      </label>
      <label>
        {t($locale, 'conc.parallelCalls')}
        <select bind:value={limits.calls}>
          {#each [1, 2, 3, 4, 5, 6, 7, 8] as n}<option value={n}>{n}</option>{/each}
        </select>
        <small>{t($locale, 'conc.parallelHelp')}</small>
      </label>
      <label>
        {t($locale, 'conc.idleHold')}
        <input type="number" min="0" max="3600" required bind:value={limits.idle_seconds} />
        <small>{t($locale, 'conc.idleHelp')}</small>
      </label>
      <label>
        {t($locale, 'conc.tunnelHosts')}
        <select bind:value={limits.tunnels}>
          {#each [1, 2, 3, 4, 5, 6, 7, 8] as n}<option
              disabled={snapshot.tunnels.length > n}
              value={n}
            >
              {n}
            </option>{/each}
        </select>
        <small>{t($locale, 'conc.tunnelCount', { count: snapshot.tunnels.length })}</small>
      </label>
    </div>
    <div class="split">
      <small>{t($locale, 'conc.note')}</small>
      <button class="primary" disabled={busy || !dirty}>{t($locale, 'conc.save')}</button>
    </div>
  </form>
  {#each snapshot.concurrency.active as slot}
    <div class="row">
      <div class="grow">
        <strong
          >{snapshot.agents.find((a) => a.id === slot.id)?.name ||
            t($locale, 'conc.agent')} #{slot.id}</strong
        >
        <small>
          {slot.running
            ? t($locale, 'conc.running', { count: slot.running })
            : t($locale, 'conc.idle', { count: slot.remaining ?? 0 })}
        </small>
      </div>
      {#if !slot.running}<button
          disabled={busy}
          onclick={() => action('release_slot', { id: slot.id }, t($locale, 'conc.released'))}
        >
          {t($locale, 'conc.releaseSlot')}
        </button>{/if}
    </div>
  {/each}
</section>

<style>
  .mode {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 3px;
    padding: 3px;
    border-radius: 8px;
    background: var(--bg);
  }
  .mode button {
    background: transparent;
    border: 0;
    padding: 7px 10px;
    color: var(--sub);
  }
  .mode button[aria-pressed='true'] {
    background: var(--accent);
    color: var(--on-accent);
    border-color: var(--accent);
  }
  small {
    font-weight: 400;
  }
  .split {
    flex-wrap: wrap;
  }
</style>
