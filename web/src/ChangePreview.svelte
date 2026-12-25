<script lang="ts">
  import { request } from './api'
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

<div class="split"><code>{path}</code><button onclick={preview}>Compare versions</button></div>
{#if error}<p role="alert">{error}</p>{/if}
{#if comparison}
  <div class="pair">
    <div>
      <small>Current file</small>
      <pre>{comparison.original ?? 'New file'}</pre>
    </div>
    <div>
      <small>Proposed write</small>
      <pre>{comparison.proposed}</pre>
    </div>
  </div>
{/if}

<style>
  .split {
    margin: 10px 0;
    flex-wrap: wrap;
  }
  .pair {
    margin-top: 10px;
  }
  pre {
    max-height: 420px;
    margin-top: 3px;
  }
</style>
