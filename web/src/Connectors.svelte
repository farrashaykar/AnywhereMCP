<script lang="ts">
  import type { Snapshot } from './api'
  let {
    snapshot,
    action,
    busy,
  }: {
    snapshot: Snapshot
    action: (op: string, args: unknown, success: string) => Promise<void>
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
  <section>
    <h2>Connectors</h2>
    <p>
      Each connection needs an enabled job, a write-capable token and a matching policy. Replacing a
      credential disables the connection.
    </p>
    {#each Object.entries(snapshot.vault.entries) as [id, c]}
      <article>
        <strong>{id}</strong>
        <small>{snapshot.jobs[id].connector?.kind} · {c.enabled ? 'Enabled' : 'Disabled'}</small>
        <p>
          {snapshot.jobs[id].connector?.repository ||
            snapshot.jobs[id].connector?.view ||
            'Last ten commits in this workspace'}
        </p>
        {#if snapshot.jobs[id].connector?.kind === 'github'}
          {#if snapshot.vault.unlocked}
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
          {:else}<p>Set AMCP_VAULT_KEY and restart to unlock the vault.</p>{/if}
          {#if c.stored}<button
              disabled={busy}
              onclick={() =>
                confirm('Disable the connector and remove this credential?') &&
                update(id, 'forget')}
            >
              Forget token
            </button>{/if}
        {/if}
        <button
          disabled={busy ||
            (!c.enabled &&
              snapshot.jobs[id].connector?.kind === 'github' &&
              (!snapshot.vault.unlocked || !c.stored))}
          onclick={() => update(id, c.enabled ? 'disable' : 'enable')}
        >
          {c.enabled ? 'Disable' : 'Enable'}
          {id}
        </button>
      </article>
    {/each}
  </section>
{/if}
