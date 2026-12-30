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
  import { locale, t } from './i18n'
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
  function modeLabel(value: string) {
    if (value === 'keyword') return t($locale, 'mem.modeKeyword')
    if (value === 'semantic') return t($locale, 'mem.modeSemantic')
    if (value === 'hybrid') return t($locale, 'mem.modeHybrid')
    return value
  }
  function kindLabel(value: string) {
    return value === 'handoff' ? t($locale, 'mem.kindHandoff') : t($locale, 'mem.kindNote')
  }
  async function run(op: string, id?: number) {
    if (busy) return
    error = info = ''
    busy = true
    try {
      if (op === 'export_memory') {
        if (!confirm(t($locale, 'mem.exportConfirm'))) return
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
        info =
          response.warning ||
          t($locale, 'mem.results', { mode: modeLabel(response.mode), count: results.length })
      } else {
        if (id && !confirm(t($locale, 'mem.deleteConfirm', { id }))) return
        await request(owner, op, id ? { id } : { kind, body: note })
        if (!id) {
          note = ''
          editing = false
        }
        results = null
        query = ''
        info = t($locale, id ? 'mem.deleted' : 'mem.saved')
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
    <h2>{t($locale, 'mem.title')} <span class="count">{ai.total}</span></h2>
    <div class="inline">
      <button disabled={busy || !ai.total} onclick={() => run('export_memory')}>
        <Download size={15} />{t($locale, 'mem.export')}
      </button>
      <button class="primary" onclick={() => (editing = !editing)}>
        <Plus size={16} />{t($locale, 'mem.new')}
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
        aria-label={t($locale, 'mem.newNoteAria')}
        required
        maxlength="4096"
        bind:value={note}
        placeholder={t($locale, 'mem.placeholder')}
      ></textarea>
      <small>{t($locale, 'mem.composeHelp')}</small>
      <div class="actions">
        <select aria-label={t($locale, 'mem.entryType')} bind:value={kind}>
          <option value="note">{t($locale, 'mem.note')}</option>
          <option value="handoff">{t($locale, 'mem.handoffOption')}</option>
        </select>
        <button type="button" onclick={() => (editing = false)}>
          {t($locale, 'action.cancel')}
        </button>
        <button disabled={busy || !note.trim()} class="primary">
          {t($locale, 'mem.saveNote', { kind: kindLabel(kind) })}
        </button>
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
      aria-label={t($locale, 'mem.searchAria')}
      placeholder={t($locale, 'mem.searchPlaceholder')}
      maxlength="128"
      bind:value={query}
      oninput={() => {
        results = null
        info = ''
      }}
    />
    <select aria-label={t($locale, 'mem.modeKeyword')} bind:value={mode}>
      <option value="keyword">{t($locale, 'mem.modeKeyword')}</option>
      <option value="semantic" disabled={!ai.settings.embedding}
        >{t($locale, 'mem.modeSemantic')}</option
      >
      <option value="hybrid" disabled={!ai.settings.embedding}
        >{t($locale, 'mem.modeHybrid')}</option
      >
    </select>
    <button disabled={busy || !query.trim()}>
      <Search size={15} />{busy ? t($locale, 'mem.working') : t($locale, 'mem.search')}
    </button>
  </form>
  <div class="search-meta">
    <small role="status">{info || t($locale, 'mem.latest')}</small>
    <button class="link" onclick={() => navigate('Models')}>
      {ai.settings.embedding?.name || t($locale, 'mem.setupEmbeddings')} →
    </button>
  </div>
  <small class="mode-help">{t($locale, 'mem.modeHelp')}</small>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if rows.length}
    <div class="ledger">
      {#each rows as m (m.id)}
        <article class="entry">
          <div class="entry-head">
            <span class="tag">{kindLabel(m.kind)}</span>
            <span class="right">
              <span class="mono when">{timestamp(m.created)}</span>
              <button
                class="icon danger"
                aria-label={t($locale, 'mem.deleteAria', { id: m.id })}
                disabled={busy}
                onclick={() => run('forget', m.id)}
              >
                <Trash2 size={16} />
              </button>
            </span>
          </div>
          <div class="entry-meta">
            {m.author}{m.score != null
              ? ' · ' + t($locale, 'mem.similarity', { score: m.score.toFixed(2) })
              : ''}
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
            {results ? t($locale, 'mem.noMatches') : t($locale, 'mem.empty')}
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
