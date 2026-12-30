<script lang="ts">
  import { untrack } from 'svelte'
  import {
    request,
    timestamp,
    type Entry,
    type Mode,
    type ConsoleProps,
    type Snapshot,
  } from './api'
  import Trash2 from '@lucide/svelte/icons/trash-2'
  import Search from '@lucide/svelte/icons/search'
  import Download from '@lucide/svelte/icons/download'
  import Plus from '@lucide/svelte/icons/plus'
  let { owner, ai, refresh, navigate, recent }: ConsoleProps & { recent: Snapshot['memory'] } =
    $props()
  let query = $state(''),
    note = $state(''),
    kind = $state('note'),
    mode = $state<Mode>(untrack(() => ai.settings.mode))
  let busy = $state(false),
    editing = $state(false),
    info = $state(''),
    error = $state('')
  let results = $state<Entry[] | null>(null)
  let rows = $derived<Entry[]>(results ?? recent.map((r) => ({ ...r, text: r.body })))
  async function run(op: string, id?: number) {
    if (busy) return
    error = info = ''
    busy = true
    try {
      if (op === 'export_memory') {
        if (!confirm('Download all shared memory as unencrypted JSON?')) return
        let items: Entry[] = []
        while (true) {
          const batch = await request<{ items: Entry[] }>(owner, op, {
            after: items.at(-1)?.id || 0,
          })
          items.push(...batch.items)
          if (batch.items.length < 250) break
        }
        const anchor = document.createElement('a')
        anchor.href = URL.createObjectURL(
          new Blob([JSON.stringify(items, null, 2)], { type: 'application/json' }),
        )
        anchor.download = 'anywheremcp-memory.json'
        anchor.click()
        setTimeout(() => URL.revokeObjectURL(anchor.href), 1000)
      } else if (op === 'search') {
        results = []
        const response = await request<{ items: Entry[]; mode: string; warning?: string }>(
          owner,
          op,
          { query, mode },
        )
        results = response.items
        info = response.warning || response.mode + ' · ' + results.length + ' results'
      } else {
        if (id && !confirm('Delete entry #' + id + ' and its embedding?')) return
        await request(owner, op, id ? { id } : { kind, body: note })
        if (!id) {
          note = ''
          editing = false
        }
        results = null
        query = ''
        info = id ? 'Entry deleted.' : 'Entry saved.'
      }
      await refresh()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

<section class="memory-section">
  <div class="section-head">
    <h2>Shared entries <span class="count">{ai.total}</span></h2>
    <div class="inline">
      <button disabled={busy || !ai.total} onclick={() => run('export_memory')}>
        <Download size={15} />Export
      </button>
      <button class="primary" onclick={() => (editing = !editing)}>
        <Plus size={16} />New entry
      </button>
    </div>
  </div>
  {#if editing}
    <form
      class="compose"
      onsubmit={(e) => {
        e.preventDefault()
        void run('note')
      }}
    >
      <textarea
        aria-label="New note"
        required
        maxlength="4096"
        bind:value={note}
        placeholder="What should the next agent know?"
      ></textarea>
      <small>Agents with memory access can read these entries. Leave out secrets.</small>
      <div class="actions">
        <select aria-label="Entry type" bind:value={kind}>
          <option value="note">Note</option>
          <option value="handoff">Handoff for the next assistant</option>
        </select>
        <button type="button" onclick={() => (editing = false)}>Cancel</button>
        <button disabled={busy || !note.trim()} class="primary">Save {kind}</button>
      </div>
    </form>
  {/if}
  <form
    class="search"
    onsubmit={(e) => {
      e.preventDefault()
      void run('search')
    }}
  >
    <input
      type="search"
      aria-label="Search all memory"
      placeholder="Search notes and handoffs"
      maxlength="128"
      bind:value={query}
      oninput={() => {
        results = null
        info = ''
      }}
    />
    <select aria-label="Search mode" bind:value={mode}>
      <option value="keyword">Keyword</option>
      <option value="semantic" disabled={!ai.settings.embedding}>Semantic</option>
      <option value="hybrid" disabled={!ai.settings.embedding}>Hybrid</option>
    </select>
    <button disabled={busy || !query.trim()}>
      <Search size={15} />{busy ? 'Working…' : 'Search'}
    </button>
  </form>
  <div class="search-meta">
    <small role="status">{info || 'Showing the latest 50 entries'}</small>
    <button class="link" onclick={() => navigate('Models')}>
      {ai.settings.embedding?.name || 'Set up embeddings'} →
    </button>
  </div>
  <small class="mode-help">
    Keyword finds exact words without a model. Semantic finds related meaning and needs an embedding
    model. Hybrid combines both.
  </small>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if rows.length}
    <div class="ledger">
      {#each rows as m (m.id)}
        <article class="entry">
          <div class="entry-head">
            <span class="tag">{m.kind}</span>
            <span class="right">
              <span class="mono when">{timestamp(m.created)}</span>
              <button
                class="icon danger"
                aria-label={'Delete entry ' + m.id}
                disabled={busy}
                onclick={() => run('forget', m.id)}
              >
                <Trash2 size={16} />
              </button>
            </span>
          </div>
          <div class="entry-meta">
            {m.author}{m.score != null ? ' · similarity ' + m.score.toFixed(2) : ''}
          </div>
          <p class="entry-summary bodytext">{m.text}</p>
        </article>
      {/each}
    </div>
  {:else}
    {#if !busy && !error}
      <div class="ledger">
        <div class="entry entry-empty">
          <div class="entry-summary">
            {results
              ? 'No matches. Try a shorter phrase or change search mode.'
              : 'Save a note here or ask a connected agent to create a handoff.'}
          </div>
        </div>
      </div>
    {/if}
  {/if}
</section>

<style>
  .memory-section {
    padding: 0;
    border: 0;
    background: transparent;
    box-shadow: none;
  }
  .search {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 8px;
    margin: 4px 0 8px;
  }
  .search-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
  }
  .search-meta small {
    color: var(--sub);
  }
  .mode-help {
    display: block;
    margin: -4px 0 12px;
    color: var(--faint);
    font-size: 11.5px;
  }
  .compose {
    margin: 0 0 14px;
    padding: 14px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--surface);
  }
  .compose textarea {
    display: block;
  }
  .compose small {
    margin: 8px 0;
  }
  .entry-head .when {
    font-family: var(--mono);
    font-size: 11.5px;
    color: var(--faint);
  }
  .bodytext {
    margin: 8px 0 0;
    color: var(--text);
    font-size: 12.5px;
    line-height: 1.55;
    white-space: pre-wrap;
  }
  .count {
    margin-left: 2px;
  }
  @media (max-width: 580px) {
    .search {
      grid-template-columns: 1fr 1fr;
    }
    .search input {
      grid-column: span 2;
    }
  }
</style>
