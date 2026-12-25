<script lang="ts">
  import { onMount } from 'svelte'
  import { request } from './api'
  let { owner, program }: { owner: string; program: string } = $props()
  type Session = { active: boolean; shared?: boolean; session?: string }
  let sessionInfo = $state<Session>({ active: false }),
    image = $state(''),
    error = $state(''),
    busy = $state(false)
  let live: HTMLButtonElement
  let generation = 0
  async function control(action: string, extra: Record<string, string> = {}) {
    if (busy) return
    busy = true
    error = ''
    generation++
    try {
      const result = await request<Session>(owner, 'desktop', {
        session: sessionInfo.session,
        action,
        ...extra,
      })
      if (result.active !== undefined) {
        sessionInfo = result
        if (!sessionInfo.active) image = ''
      }
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  onMount(() => {
    let watching = false,
      loading = false
    const observer = new IntersectionObserver(([entry]) => (watching = entry.isIntersecting))
    observer.observe(live)
    void control('status')
    const timer = setInterval(async () => {
      if (!sessionInfo.active || document.hidden || !watching || busy || loading) return
      const id = generation
      loading = true
      try {
        const v = await request<{ png: string }>(owner, 'desktop', {
          action: 'capture',
          session: sessionInfo.session,
        })
        if (id === generation) image = 'data:image/png;base64,' + v.png
      } catch {
        if (id === generation) {
          image = ''
          await control('status')
          error = 'The session changed or closed. Check access before sharing again.'
        }
      } finally {
        loading = false
      }
    }, 1000)
    return () => {
      clearInterval(timer)
      observer.disconnect()
      generation++
    }
  })
  function click(e: MouseEvent) {
    const r = live.getBoundingClientRect()
    void control('click', {
      x: String(Math.floor(((e.clientX - r.left) * 960) / r.width)),
      y: String(Math.floor(((e.clientY - r.top) * 600) / r.height)),
    })
  }
</script>

<section>
  <h2>Virtual desktop</h2>
  <p>{program} · 960 × 600</p>
  <p>
    Starts under your account on a separate Linux display. Keep this preview visible while sharing.
    After five seconds without a preview, agents lose control.
  </p>
  {#if sessionInfo.active}
    <small>
      {sessionInfo.shared ? 'Agent access enabled' : 'Owner control'} · Session {sessionInfo.session}
    </small>
    <button
      disabled={busy || !image}
      onclick={() => control(sessionInfo.shared ? 'take_over' : 'share')}
    >
      {sessionInfo.shared ? 'Take over' : 'Share with agents'}
    </button>
    <button disabled={busy} onclick={() => control('stop')}>Stop desktop</button>
  {:else}
    <button disabled={busy} onclick={() => control('start')}>Start desktop</button>
  {/if}
  <button
    class="screen"
    bind:this={live}
    disabled={!image || sessionInfo.shared || busy}
    onclick={click}
    aria-label="Virtual desktop preview"
  >
    {#if image}<img alt="Live application screen" src={image} />{/if}
  </button>
  {#if image}
    {#if !sessionInfo.shared}
      {#each ['Tab', 'Return', 'Escape', 'Up', 'Down', 'Left', 'Right', 'space'] as key}
        <button disabled={busy} onclick={() => control('key', { key })}>{key}</button>
      {/each}
    {/if}
    <a download="desktop.png" href={image}>Save PNG</a>
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
</section>

<style>
  .screen,
  .screen:disabled {
    display: block;
    width: 100%;
    min-height: 2px;
    border: 0;
    padding: 0;
    opacity: 1;
    overflow: hidden;
    margin: 12px 0;
    background: transparent;
  }
  img {
    display: block;
    width: 100%;
  }
  a {
    color: inherit;
    display: inline-block;
    margin: 12px;
  }
</style>
