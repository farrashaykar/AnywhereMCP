<script lang="ts">
  import { request, type ConsoleProps, type Entry } from './api'
  import { locale, t } from './i18n'
  import { tick } from 'svelte'
  import ArrowUp from '@lucide/svelte/icons/arrow-up'
  import Terminal from '@lucide/svelte/icons/terminal'
  import Settings from '@lucide/svelte/icons/settings-2'
  type Proposal = { tool: string; args: Record<string, string> }
  type Exchange = {
    question: string
    answer: string
    proposal: Proposal | null
    sources: Entry[]
    warning: string | null
    result?: string
    pending?: string
  }
  let { owner, ai, navigate, refresh }: ConsoleProps = $props()
  let text = $state(''),
    token = $state(''),
    error = $state(''),
    busy = $state(false),
    context = $state(false),
    tools = $state(false)
  let thread = $state<Exchange[]>([])
  let transcript = $state<HTMLDivElement>()
  async function submit() {
    if (busy || !text.trim()) return
    busy = true
    error = ''
    try {
      const history = thread.slice(-6).map(({ question, answer }) => ({ question, answer }))
      const result = await request<Exchange>(owner, 'chat', {
        text,
        history,
        context,
        tools,
        expected_model: ai.settings.chat,
      })
      thread.push({ ...result, question: text })
      text = ''
      await tick()
      if (transcript) transcript.scrollTop = transcript.scrollHeight
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function run(turn: Exchange) {
    if (!token.trim() || busy || !turn.proposal) return
    busy = true
    error = ''
    try {
      const proposal = turn.pending
        ? { tool: 'approval_resume', args: { id: turn.pending } }
        : turn.proposal
      const result = await request<{ status?: string; id?: string }>(owner, 'run_proposal', {
        ...proposal,
        token: token.trim(),
      })
      if (result.status === 'approval_required') turn.pending = result.id
      if (!['pending', 'approval_required'].includes(result.status || '')) turn.proposal = null
      turn.result = JSON.stringify(result, null, 2)
      await refresh()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
      token = ''
    }
  }
</script>

{#if ai.settings.chat}
  <section class="chat">
    <div class="split">
      <div class="grow">
        <h2>{ai.settings.chat.name}</h2>
        <small>{ai.settings.chat.endpoint}</small>
      </div>
      <button
        disabled={busy || !thread.length}
        onclick={() => {
          thread = []
          token = text = error = ''
        }}
      >
        {t($locale, 'chat.clear')}
      </button>
      <button
        class="icon"
        aria-label={t($locale, 'chat.settingsAria')}
        onclick={() => navigate('Models')}
      >
        <Settings size={18} />
      </button>
    </div>
    <div class="transcript" bind:this={transcript}>
      {#each thread as turn}
        <article>
          <strong>{t($locale, 'chat.you')}</strong>
          <p class="bodytext">{turn.question}</p>
          <strong class="model">{ai.settings.chat.name}</strong>
          <p class="bodytext">{turn.answer}</p>
          {#if turn.warning}<small>{turn.warning}</small>{/if}
          {#if turn.sources.length}
            <details>
              <summary
                >{t($locale, 'chat.sharedContext', { count: turn.sources.length })}</summary
              >
              {#each turn.sources as item}
                <p>[{item.id}] {item.text}</p>
              {/each}
            </details>
          {/if}
          {#if turn.proposal}
            <div class="proposal">
              <strong class="inline"><Terminal size={16} />{turn.proposal.tool}</strong>
              <pre>{JSON.stringify(turn.proposal.args, null, 2)}</pre>
              <small>
                {turn.pending ? t($locale, 'chat.pendingHelp') : t($locale, 'chat.argsHelp')}
              </small>
              <div class="actions">
                <input
                  class="grow"
                  type="password"
                  placeholder={t($locale, 'chat.agentToken')}
                  aria-label={t($locale, 'chat.agentToken')}
                  autocomplete="off"
                  bind:value={token}
                />
                <button disabled={busy || !token.trim()} onclick={() => run(turn)}>
                  {t($locale, turn.pending ? 'chat.resume' : 'chat.submit')}
                </button>
              </div>
            </div>
          {/if}
          {#if turn.result}<pre>{turn.result}</pre>{/if}
        </article>
      {:else}
        <div class="opening">
          <h2>{t($locale, 'chat.openingTitle')}</h2>
          <p>{t($locale, 'chat.openingBody')}</p>
        </div>
      {/each}
    </div>
    {#if error}<p role="alert">{error}</p>{/if}
    <form
      onsubmit={(e) => {
        e.preventDefault()
        void submit()
      }}
    >
      <textarea
        readonly={busy}
        aria-label={t($locale, 'chat.messageAria')}
        maxlength="8000"
        placeholder={t($locale, 'chat.placeholder')}
        bind:value={text}
        onkeydown={(e) => {
          if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
            e.preventDefault()
            void submit()
          }
        }}></textarea>
      <div class="split">
        <label class="inline">
          <input type="checkbox" bind:checked={context} /> {t($locale, 'chat.includeMemory')}
        </label>
        <label class="inline"><input type="checkbox" bind:checked={tools} /> {t(
            $locale,
            'chat.suggestTools',
          )}</label>
        <button class="primary" disabled={busy || !text.trim()}>
          {busy ? t($locale, 'chat.waiting') : t($locale, 'chat.send')}<ArrowUp size={15} />
        </button>
      </div>
    </form>
    <small>{t($locale, 'chat.footer')}</small>
  </section>
{:else}
  <section>
    <h2>{t($locale, 'chat.chooseTitle')}</h2>
    <p>{t($locale, 'chat.chooseBody')}</p>
    <button class="primary" onclick={() => navigate('Models')}>{t($locale, 'chat.setup')}</button>
  </section>
{/if}

<style>
  .chat {
    overflow-wrap: anywhere;
  }
  .transcript {
    max-height: 55vh;
    min-height: 230px;
    overflow: auto;
    margin: 20px 0;
    padding-right: 6px;
  }
  .opening {
    max-width: 360px;
    text-align: center;
    margin: 90px auto;
  }
  .opening h2 {
    font-size: 22px;
  }
  .model {
    color: var(--link);
  }
  .bodytext {
    margin: 6px 0 18px;
  }
  form,
  .proposal {
    background: var(--bg);
    border: 1px solid var(--border);
    padding: 12px;
    border-radius: 8px;
    margin: 12px 0;
  }
  textarea {
    border: 0;
    background: transparent;
    min-height: 78px;
    padding: 5px;
  }
  form .split {
    justify-content: flex-start;
    flex-wrap: wrap;
  }
  form button {
    margin-left: auto;
  }
  label {
    font-weight: 500;
  }
</style>
