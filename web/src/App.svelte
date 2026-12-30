<script lang="ts">
  function preventDefault(fn: () => unknown) {
    return (e: SubmitEvent) => {
      e.preventDefault()
      fn()
    }
  }

  import Desktop from './Desktop.svelte'
  import Connectors from './Connectors.svelte'
  import ChannelSettings from './ChannelSettings.svelte'
  import HelpGuide from './HelpGuide.svelte'
  import { onMount } from 'svelte'
  import Octagon from '@lucide/svelte/icons/octagon-x'
  import Activity from '@lucide/svelte/icons/activity'
  import Boxes from '@lucide/svelte/icons/boxes'
  import Check from '@lucide/svelte/icons/check'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import CircleHelp from '@lucide/svelte/icons/circle-help'
  import Copy from '@lucide/svelte/icons/copy'
  import Database from '@lucide/svelte/icons/database'
  import ListChecks from '@lucide/svelte/icons/list-checks'
  import GatewayArt from './GatewayArt.svelte'
  import History from './History.svelte'
  import ChangePreview from './ChangePreview.svelte'
  import Workflows from './Workflows.svelte'
  import Concurrency from './Concurrency.svelte'
  import Tunnel from './Tunnel.svelte'
  import BuiltinTunnel from './BuiltinTunnel.svelte'
  import Models from './Models.svelte'
  import Chat from './Chat.svelte'
  import Memory from './Memory.svelte'
  import Cpu from '@lucide/svelte/icons/cpu'
  import LayoutDashboard from '@lucide/svelte/icons/layout-dashboard'
  import LogOut from '@lucide/svelte/icons/log-out'
  import MessageSquare from '@lucide/svelte/icons/message-square'
  import Monitor from '@lucide/svelte/icons/monitor'
  import Moon from '@lucide/svelte/icons/moon'
  import Pause from '@lucide/svelte/icons/pause'
  import Play from '@lucide/svelte/icons/play'
  import Plus from '@lucide/svelte/icons/plus'
  import RefreshCw from '@lucide/svelte/icons/refresh-cw'
  import ShieldCheck from '@lucide/svelte/icons/shield-check'
  import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal'
  import Settings2 from '@lucide/svelte/icons/settings-2'
  import Sun from '@lucide/svelte/icons/sun'
  import X from '@lucide/svelte/icons/x'
  import Terminal from '@lucide/svelte/icons/terminal'
  import {
    approvalPath,
    approvalSummary,
    channelLabel,
    desktopStatus,
    isDesktop,
    request,
    runOutcomeLabel,
    runOutcomeTone,
    timestamp,
    toolDescription,
    toolLabel,
    type Snapshot,
    type Policy,
  } from './api'
  const pages = [
    { label: 'Overview', icon: LayoutDashboard },
    { label: 'Connections', icon: Monitor },
    { label: 'Approvals', icon: ShieldCheck },
    { label: 'Policies', icon: SlidersHorizontal },
    { label: 'Memory', icon: Database },
    { label: 'Models', icon: Cpu },
    { label: 'Chat', icon: MessageSquare },
    { label: 'Workflows', icon: Boxes },
    { label: 'Activity', icon: Activity },
  ]
  const pageDescriptions: Record<string, string> = {
    Connections:
      'Each connection is one AI client with its own token. Add a connection, copy its address and token into the client, and revoke it when done.',
    Approvals: 'Requests that need your decision. Check the evidence, then approve once or reject.',
    Policies:
      'Defaults for new connections, tool permissions, and concurrent access. Existing token lifetimes stay unchanged.',
    Settings:
      'Desktop app, appearance, connectors and virtual desktop. The gateway itself stays owned by the CLI and this host.',
    Memory:
      'Notes and handoffs shared between sessions and agents. Never store secrets; agents only see entries when their token and tool rule allow it.',
    Models:
      'Choose models for chat and semantic memory, or open the model guide to compare device requirements. Credentials and model servers stay on this host.',
    Chat: 'Ask the local model about this workspace. Suggested tools run through your agent token and its policy.',
    Workflows:
      'Run registered jobs in sequence. Each step requires Allow. A failed step stops the run and its schedule.',
    Activity: 'Up to 100 recent tool runs and events. Export contains no arguments or results.',
  }
  const ruleLevels = ['allow', 'ask', 'deny'] as const
  type ThemePref = 'system' | 'light' | 'dark'
  const themeOptions: { id: ThemePref; label: string }[] = [
    { id: 'light', label: 'Light' },
    { id: 'dark', label: 'Dark' },
    { id: 'system', label: 'System' },
  ]
  const storedAppearance = localStorage.getItem('appearance')
  let key = $state(''),
    page = $state('Overview'),
    message = $state(''),
    error = $state(''),
    busy = $state(false),
    offline = $state(false),
    desktop = $state(false),
    desktopHome = $state(''),
    ownerPort = $state<number | null>(null),
    approvalTab = $state<'queue' | 'channels'>('queue'),
    policyTab = $state<'rules' | 'concurrency'>('rules'),
    lastSync = $state(0),
    appearance = $state<ThemePref>(
      storedAppearance === 'dark' || storedAppearance === 'light' ? storedAppearance : 'system',
    ),
    systemDark = $state(matchMedia('(prefers-color-scheme: dark)').matches)
  let snapshot: Snapshot | undefined = $state(),
    draft = $state<Policy>({
      rules: {},
      lease_minutes: 60,
      approval_minutes: 5,
      readonly: true,
      paused: false,
      no_lease: false,
    }),
    base = $state('')
  let dark = $derived(appearance === 'dark' || (appearance === 'system' && systemDark))
  let issuing = $state(false),
    helpOpen = $state(false),
    name = $state(''),
    readonly = $state(true),
    unlimited = $state(false),
    duration = $state(60),
    issued = $state(''),
    revealTest = $state<{ ok: boolean; message: string } | null>(null)
  let limited = $state(false),
    grants = $state<string[]>([]),
    jobs = $state<string[]>([])
  let revision = 0
  let pending = $derived(snapshot?.approvals.filter((x) => x.state === 'pending').length || 0)
  let changed = $derived(!!base && JSON.stringify(draft) !== base)
  let pendingApprovals = $derived(
    snapshot ? snapshot.approvals.filter((a) => a.state === 'pending') : [],
  )
  let firstApproval = $derived(pendingApprovals[0])
  let runningCalls = $derived(
    snapshot ? snapshot.concurrency.active.reduce((total, a) => total + a.running, 0) : 0,
  )
  let recentRuns = $derived(snapshot ? snapshot.history.runs.slice(0, 3) : [])
  const ownerApi =
    typeof location !== 'undefined' &&
    /^https?:$/.test(location.protocol) &&
    /^(127\.0\.0\.1|localhost)(:\d+)?$/.test(location.host)
      ? location.host
      : 'Loopback only'
  function minutesLeft(t: number) {
    return `${Math.max(0, Math.ceil((t * 1000 - Date.now()) / 60000))} min left`
  }
  function endpointHost(url: string) {
    try {
      return new URL(url).host
    } catch {
      return url
    }
  }
  function ruleLabel(rule: string) {
    return rule === 'allow' ? 'Allow' : rule === 'ask' ? 'Ask' : rule === 'deny' ? 'Deny' : rule
  }
  function ruleClass(rule: string) {
    return rule === 'allow' ? 'approved' : rule === 'ask' ? 'pending' : 'denied'
  }
  function setAppearance(next: ThemePref) {
    appearance = next
    localStorage.setItem('appearance', next)
  }
  function closeDrawer() {
    if (helpOpen) {
      helpOpen = false
      return
    }
    if (issuing) issuing = false
    else if (issued) {
      issued = ''
      revealTest = null
    }
  }
  async function testConnection() {
    if (!issued || busy) return
    busy = true
    error = ''
    revealTest = null
    try {
      const result = await request<{ ok: boolean; message: string }>(key, 'connection_test', {
        token: issued,
      })
      revealTest = { ok: result.ok, message: result.message }
    } catch (e) {
      revealTest = { ok: false, message: (e as Error).message }
    } finally {
      busy = false
    }
  }
  function openHelp() {
    issuing = false
    issued = ''
    helpOpen = true
  }
  let ownerLabel = $derived(ownerPort ? '127.0.0.1:' + ownerPort : ownerApi)
  let formEl = $state<HTMLFormElement>()
  $effect(() => {
    document.documentElement.dataset.mode = dark ? 'dark' : 'light'
  })
  $effect(() => {
    if (issuing && formEl) {
      formEl.querySelector<HTMLElement>('input, select, textarea, button')?.focus()
    }
  })
  function resetPolicy() {
    if (snapshot) {
      draft = $state.snapshot(snapshot.policy)
      base = JSON.stringify(draft)
    }
  }
  function navigate(next: string) {
    if (page === 'Policies' && changed && !confirm('Discard unsaved policy changes?')) return
    if (helpOpen) {
      helpOpen = false
    } else if (issuing || issued) {
      issuing = false
      issued = ''
      revealTest = null
    }
    page = next
    if (next === 'Approvals') approvalTab = 'queue'
    if (next === 'Policies') policyTab = 'rules'
    error = message = ''
    resetPolicy()
    window.scrollTo(0, 0)
  }
  async function refresh() {
    const seq = ++revision
    try {
      const state = await request<Snapshot>(key, 'state')
      if (seq !== revision) return
      if (state.locked) {
        issued = ''
        issuing = false
      }
      snapshot = state
      offline = false
      lastSync = Date.now()
      if (!changed) resetPolicy()
    } catch (e) {
      if (seq !== revision) return
      offline = true
      error = (e as Error).message
    }
  }
  async function desktopSignIn() {
    error = ''
    const status = await desktopStatus()
    desktop = true
    desktopHome = status.home || ''
    ownerPort = status.admin_port ?? null
    if (status.ready) {
      key = 'desktop'
      await refresh()
    } else {
      error = status.error || 'The owner console could not read the state directory.'
    }
  }
  onMount(() => {
    const media = matchMedia('(prefers-color-scheme: dark)')
    const systemChange = (event: MediaQueryListEvent) => {
      systemDark = event.matches
    }
    media.addEventListener('change', systemChange)
    const timer = setInterval(() => {
      if (snapshot && !busy && !document.hidden) void refresh()
    }, 4000)
    if (isDesktop()) void desktopSignIn()
    return () => {
      clearInterval(timer)
      media.removeEventListener('change', systemChange)
    }
  })
  function newConnection() {
    if (!snapshot) return
    helpOpen = false
    revealTest = null
    navigate('Connections')
    const p = snapshot.policy
    name = ''
    limited = false
    grants = []
    jobs = []
    readonly = p.readonly
    unlimited = p.no_lease
    duration = p.lease_minutes
    issuing = true
  }
  async function action(op: string, args: unknown, success: string): Promise<boolean> {
    if (busy) return false
    busy = true
    error = message = ''
    try {
      const result = await request<{ token?: string }>(key, op, args)
      if (op === 'issue') {
        issued = result.token || ''
        revealTest = null
        issuing = false
      }
      if (op === 'policy') base = JSON.stringify(draft)
      message = success
      await refresh()
      return true
    } catch (e) {
      error = (e as Error).message
      return false
    } finally {
      busy = false
    }
  }
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text)
      message = 'Copied to clipboard.'
    } catch {
      error = 'Copy the text manually. Clipboard access is disabled.'
    }
  }
  let stopping = $state(false)
  async function emergency() {
    if (
      stopping ||
      !confirm(
        'Lock this gateway and revoke every agent token? This also cancels managed jobs, closes the desktop, clears approvals and disables schedules, channels and native connectors. Completed changes cannot be undone.',
      )
    )
      return
    stopping = true
    try {
      await request(key, 'kill_switch')
      issued = message = error = ''
      issuing = false
      page = 'Overview'
      await refresh()
      resetPolicy()
    } catch (e) {
      error = (e as Error).message
    } finally {
      stopping = false
    }
  }
  function pause() {
    if (!snapshot) return
    const p = snapshot.policy
    if (
      !p.paused &&
      !confirm('Block new tool calls and clear open approvals? Jobs already running can finish.')
    )
      return
    void action(
      'policy',
      { ...p, paused: !p.paused },
      p.paused ? 'Access resumed.' : 'Access paused.',
    )
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === 'Escape' && (issuing || issued || helpOpen)) closeDrawer()
  }}
