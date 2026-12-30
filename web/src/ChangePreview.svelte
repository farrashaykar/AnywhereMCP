<script lang="ts">
  import { request } from './api'
  import { locale, t } from './i18n'
  let { owner, id, path }: { owner: string; id: string; path: string } = $props()
  let comparison = $state<{ original: string | null; proposed: string } | null>(null)
  let error = $state('')
  async function preview() {
    try {
      comparison = await request(owner, 'preview', { id })
      error = ''
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<div class="change-actions">
  <button type="button" title={path} onclick={preview}>{t($locale, 'change.compare')}</button>
</div>
{#if error}<p role="alert">{error}</p>{/if}
{#if comparison}
  <div class="pair">
    <div>
      <small>{t($locale, 'change.current')}</small>
      <pre>{comparison.original ?? t($locale, 'change.newFile')}</pre>
    </div>
    <div>
      <small>{t($locale, 'change.proposed')}</small>
      <pre>{comparison.proposed}</pre>
    </div>
  </div>
{/if}

<style>
  .change-actions {
    margin: 10px 0 4px;
  }
  .pair {
    margin-top: 10px;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
  }
  .pair > * {
    min-width: 0;
  }
  pre {
    max-height: 420px;
    margin-top: 3px;
  }
  @media (max-width: 700px) {
    .pair {
      grid-template-columns: 1fr;
    }
  }
</style>
