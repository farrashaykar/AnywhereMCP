<script lang="ts">
  import { untrack } from 'svelte'
  import type { Snapshot } from './api'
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
    <h2>Concurrent access</h2>
    <div class="mode">
      <button aria-pressed={!shared} onclick={single}>One agent</button>
      <button aria-pressed={shared} onclick={multiple}>Multiple agents</button>
    </div>
  </div>
  <p>
    One token identifies one agent across all tunnel URLs, local MCP clients and chat actions. Give
    each agent a separate token.
  </p>
  <form
    onsubmit={(e) => {
      e.preventDefault()
      void action('limits', limits, 'Access limits saved.')
    }}
  >
    <div class="fields">
      <label>
        Active agents
        <select disabled={!shared} bind:value={limits.agents}>
          {#each [1, 2, 3, 4, 5, 6, 7, 8] as n}<option disabled={shared && n === 1} value={n}>
              {n}
            </option>{/each}
        </select>
        <small>
          {shared
            ? 'Maximum distinct tokens using tools together.'
            : 'Only one token can use tools at a time.'}
        </small>
      </label>
      <label>
        Parallel tool calls
        <select bind:value={limits.calls}>
          {#each [1, 2, 3, 4, 5, 6, 7, 8] as n}<option value={n}>{n}</option>{/each}
        </select>
        <small>Combined limit, including calls from the same token.</small>
      </label>
      <label>
        Idle hold in seconds
        <input type="number" min="0" max="3600" required bind:value={limits.idle_seconds} />
        <small>Reserve the slot after a call. Use 0 to release immediately.</small>
      </label>
      <label>
        Tunnel hostnames
        <select bind:value={limits.tunnels}>
          {#each [1, 2, 3, 4, 5, 6, 7, 8] as n}<option
              disabled={snapshot.tunnels.length > n}
              value={n}
            >
              {n}
            </option>{/each}
        </select>
        <small>{snapshot.tunnels.length} registered. Manage URLs under Connections.</small>
      </label>
    </div>
    <div class="split">
      <small>Changing limits releases idle slots. Token lifetimes stay unchanged.</small>
      <button class="primary" disabled={busy || !dirty}>Save limits</button>
    </div>
  </form>
  {#each snapshot.concurrency.active as slot}
    <div class="row">
      <div class="grow">
        <strong>{snapshot.agents.find((a) => a.id === slot.id)?.name || 'Agent'} #{slot.id}</strong>
        <small>
          {slot.running ? slot.running + ' running' : 'Idle · ' + slot.remaining + 's remaining'}
        </small>
      </div>
      {#if !slot.running}<button
          disabled={busy}
          onclick={() =>
            action('release_slot', { id: slot.id }, 'Idle slot released. Token remains valid.')}
        >
          Release slot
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