/>

{#snippet brand()}
  <div class="brand">
    <svg width="32" height="32" viewBox="0 0 512 512" aria-hidden="true">
      <rect width="512" height="512" rx="118" fill="#071322" />
      <rect x="10" y="10" width="492" height="492" rx="108" fill="none" stroke="#1b3656" stroke-width="3" />
      <path
        d="M132 380 V252 C132 174 186 124 256 124 C326 124 380 174 380 252 V380"
        fill="none"
        stroke="#4f8cff"
        stroke-width="38"
        stroke-linecap="round"
      />
      <path
        d="M190 380 V270 C190 220 218 190 256 190 C294 190 322 220 322 270 V380"
        fill="none"
        stroke="#eaf4ff"
        stroke-width="30"
        stroke-linecap="round"
      />
      <circle cx="256" cy="326" r="22" fill="#b8ff4d" />
    </svg>AnywhereMCP
  </div>
{/snippet}

{#if !snapshot}
  <main class="signin">
    <div class="panel login">
      {@render brand()}
      <div class="login-art"><GatewayArt /></div>
      <h1>Unlock your workspace</h1>
      <p>
        The owner key unlocks this console on this computer. It is separate from the connection
        tokens you give AI clients, so never paste it into a client.
      </p>
      <p>
        Run <code>anywheremcp admin-key</code> on the gateway host, or open the
        <code>admin.key</code> file in the private state directory (default
        <code>~/.anywheremcp</code>) created by <code>init</code> and copy its single line.
      </p>
      {#if desktop}
        <div class="endpoint"><Terminal size={16} /><code>{desktopHome ? desktopHome + '/admin.key' : '~/.anywheremcp/admin.key'}</code></div>
        {#if error}<p role="alert">{error}</p>{/if}
        <button class="primary" type="button" onclick={() => void desktopSignIn()}>
          Retry <ChevronRight size={17} />
        </button>
        <small>Desktop sign-in reads admin.key privately. The key never enters this window.</small>
      {:else}
        <div class="endpoint"><Terminal size={16} /><code>anywheremcp admin-key</code></div>
        <form
          onsubmit={preventDefault(() => {
            error = ''
            void refresh()
          })}
        >
          <label>
            Owner key<input
              required
              type="password"
              autocomplete="off"
              bind:value={key}
              placeholder="Paste the 64-character key"
            />
          </label>
          {#if error}<p role="alert">{error}</p>{/if}
          <button class="primary" type="submit">Open dashboard <ChevronRight size={17} /></button>
        </form>
        <small>Local sign-in · The key stays in this tab until you reload.</small>
      {/if}
    </div>
  </main>
{:else}
  <div class="shell">
    <aside>
      {@render brand()}
      <div class="instance">
        <div class="workspace-name">
          <span class={['dot', { muted: offline || snapshot.policy.paused }]}></span>
          <strong>{snapshot.workspace}</strong>
        </div>
        <small>
          {offline
            ? 'Offline'
            : snapshot.locked
              ? 'Emergency lock'
              : snapshot.policy.paused
                ? 'Access paused'
                : 'Gateway running · local only'}
        </small>
      </div>
      <nav>
        {#each pages as item, index}
          {#if [0, 4, 7].includes(index)}
            <span class="group">
              {index === 0 ? 'Gateway' : index === 4 ? 'Workspace' : 'Automate'}
            </span>
          {/if}
          <button
            aria-label={item.label}
            aria-current={page === item.label ? 'page' : undefined}
            class={{ active: page === item.label }}
            onclick={() => navigate(item.label)}
          >
            <item.icon size={17} />{item.label}
            {#if item.label === 'Approvals' && pending}<b>{pending}</b>{/if}
          </button>
        {/each}
      </nav>
      <footer>
        <div class="footer-links">
          <button
            class={['footer-settings', { active: page === 'Settings' }]}
            aria-label="Settings"
            aria-current={page === 'Settings' ? 'page' : undefined}
            onclick={() => navigate('Settings')}
          >
            <Settings2 size={15} />Settings
          </button>
          <button class="footer-settings" aria-label="Help & guide" onclick={openHelp}>
            <CircleHelp size={15} />Help & guide
          </button>
        </div>
        <div class="footer-meta">
          <span>v{snapshot.version}</span>
          <span>Owner API {ownerLabel}</span>
          <span>MCP {endpointHost(snapshot.local_endpoint)}</span>
        </div>
      </footer>
    </aside>
    <div class="body">
      <header>
        <div class="crumb">
          <Boxes size={18} /><strong>{snapshot.workspace}</strong><ChevronRight size={14} />{page}
        </div>
        <span class={['sync', { offline }]}>
          <span class={['dot', { muted: offline }]}></span>{offline
            ? 'Offline'
            : lastSync
              ? 'Synced just now'
              : 'Connecting'}
        </span>
        <button class="icon" aria-label="Refresh" onclick={refresh}><RefreshCw size={16} /></button>
        <button
          class="icon"
          aria-label="Toggle theme"
          onclick={() => setAppearance(dark ? 'light' : 'dark')}
        >
          {#if dark}<Sun size={17} />{:else}<Moon size={17} />{/if}
        </button>
        <button class="icon" aria-label="Sign out" onclick={() => location.reload()}>
          <LogOut size={17} />
        </button>
        {#if !snapshot.locked}
          <button class="kill" disabled={stopping} onclick={emergency}>
            <Octagon size={16} />Kill switch
          </button>
        {/if}
      </header>
      <main>
        {#if snapshot.locked}
          <section class="locked" role="alert">
            <h2>Gateway locked</h2>
            <p>
              Agent tokens are revoked. Open requests have expired. Review activity before
              unlocking. Access stays paused until you resume it.
            </p>
            <button
              onclick={() =>
                confirm('Remove the emergency lock? Tokens and schedules stay disabled.') &&
                action('unlock', {}, 'Unlocked. Access remains paused.')}
            >
              Unlock gateway
            </button>
          </section>
        {/if}
        <div class="heading">
          <div class="title-block">
            <h1>{page}</h1>
            {#if page === 'Overview'}
              <p class="page-sub">
                {pending === 0
                  ? 'No requests need your decision.'
                  : `${pending} ${pending === 1 ? 'request needs' : 'requests need'} your decision.`}
                {snapshot.agents.length}
                {snapshot.agents.length === 1 ? 'connection is' : 'connections are'} active.
              </p>
            {:else if pageDescriptions[page]}
              <p class="page-sub">{pageDescriptions[page]}</p>
            {/if}
          </div>
          {#if page === 'Approvals'}
            <div class="tabs" role="group" aria-label="Approval view">
              <button
                aria-pressed={approvalTab === 'queue'}
                class={{ active: approvalTab === 'queue' }}
                onclick={() => (approvalTab = 'queue')}
              >
                Queue · {pending}
              </button>
              <button
                aria-pressed={approvalTab === 'channels'}
                class={{ active: approvalTab === 'channels' }}
                onclick={() => (approvalTab = 'channels')}
              >
                Channels
              </button>
            </div>
          {/if}
          {#if page === 'Policies'}
            <div class="tabs" role="group" aria-label="Policies view">
              <button
                aria-pressed={policyTab === 'rules'}
                class={{ active: policyTab === 'rules' }}
                onclick={() => (policyTab = 'rules')}
              >
                Rules
              </button>
              <button
                aria-pressed={policyTab === 'concurrency'}
                class={{ active: policyTab === 'concurrency' }}
                onclick={() => (policyTab = 'concurrency')}
              >
                Concurrency
              </button>
            </div>
          {/if}
          {#if page === 'Overview'}
            <button disabled={busy || snapshot.locked} onclick={pause}>
              {#if snapshot.policy.paused}<Play size={15} /> Resume{:else}<Pause size={15} /> Pause access{/if}
            </button>
          {/if}
          {#if ['Overview', 'Connections'].includes(page) && !issuing && !issued}
            <button
              class={page === 'Connections' ? 'primary' : ''}
              disabled={snapshot.policy.paused}
              onclick={newConnection}
            >
              <Plus size={17} /> Add connection
            </button>
          {/if}
        </div>
        {#if error || message}
          <div class={['notice', { warn: !!error }]} role="status">
            {error || message}<button
              class="icon"
              aria-label="Dismiss"
              onclick={() => (error = message = '')}
            >
              <X size={16} />
            </button>
          </div>
        {/if}
        {#if snapshot.policy.paused && !snapshot.locked}<p class="warn notice">
            New tool calls are paused. Resume access from Overview.
          </p>{/if}
        {#if page === 'Overview'}
          {#if snapshot.agents.length === 0 && recentRuns.length === 0 && !snapshot.locked && !snapshot.policy.paused}
            <section class="start-here" aria-labelledby="start-title">
              <div class="start-head">
                <span class="badge"><ListChecks size={20} /></span>
                <div>
                  <h2 id="start-title">Start here</h2>
                  <p>Three steps to connect your first AI assistant. Every change still waits for your approval when a rule says Ask.</p>
                </div>
              </div>
              <ol class="start-steps">
                <li>
                  <strong>Create a connection.</strong>
                  <span>Give this AI client its own token. Read only and a timed lease are the safest first settings.</span>
                </li>
                <li>
                  <strong>Paste the address and token into your AI client.</strong>
                  <span>The address is below. Paste the token into the client's MCP settings as a Bearer token, never into a chat message.</span>
                </li>
                <li>
                  <strong>Review requests when they arrive.</strong>
                  <span>Anything set to Ask waits under Approvals. Approve once or reject; a request expires if you do nothing.</span>
                </li>
              </ol>
              <div class="start-actions">
                <button class="primary" type="button" onclick={newConnection}>
                  <Plus size={16} />Add your first connection
                </button>
                <button type="button" onclick={openHelp}>
                  <CircleHelp size={15} />Open the guide
                </button>
              </div>
            </section>
          {/if}
          <div class="ov-grid">
            <div>
              <div class="ov-head">
                <h2>Decision queue</h2>
                <div class="right">
                  <span class="tag pending">{pending} pending</span>
                  <button class="ov-link" onclick={() => navigate('Approvals')}>
                    All approvals<ChevronRight size={13} />
                  </button>
                </div>
              </div>
              <div class="ov-dq">
                {#if firstApproval}
                  <article class="ov-row pending">
                    <div class="ov-entry-head">
                      <strong>{toolLabel(firstApproval.tool)}</strong>
                      <code class="tool-raw">{firstApproval.tool}</code>
                      <span class="path">{approvalPath(firstApproval)}</span>
                      <span class="when">{minutesLeft(firstApproval.expires)}</span>
                    </div>
                    <div class="ov-meta">
                      {firstApproval.name} #{firstApproval.agent}<span class="sep">·</span>{firstApproval.id}
                    </div>
                    <p class="ov-ask">{approvalSummary(firstApproval)}</p>
                    {#if firstApproval.tool === 'write_file' && firstApproval.args.content}
                      <div class="ov-diff" aria-label="Proposed change">
                        {#each String(firstApproval.args.content).split('\n').slice(0, 6) as line}
                          <div class="add">+ {line}</div>
                        {/each}
                      </div>
                    {:else}
                      <div class="ov-diff" aria-label="Request arguments">
                        <div class="ctx">{JSON.stringify(firstApproval.args, null, 2).split('\n').slice(0, 7).join('\n')}</div>
                      </div>
                    {/if}
                    <div class="ov-actions">
                      <button class="primary" onclick={() => navigate('Approvals')}>
                        Review request
                      </button>
                      <button
                        disabled={busy}
                        onclick={() => action('reject', { id: firstApproval.id }, 'Request rejected.')}
                      >
                        Reject
                      </button>
                      <span class="hint">Expires {timestamp(firstApproval.expires)}</span>
                    </div>
                  </article>
                  {#each pendingApprovals.slice(1, 4) as item (item.id)}
                    <article class="ov-row compact">
                      <div class="body">
                        <div class="title">
                          <span class="ov-state-dot" style="color: var(--attention)"></span>
                          {toolLabel(item.tool)} <code class="tool-raw">{item.tool}</code> ·
                          {approvalPath(item)}
                        </div>
                        <div class="meta">
                          {item.name} #{item.agent} · {approvalSummary(item)}
                        </div>
                      </div>
                      <button onclick={() => navigate('Approvals')}>Review</button>
                    </article>
                  {/each}
                {:else}
                  <div class="empty">
                    <span class="badge"><ShieldCheck size={21} /></span>
                    <div>
                      <strong>Nothing to review</strong>
                      <small>Requests that need your approval will appear here.</small>
                    </div>
                  </div>
                {/if}
              </div>

              <div class="ov-head" style="margin-top: 24px">
                <h2>Recently resolved</h2>
                <div class="right">
                  <button
                    class="ov-link"
                    aria-label="All activity"
                    onclick={() => navigate('Activity')}
                  >
                    Activity<ChevronRight size={13} />
                  </button>
                </div>
              </div>
              <div class="ov-resolved">
                {#each recentRuns as run (run.id)}
                  <div class="ov-res-row">
                    <div>
                      <div class="name">{run.tool}</div>
                      <div class="sub">
                        {run.actor} · {run.ms != null ? `${run.ms} ms` : 'In progress'}
                      </div>
                    </div>
                    <span
                      class={[
                        'state',
                        run.outcome === 'ok'
                          ? 'mint'
                          : run.outcome === 'failed' || run.outcome === 'interrupted'
                            ? 'danger'
                            : 'muted',
                      ]}
                    >
                      {#if run.outcome === 'ok'}<Check size={13} />{/if}{runOutcomeLabel(run.outcome)}
                    </span>
                    <span class="time">{timestamp(run.at)}</span>
                  </div>
                {:else}
                  <div class="ov-res-row">
                    <div>
                      <div class="name">No recorded runs yet</div>
                      <div class="sub">Tool calls appear here after they resolve.</div>
                    </div>
                  </div>
                {/each}
              </div>
            </div>

            <div class="ov-side">
              <section class="panel">
                <div class="ov-panel-title">
                  <Monitor size={16} />Address for AI clients<span class="right tag">Local</span>
                </div>
                <div class="ov-endpoint">
                  <code>{snapshot.local_endpoint}</code>
                  <button
                    class="ov-copy"
                    aria-label="Copy endpoint"
                    onclick={() => copy(snapshot!.local_endpoint)}
                  >
                    <Copy size={14} />
                  </button>
                </div>
                <p class="ov-help">
                  Paste this MCP address into your AI client and send that connection's token as a
                  Bearer token. It stays on this computer unless you connect a tunnel. The owner key
                  is only for this console.
                </p>
              </section>

              <section class="panel">
                <div class="ov-panel-title"><Activity size={16} />Gateway</div>
                <div class="ov-kv">
                  <div class="kv-row">
                    <span class="k">Status</span>
                    <span class={['v', 'good', { muted: offline }]}>
                      <span class="ov-state-dot"></span>{offline ? 'Offline' : 'Running'}
                    </span>
                  </div>
                  <div class="kv-row">
                    <span class="k">Workspace</span>
                    <span class="v mono">{snapshot.workspace}</span>
                  </div>
                  <div class="kv-row">
                    <span class="k">Owner API</span>
                    <span class="v mono">{ownerLabel}</span>
                  </div>
                  <div class="kv-row">
                    <span class="k">MCP listener</span>
                    <span class="v mono">{endpointHost(snapshot.local_endpoint)}</span>
                  </div>
                  <div class="kv-row">
                    <span class="k">Version</span>
                    <span class="v mono">v{snapshot.version}</span>
                  </div>
                </div>
              </section>

              <section class="panel">
                <div class="ov-panel-title"><ShieldCheck size={16} />Access posture</div>
                <div class="ov-kv">
                  <div class="kv-row">
                    <span class="k">Connections</span>
                    <span class="v">{snapshot.agents.length} active</span>
                  </div>
                  <div class="kv-row">
                    <span class="k">Calls in flight</span>
                    <span class="v">{runningCalls} of {snapshot.concurrency.limits.calls}</span>
                  </div>
                  <div class="kv-row">
                    <span class="k">New tokens</span>
                    <span class="v">{snapshot.policy.readonly ? 'Read only' : 'Follow tool rules'}</span>
                  </div>
                  <div class="kv-row">
                    <span class="k">Approval window</span>
                    <span class="v">{snapshot.policy.approval_minutes} min</span>
                  </div>
                </div>
                <p class="ov-note">
                  Kill switch revokes every token, clears pending requests and stops running jobs.
                </p>
              </section>
            </div>
          </div>
        {/if}
        {#if page === 'Connections'}
          <div class="section-head">
            <h2>Gateway endpoint</h2>
          </div>
          <section class="gateway-endpoint">
            <div class="endpoint-bar">
              <div class="endpoint">
                <code>{snapshot.endpoint}</code>
              </div>
              <button type="button" onclick={() => copy(snapshot!.endpoint)}>
                <Copy size={15} />Copy endpoint
              </button>
            </div>
            <small class="helper">
              Loopback only. Remote clients use an HTTPS tunnel you operate; only the MCP listener is
              forwarded, never the owner API.
            </small>
            <BuiltinTunnel
              reverse={snapshot.reverse_tunnel}
              {busy}
              connect={(args) => action('tunnel_connect', args, 'Tunnel connected.')}
              reconnect={() => action('tunnel_connect', {}, 'Tunnel reconnecting.')}
              disconnect={(forget) =>
                action(
                  'tunnel_disconnect',
                  { forget },
                  forget ? 'Tunnel configuration removed.' : 'Tunnel disconnected.',
                )}
            />
            {#if snapshot.tunnels.length}
              <div class="tunnel-list">
                {#each snapshot.tunnels as host, i}
                  <div class="tunnel-row">
                    <div class="grow">
                      <code>{host}</code>
                      <small>
                        Allowed tunnel hostname · {i + 1} of {snapshot.concurrency.limits.tunnels} slots
                      </small>
                    </div>
                    <button
                      type="button"
                      class="link danger"
                      disabled={busy}
                      onclick={() =>
                        action(
                          'tunnel',
                          { url: host, mode: 'remove' },
                          'URL removed. Stop the proxy separately.',
                        )}
                    >
                      Forget URL
                    </button>
                  </div>
                {/each}
              </div>
            {/if}
            {#key JSON.stringify(snapshot.tunnels)}
              <Tunnel
                local={snapshot.local_endpoint}
                tunnels={snapshot.tunnels}
                limit={snapshot.concurrency.limits.tunnels}
                {busy}
                save={(url, mode) =>
                  action(
                    'tunnel',
                    { url, mode },
                    mode === 'remove'
                      ? 'URL removed. Stop the proxy separately.'
                      : 'Tunnel hostname saved.',
                  )}
              />
            {/key}
          </section>
        {/if}
        {#if page === 'Connections'}
          <div class="section-head">
            <h2>Active connections</h2>
            <small class="mono">{snapshot.agents.length} tokens</small>
          </div>
          <div class="ledger">
            {#each snapshot.agents as a}
              <article class="entry">
                <div class="entry-head">
                  <strong>{a.name} #{a.id}</strong>
                  <span class="tag">{a.readonly ? 'Read only' : 'Follow tool rules'}</span>
                  <span class="right entry-end">
                    <span class="tag approved">Active</span>
                    <button
                      disabled={busy}
                      class="danger small"
                      onclick={() =>
                        confirm('Revoke this token and cancel its approvals?') &&
                        action('revoke', { id: a.id }, 'Token revoked.')}
                    >
                      Revoke
                    </button>
                  </span>
                </div>
                {#if a.scope}<div class="entry-meta">
                    Scope · {[...a.scope.tools, ...a.scope.jobs].join(', ')}
                  </div>{/if}
                <div class="entry-meta">
                  {a.expires ? 'Expires ' + timestamp(a.expires) : 'No lease · until revoked'}
                  {a.readonly ? ' · Read tools only' : ' · All tools'}
                </div>
              </article>
            {:else}
              <div class="entry">
                <div class="entry-summary">
                  No active tokens. Add a connection to grant an agent access.
                </div>
              </div>
            {/each}
          </div>
          <small class="page-note">
            Read-only tokens cannot write or start jobs. Tool rules and approval windows apply to every
            connection.
          </small>
        {/if}

        <div>
          {#if page === 'Approvals' && approvalTab === 'queue'}
            <div class={['notice', 'amber', { muted: !pending }]}>
              <span>
                <strong>{pending} pending.</strong>
                The first decision wins across this console, the CLI, and enabled channels.
                Unanswered requests expire.
              </span>
            </div>
            <div class="section-head">
              <h2>Approval queue</h2>
              <small class="mono">Live, refreshes every 4 s</small>
            </div>
            <div class="ledger">
              {#each snapshot.approvals as a (a.id)}
                <article class={['entry', { pending: a.state === 'pending', approved: a.state !== 'pending' }]}>
                  <div class="entry-head">
                    <strong>{toolLabel(a.tool)}</strong>
                    <code class="tool-raw">{a.tool}</code>
                    {#if a.state === 'pending'}
                      <span class="tag pending">Pending</span>
                    {:else}
                      <span class={['tag', a.state === 'rejected' ? 'denied' : 'approved']}>
                        {a.state === 'rejected' ? 'Rejected' : 'Approved'}
                      </span>
                    {/if}
                    <span class="right mono">
                      {a.state === 'pending' ? minutesLeft(a.expires) : timestamp(a.expires)}
                    </span>
                  </div>
                  <div class="entry-meta">{a.name} #{a.agent} · {a.id}</div>
                  {#if a.state === 'pending'}
                    <p class="entry-summary">{approvalSummary(a)}</p>
                    {#if a.tool === 'write_file'}
                      {#if a.args.content}
                        <div class="diff-block" aria-label="Proposed write">
                          {#each String(a.args.content).split('\n').slice(0, 8) as line}
                            <div class="add">+ {line}</div>
                          {/each}
                          {#if String(a.args.content).split('\n').length > 8}
                            <div class="ctx">
                              +{String(a.args.content).split('\n').length - 8} more lines in this file
                            </div>
                          {/if}
                        </div>
                      {/if}
                      <ChangePreview owner={key} id={a.id} path={a.args.path || ''} />
                      <details>
                        <summary>Request arguments</summary>
                        <pre>{JSON.stringify(a.args, null, 2)}</pre>
                      </details>
                    {:else}
                      <pre class="args">{JSON.stringify(a.args, null, 2)}</pre>
                    {/if}
                    {#each Object.entries(a.deliveries) as [channel, status]}
                      <small class={{ danger: status === 'failed' }}>
                        {channelLabel(channel)} · {status === 'sent'
                          ? 'Accepted by provider'
                          : status === 'failed'
                            ? 'Delivery failed. Review here.'
                            : 'Queued'}
                      </small>
                    {/each}
                    <div class="entry-actions">
                      <button
                        class="danger"
                        disabled={busy}
                        onclick={() => action('reject', { id: a.id }, 'Request rejected.')}
                      >
                        Reject
                      </button>
                      <button
                        class="primary"
                        disabled={busy}
                        onclick={() =>
                          action('approve', { id: a.id }, 'Approved. The agent can now resume.')}
                      >
                        <Check size={16} /> Approve once
                      </button>
                    </div>
                  {:else}
                    <small>
                      {a.state === 'rejected'
                        ? 'Rejected · The agent can read the decision in activity.'
                        : 'Approved · Waiting for the agent to resume'}
                    </small>
                  {/if}
                </article>
              {:else}
                <div class="empty entry-empty">
                  <span class="badge"><ShieldCheck size={21} /></span>
                  <div>
                    <strong>Nothing to review</strong><small>
                      Requests that need your approval will appear here.
                    </small>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
          {#if page === 'Approvals' && approvalTab === 'channels'}
            <ChannelSettings
              channels={snapshot.channels}
              {busy}
              update={(channel, enabled) => action('channels', { channel, enabled }, '')}
              save={(channel, args, success) =>
                action('channel_config', { channel, ...args }, success)}
              test={(channel) =>
                action(
                  'channel_test',
                  { channel },
                  'Test notification sent. Check the receiving device.',
                )}
            />
          {/if}
          {#if page === 'Policies' && policyTab === 'rules'}
            <form onsubmit={preventDefault(() => action('policy', draft, 'Policy saved.'))}>
              <div class="section-head">
                <h2>Connection defaults</h2>
                <button type="button" onclick={resetPolicy}>Discard edits</button>
              </div>
              <section>
                <p class="section-help">
                  Applied when a new token is issued. Override them per connection in Add connection.
                </p>
                <div class="fields">
                  <label>
                    Lifetime<select bind:value={draft.no_lease}>
                      <option value={false}>Timed lease</option><option value={true}>
                        No lease · until revoked
                      </option>
                    </select>
                  </label>
                  <label>
                    Access<select bind:value={draft.readonly}>
                      <option value={true}>Read only</option><option value={false}>
                        Follow tool rules
                      </option>
                    </select>
                  </label>
                  {#if !draft.no_lease}<label>
                      Lease in minutes<input
                        type="number"
                        required
                        min="1"
                        max="1440"
                        bind:value={draft.lease_minutes}
                      /><small>1 to 1440 minutes. Shorter leases contain a leaked token.</small>
                    </label>{/if}
                  <label>
                    Approval in minutes<input
                      type="number"
                      required
                      min="1"
                      max="60"
                      bind:value={draft.approval_minutes}
                    /><small>1 to 60 minutes. Token expiry can shorten the window.</small>
                  </label>
                </div>
              </section>
              <div class="section-head">
                <h2>Tool permissions</h2>
                <span class="tag pending">
                  {draft.rules.write_file === 'ask' || draft.rules.run_task === 'ask'
                    ? 'Ask on writes and jobs'
                    : 'Custom rules'}
                </span>
              </div>
              <section>
                <p class="section-help">
                  <strong>Allow</strong> runs without asking. <strong>Ask</strong> waits for your
                  decision. <strong>Deny</strong> blocks the tool. Rules apply to all connections;
                  read-only connections can never write or start jobs. Changes take effect after
                  saving.
                </p>
                <div class="rules">
                  {#each Object.keys(draft.rules) as tool}
                    <div class="rule-row">
                      <div class="rule-info">
                        <strong class="rule-title">{toolLabel(tool)}</strong>
                        <code>{tool}</code>
                        <small>{toolDescription(tool)}</small>
                      </div>
                      <div class="segmented rule-control" role="group" aria-label={tool}>
                        {#each ruleLevels as level}
                          <button
                            type="button"
                            class={[level, { selected: draft.rules[tool] === level }]}
                            aria-pressed={draft.rules[tool] === level}
                            onclick={() => (draft.rules[tool] = level)}
                          >
                            {ruleLabel(level)}
                          </button>
                        {/each}
                      </div>
                    </div>
                  {/each}
                </div>
              </section>
              <div class="save panel">
                <small>
                  Saving expires open approvals. Existing token lifetimes stay unchanged.
                </small>
                <button
                  class="primary"
                  disabled={busy || !changed || base !== JSON.stringify(snapshot.policy)}
                >
                  Save policy
                </button>
              </div>
              {#if changed && base !== JSON.stringify(snapshot.policy)}<p>
                  Policy changed elsewhere. Discard edits to reload.
                </p>{/if}
            </form>
          {/if}
          {#if page === 'Policies' && policyTab === 'concurrency'}
            {#key JSON.stringify(snapshot.concurrency.limits)}
              <Concurrency {snapshot} {action} {busy} />
            {/key}
          {/if}
          {#if page === 'Settings'}
            <div class="section-head"><h2>Desktop app</h2></div>
            <section class="settings-panel">
              <div class="ledger">
                <div class="entry">
                  <div class="entry-head">
                    <strong>{desktop ? 'Owner key loaded from admin.key' : 'Owner key stays in this tab'}</strong>
                    <span class="tag approved">Verified</span>
                  </div>
                  <div class="entry-meta">
                    {desktop
                      ? (desktopHome ? desktopHome + '/admin.key' : '~/.anywheremcp/admin.key') +
                        ' · only sent to the loopback owner API'
                      : 'Entered at sign-in · only sent to the loopback owner API'}
                  </div>
                </div>
                <div class="entry">
                  <div class="entry-head">
                    <strong>Gateway attached to this app</strong><span class="tag">Local</span>
                  </div>
                  <div class="entry-meta">
                    {snapshot.workspace} · v{snapshot.version} · MCP {endpointHost(snapshot.local_endpoint)} · Owner API {ownerLabel}
                  </div>
                </div>
                {#if desktop}
                  <div class="entry">
                    <div class="entry-head">
                      <strong>Keep running in the tray when the window closes</strong>
                      <span class="tag approved">On</span>
                    </div>
                    <div class="entry-meta">
                      Closing the window keeps the gateway and tray active. Use Quit in the tray menu
                      to stop it.
                    </div>
                  </div>
                {:else}
                  <div class="entry">
                    <div class="entry-head">
                      <strong>Desktop app features</strong><span class="tag">Browser console</span>
                    </div>
                    <div class="entry-meta">
                      Tray controls and private admin.key sign-in are available in the desktop app.
                    </div>
                  </div>
                {/if}
              </div>
            </section>
            <div class="section-head"><h2>Appearance</h2></div>
            <section class="settings-panel">
              <div class="ledger">
                <div class="entry appearance-row">
                  <strong>Theme</strong>
                  <div class="segmented" role="group" aria-label="Theme">
                    {#each themeOptions as option}
                      <button
                        type="button"
                        aria-pressed={appearance === option.id}
                        onclick={() => setAppearance(option.id)}
                      >
                        {option.label}
                      </button>
                    {/each}
                  </div>
                  <small>Follow the host setting by default.</small>
                </div>
              </div>
            </section>
            <Connectors {snapshot} {action} {busy} />
            {#if snapshot.desktop && !snapshot.locked}
              <Desktop owner={key} program={snapshot.desktop} />
            {/if}
          {/if}
          {#if page === 'Memory'}
            <Memory owner={key} ai={snapshot.ai} recent={snapshot.memory} {refresh} {navigate} />
          {/if}
          {#if page === 'Models'}
            <Models owner={key} ai={snapshot.ai} {refresh} {navigate} />
          {/if}
          {#if page === 'Workflows'}
            <Workflows {snapshot} owner={key} {refresh} />
            <div class="section-head">
              <h2>Registered jobs</h2>
              <small class="mono">{Object.keys(snapshot.jobs).length} registered</small>
            </div>
            <p class="section-help">
              Jobs are fixed commands chosen by whoever set up this gateway, in
              <code>jobs.toml</code> inside the state directory. Restart the gateway after editing
              that file. New jobs stay denied until you change their rule above.
            </p>
            <div class="ledger">
              {#each Object.entries(snapshot.jobs) as [id, job]}
                <article class="entry">
                  <div class="entry-head">
                    <strong>{id}</strong>
                    <span class={['tag', ruleClass(snapshot.policy.rules[job.tool] || 'deny')]}>
                      {ruleLabel(snapshot.policy.rules[job.tool] || 'deny')}
                    </span>
                    <span class="right mono">{job.seconds} s</span>
                  </div>
                  <div class="entry-meta">
                    {job.container
                      ? `Docker isolated · ${job.container.memory_mib} MiB per process`
                      : `Runs ${job.tool}`}
                    {job.workflow_only ? ' · Workflow only' : ''}
                  </div>
                  {#if job.container}<small><code>{job.container.image}</code></small>{/if}
                  <pre class="command">{job.connector
                      ? JSON.stringify(job.connector)
                      : [job.program, ...job.args].join(' ')}</pre>
                </article>
              {:else}
                <div class="entry">
                  <div class="entry-summary">
                    No jobs registered. Add fixed commands in jobs.toml.
                  </div>
                </div>
              {/each}
            </div>
          {/if}
          <div class="chat-tab" hidden={page !== 'Chat'}>
            {#key JSON.stringify(snapshot.ai.settings.chat)}
              <Chat owner={key} ai={snapshot.ai} {refresh} {navigate} />
            {/key}
          </div>
          {#if page === 'Activity'}
            <History history={snapshot.history} events={snapshot.events} {busy} {action} />
          {/if}
          {#if page === 'Activity'}
            <div class="section-head">
              <h2>Last 100 events</h2>
              <small class="mono">{snapshot.events.length} recorded</small>
            </div>
            <div class="ledger">
              {#each snapshot.events.slice(0, 100) as event}
                <article class="entry">
                  <div class="entry-head">
                    <code>{event.operation}</code>
                    <span class={['tag', runOutcomeTone(event.outcome)]}>
                      {event.outcome}
                    </span>
                    <span class="right mono">{timestamp(event.at)}</span>
                  </div>
                  <div class="entry-meta">{event.actor}</div>
                </article>
              {:else}
                <div class="entry entry-empty">
                  <div class="entry-summary">Issue a token or call a tool to see events here.</div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </main>
    </div>
  </div>
  {#if issuing || issued}
    <button class="drawer-backdrop" type="button" aria-label="Close dialog" onclick={closeDrawer}></button>
    <div class="drawer" role="dialog" aria-modal="true" aria-labelledby="drawer-title">
      {#if issuing}
        <div class="drawer-head">
          <div>
            <small class="kicker">Connections</small>
            <h2 id="drawer-title">New connection</h2>
          </div>
          <button class="icon" type="button" aria-label="Close" onclick={() => (issuing = false)}>
            <X size={18} />
          </button>
        </div>
        <p class="drawer-help">
          Create a token for one AI client. You will copy the address and token into its MCP settings.
          The token is shown only once.
        </p>
        <form
          bind:this={formEl}
          onsubmit={preventDefault(() =>
            action(
              'issue',
              {
                name,
                readonly,
                no_lease: unlimited,
                minutes: unlimited ? null : duration,
                scope: limited ? { tools: grants, jobs } : null,
              },
              'Connection created.',
            ),
          )}
        >
          <label>
            Agent name<input
              required
              maxlength="48"
              placeholder="Coding assistant"
              bind:value={name}
            />
            <small>A name you will recognize later, such as the app or person using it.</small>
          </label>
          <div class="fields two">
            <label>
              Access<select bind:value={readonly}>
                <option value={true}>Read only</option><option value={false}>
                  Follow tool rules
                </option>
              </select>
              <small>Read only is safest for a first trial. It cannot write files or start jobs.</small>
            </label>
            <label>
              Lifetime<select bind:value={unlimited}>
                <option value={false}>Timed lease</option><option value={true}>
                  No lease · until revoked
                </option>
              </select>
              <small>A timed lease expires by itself. No lease lasts until you revoke it.</small>
            </label>
          </div>
          {#if !unlimited}
            <label>
              Lease in minutes<input
                type="number"
                required
                min="1"
                max="1440"
                bind:value={duration}
              />
              <small>1 to 1440 minutes.</small>
            </label>
          {/if}
          <label class="check-line">
            <input type="checkbox" bind:checked={limited} />
            <span>
              <strong>Limit this connection to selected tools</strong>
              <small>Defaults and read-only restrictions still apply.</small>
            </span>
          </label>
          {#if limited}
            <p class="drawer-help">
              Choose tools and individual jobs. Read-only restrictions and global tool rules still
              apply.
            </p>
            <div class="check-grid">
              {#each Object.keys(snapshot.policy.rules).filter((t) => !['run_task', 'browser_snapshot', 'connector_call'].includes(t)) as tool}
                <label class="check-item">
                  <input type="checkbox" value={tool} bind:group={grants} /><code>{tool}</code>
                </label>
              {/each}
              {#each Object.keys(snapshot.jobs).filter((id) => !snapshot!.jobs[id].workflow_only) as job}
                <label class="check-item">
                  <input type="checkbox" value={job} bind:group={jobs} /><span>Job · {job}</span>
                </label>
              {/each}
            </div>
          {/if}
          <div class="notice amber drawer-note">
            The token is tied to this connection only. Revoking it cancels its pending approvals.
          </div>
          <div class="drawer-actions">
            <button type="button" onclick={() => (issuing = false)}>Cancel</button>
            <button class="primary" disabled={busy || (limited && !grants.length && !jobs.length)}>
              Create token
            </button>
          </div>
        </form>
      {:else}
        <div class="drawer-head">
          <div>
            <small class="kicker">Connections</small>
            <h2 id="drawer-title">Copy this token now</h2>
          </div>
          <button class="icon" type="button" aria-label="Close" onclick={() => (issued = '')}>
            <X size={18} />
          </button>
        </div>
        <p class="drawer-help">
          Paste both values into your AI client's MCP or custom connector settings. The token cannot
          be shown again after you close this panel.
        </p>
        <small class="reveal-label">MCP address</small>
        <div class="endpoint reveal">
          <code>{snapshot.endpoint}</code>
          <button aria-label="Copy address" class="icon" onclick={() => copy(snapshot!.endpoint)}>
            <Copy size={16} />
          </button>
        </div>
        <small class="reveal-label">Connection token</small>
        <div class="endpoint reveal">
          <code>{issued}</code>
          <button aria-label="Copy token" class="icon" onclick={() => copy(issued)}>
            <Copy size={16} />
          </button>
        </div>
        <small class="drawer-help">
          Add the token as a Bearer token in the Authorization header. Keep it out of chat messages and
          screenshots.
        </small>
        <div class="connection-test">
          <button type="button" onclick={testConnection} disabled={busy}>
            {busy ? 'Testing connection...' : 'Test connection'}
          </button>
          <small>
            Checks that the token is valid and whether a read tool is allowed. It does not open your
            AI client or create an approval request.
          </small>
        </div>
        {#if revealTest}
          <p class={['test-result', { bad: !revealTest.ok }]} role="status">{revealTest.message}</p>
        {/if}
        <div class="drawer-actions">
          <button
            class="primary"
            onclick={() => {
              issued = ''
              revealTest = null
            }}
          >
            Done
          </button>
        </div>
      {/if}
    </div>
  {/if}
  {#if helpOpen}
    <HelpGuide
      endpoint={snapshot.endpoint}
      paused={snapshot.policy.paused}
      copy={(text) => void copy(text)}
      onclose={() => (helpOpen = false)}
      addConnection={newConnection}
      navigate={navigate}
    />
  {/if}
{/if}
