<script lang="ts">
  import type { Snapshot } from './api'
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
      op === 'save' ? 'Token saved. Enable the connector when ready.' : 'Connector updated.',
    )
  }
</script>

{#if Object.keys(snapshot.vault.entries).length}
  <section class="connectors-section">
    <h2>Connectors</h2>
    <p>
      Each connection needs an enabled job, a write-capable token and a matching policy. Replacing a
      credential disables the connection.
    </p>
    <div class="ledger">
      {#each Object.entries(snapshot.vault.entries) as [id, c]}
        <article class={['entry', { approved: c.enabled }]}>
          <div class="entry-head">
            <strong>{id}</strong>
            <span class={['tag', c.enabled ? 'approved' : '']}>
              {c.enabled ? 'Enabled' : 'Disabled'}
            </span>
            <span class="right">
              <button
                disabled={busy ||
                  (!c.enabled &&
                    snapshot.jobs[id].connector?.kind === 'github' &&
                    (!snapshot.vault.unlocked || !c.stored))}
                onclick={() => update(id, c.enabled ? 'disable' : 'enable')}
              >
                {c.enabled ? 'Disable' : 'Enable'}
              </button>
            </span>
          </div>
          <div class="entry-meta">
            {snapshot.jobs[id].connector?.kind} · {snapshot.jobs[id].connector?.repository ||
              snapshot.jobs[id].connector?.view ||
              'Last ten commits in this workspace'}
          </div>
          <p class="entry-summary">
            Read-only reporting view. The credential lives in the local vault; replacing it resets
            access.
          </p>
          {#if snapshot.jobs[id].connector?.kind === 'github'}
            {#if snapshot.vault.unlocked}
              <div class="connector-token">
                <label>
                  {c.stored ? 'Replace GitHub token' : 'GitHub token'}<input
                    type="password"
                    autocomplete="off"
                    bind:value={tokens[id]}
                  />
                </label>
                <button disabled={busy || !tokens[id]} onclick={() => update(id, 'save')}>
                  Save token
                </button>
              </div>
            {:else}<p>Set AMCP_VAULT_KEY and restart to unlock the vault.</p>{/if}
            {#if c.stored}<button
                class="danger small"
                disabled={busy}
                onclick={() =>
                  confirm('Disable the connector and remove this credential?') &&
                  update(id, 'forget')}
              >
                Forget token
              </button>{/if}
          {/if}
        </article>
      {/each}
    </div>
  </section>
{/if}
