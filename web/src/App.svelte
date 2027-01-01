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
  import { locale, LOCALES, setLocale, t, type MessageKey } from './i18n'
  import { connectionEndpoint } from './endpoints'
  import { onMount } from 'svelte'
  import Activity from '@lucide/svelte/icons/activity'
  import Boxes from '@lucide/svelte/icons/boxes'
  import Check from '@lucide/svelte/icons/check'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import CircleHelp from '@lucide/svelte/icons/circle-help'
  import Clock from '@lucide/svelte/icons/clock'
  import Copy from '@lucide/svelte/icons/copy'
  import Database from '@lucide/svelte/icons/database'
  import FileCode from '@lucide/svelte/icons/file-code'
  import FilePenLine from '@lucide/svelte/icons/file-pen-line'
  import ListChecks from '@lucide/svelte/icons/list-checks'
  import GatewayArt from './GatewayArt.svelte'
  import History from './History.svelte'
  import ChangePreview from './ChangePreview.svelte'
  import Workflows from './Workflows.svelte'
  import JobHelper from './JobHelper.svelte'
  import Concurrency from './Concurrency.svelte'
  import Tunnel from './Tunnel.svelte'
  import BuiltinTunnel from './BuiltinTunnel.svelte'
  import ConnectWeb from './ConnectWeb.svelte'
  import Models from './Models.svelte'
  import Chat from './Chat.svelte'
  import Memory from './Memory.svelte'
  import Cpu from '@lucide/svelte/icons/cpu'
  import LayoutDashboard from '@lucide/svelte/icons/layout-dashboard'
  import LogOut from '@lucide/svelte/icons/log-out'
  import MessageSquare from '@lucide/svelte/icons/message-square'
  import Monitor from '@lucide/svelte/icons/monitor'
  import Moon from '@lucide/svelte/icons/moon'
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
    type UpdateCheck,
  } from './api'
  const UPDATE_CACHE_KEY = 'anywheremcp.updateCheck'
  const UPDATE_INTERVAL_MS = 24 * 60 * 60 * 1000
  function readUpdateCache(): { at: number; result: UpdateCheck } | null {
    try {
      const raw = localStorage.getItem(UPDATE_CACHE_KEY)
      if (!raw) return null
      const parsed = JSON.parse(raw)
      if (
        !parsed ||
        typeof parsed.at !== 'number' ||
        typeof parsed.result?.current !== 'string' ||
        typeof parsed.result?.latest !== 'string' ||
        typeof parsed.result?.update_available !== 'boolean'
      ) {
        return null
      }
      return parsed
    } catch {
      return null
    }
  }
  function storeUpdateCache(result: UpdateCheck) {
    try {
      localStorage.setItem(UPDATE_CACHE_KEY, JSON.stringify({ at: Date.now(), result }))
    } catch {
      // Storage is optional; the check still works for this session.
    }
  }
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
  const pageKeys: Record<string, MessageKey> = {
    Overview: 'page.overview',
    Connections: 'page.connections',
    Approvals: 'page.approvals',
    Policies: 'page.policies',
    Memory: 'page.memory',
    Models: 'page.models',
    Chat: 'page.chat',
    Workflows: 'page.workflows',
    Activity: 'page.activity',
    Settings: 'page.settings',
  }
  const pageDescriptions: Record<string, MessageKey> = {
    Connections: 'page.connectionsDesc',
    Approvals: 'page.approvalsDesc',
    Policies: 'page.policiesDesc',
    Settings: 'page.settingsDesc',
    Memory: 'page.memoryDesc',
    Models: 'page.modelsDesc',
    Chat: 'page.chatDesc',
    Workflows: 'page.workflowsDesc',
    Activity: 'page.activityDesc',
  }
  const ruleLevels = ['allow', 'ask', 'deny'] as const
  type ThemePref = 'system' | 'light' | 'dark'
  const themeOptions: { id: ThemePref; label: MessageKey }[] = [
    { id: 'light', label: 'settings.themeLight' },
    { id: 'dark', label: 'settings.themeDark' },
    { id: 'system', label: 'settings.themeSystem' },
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
    connectionTab = $state<'ai' | 'advanced'>('ai'),
    lastSync = $state(0),
    appearance = $state<ThemePref>(
      storedAppearance === 'dark' || storedAppearance === 'light' ? storedAppearance : 'system',
    ),
    systemDark = $state(matchMedia('(prefers-color-scheme: dark)').matches)
  let updateBusy = $state(false),
    updateResult = $state<UpdateCheck | null>(null),
    updateError = $state('')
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
    editing = $state<number | null>(null),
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
  function minutesLeft(expires: number) {
    const count = Math.max(0, Math.ceil((expires * 1000 - Date.now()) / 60000))
    return t($locale, 'ov.minutesLeft', { count })
  }
  function endpointHost(url: string) {
    try {
      return new URL(url).host
    } catch {
      return url
    }
  }
  function ruleLabel(rule: string) {
    if (rule === 'allow') return t($locale, 'pol.ruleAllow')
    if (rule === 'ask') return t($locale, 'pol.ruleAsk')
    if (rule === 'deny') return t($locale, 'pol.ruleDeny')
    return rule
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
    if (editing !== null) editing = null
    else if (issuing) issuing = false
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
      const result = await request<{
        ok: boolean
        message: string
        tool?: string
        rule?: string
      }>(key, 'connection_test', { token: issued })
      if (result.ok && result.tool) {
        const key = result.rule === 'ask' ? 'conn.testReadyAsk' : 'conn.testReadyAllow'
        revealTest = { ok: true, message: t($locale, key, { tool: result.tool }) }
      } else if (!result.ok) {
        revealTest = { ok: false, message: t($locale, 'conn.testNoTool') }
      } else {
        revealTest = { ok: result.ok, message: result.message }
      }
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
    if (next === 'Connections') connectionTab = 'ai'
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
    editing = null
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
  function editConnection(agent: NonNullable<Snapshot>['agents'][number]) {
    if (!snapshot) return
    helpOpen = false
    issuing = false
    issued = ''
    revealTest = null
    navigate('Connections')
    editing = agent.id
    name = agent.name
    readonly = Boolean(agent.readonly)
    unlimited = agent.expires === null
    duration = agent.expires
      ? Math.max(1, Math.min(1440, Math.ceil((agent.expires * 1000 - Date.now()) / 60000)))
      : snapshot.policy.lease_minutes
    limited = agent.scope !== null
    grants = [...(agent.scope?.tools ?? [])]
    jobs = [...(agent.scope?.jobs ?? [])]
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
  async function checkUpdates() {
    if (updateBusy) return
    updateBusy = true
    updateError = ''
    try {
      updateResult = await request<UpdateCheck>(key, 'update_check')
      storeUpdateCache(updateResult)
    } catch (e) {
      updateError = (e as Error).message
    } finally {
      updateBusy = false
    }
  }
  let autoUpdateKey = ''
  async function automaticUpdateCheck() {
    const cached = readUpdateCache()
    if (cached) updateResult = cached.result
    if (cached && Date.now() - cached.at < UPDATE_INTERVAL_MS) return
    try {
      const result = await request<UpdateCheck>(key, 'update_check')
      updateResult = result
      storeUpdateCache(result)
    } catch {
      // Manual checks show errors; opening the console stays quiet offline.
    }
  }
  $effect(() => {
    if (!key || !snapshot || autoUpdateKey === key) return
    autoUpdateKey = key
    void automaticUpdateCheck()
  })
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text)
      message = t($locale, 'msg.copied')
    } catch {
      error = t($locale, 'msg.copyFailed')
    }
  }
  let stopping = $state(false)
  async function emergency() {
    if (stopping || !confirm(t($locale, 'msg.killConfirm'))) return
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
    if (!p.paused && !confirm(t($locale, 'msg.pauseConfirm'))) return
    void action(
      'policy',
      { ...p, paused: !p.paused },
      t($locale, p.paused ? 'msg.accessResumed' : 'msg.accessPaused'),
    )
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === 'Escape' && (issuing || issued || helpOpen || editing !== null)) closeDrawer()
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
            ? t($locale, 'status.offline')
            : snapshot.locked
              ? t($locale, 'status.emergencyLock')
              : snapshot.policy.paused
                ? t($locale, 'status.paused')
                : t($locale, 'status.running')}
        </small>
      </div>
      <nav>
        {#each pages as item, index}
          {#if [0, 4, 7].includes(index)}
            <span class="group">
              {index === 0
                ? t($locale, 'group.gateway')
                : index === 4
                  ? t($locale, 'group.workspace')
                  : t($locale, 'group.automation')}
            </span>
          {/if}
          <button
            aria-label={t($locale, pageKeys[item.label])}
            aria-current={page === item.label ? 'page' : undefined}
            class={{ active: page === item.label }}
            onclick={() => navigate(item.label)}
          >
            <item.icon size={17} />{t($locale, pageKeys[item.label])}
            {#if item.label === 'Approvals' && pending}<b>{pending}</b>{/if}
          </button>
        {/each}
      </nav>
      <footer>
        <div class="footer-links">
          <button
            class={['footer-settings', { active: page === 'Settings' }]}
            aria-label={t($locale, 'nav.settings')}
            aria-current={page === 'Settings' ? 'page' : undefined}
            onclick={() => navigate('Settings')}
          >
            <Settings2 size={15} />{t($locale, 'nav.settings')}
          </button>
          <button
            class="footer-settings"
            aria-label={t($locale, 'nav.help')}
            onclick={openHelp}
          >
            <CircleHelp size={15} />{t($locale, 'nav.help')}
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
          <strong>{snapshot.workspace}</strong><ChevronRight size={14} />{t(
            $locale,
            pageKeys[page],
          )}
        </div>
        <span class={['sync', { offline }]}>
          <span class={['dot', { muted: offline }]}></span>{offline
            ? t($locale, 'status.offline')
            : lastSync
              ? t($locale, 'status.synced')
              : t($locale, 'status.connecting')}
        </span>
        <button class="icon" aria-label={t($locale, 'action.refresh')} onclick={refresh}>
          <RefreshCw size={16} />
        </button>
        <button
          class="icon"
          aria-label={t($locale, 'action.toggleTheme')}
          onclick={() => setAppearance(dark ? 'light' : 'dark')}
        >
          {#if dark}<Sun size={17} />{:else}<Moon size={17} />{/if}
        </button>
        <button class="icon" aria-label={t($locale, 'action.signOut')} onclick={() => location.reload()}>
          <LogOut size={17} />
        </button>
        {#if !snapshot.locked}
          <button class="kill" disabled={stopping} onclick={emergency}>
            {t($locale, 'action.killSwitch')}
          </button>
        {/if}
      </header>
      <main>
        {#if snapshot.locked}
          <section class="locked" role="alert">
            <h2>{t($locale, 'locked.title')}</h2>
            <p>{t($locale, 'locked.body')}</p>
            <button
              onclick={() =>
                confirm(t($locale, 'locked.confirm')) &&
                action('unlock', {}, t($locale, 'locked.unlocked'))}
            >
              {t($locale, 'locked.unlock')}
            </button>
          </section>
        {/if}
        <div class="heading">
          <div class="title-block">
            <h1>{t($locale, pageKeys[page])}</h1>
            {#if page === 'Overview'}
              <p class="page-sub">
                {pending === 0
                  ? t($locale, 'overview.noRequests')
                  : t($locale, pending === 1 ? 'overview.requestNeeds' : 'overview.requestsNeed', {
                      count: pending,
                    })}
                {t(
                  $locale,
                  snapshot.agents.length === 1
                    ? 'overview.connectionActive'
                    : 'overview.connectionsActive',
                  { count: snapshot.agents.length },
                )}
              </p>
            {:else if pageDescriptions[page]}
              <p class="page-sub">{t($locale, pageDescriptions[page])}</p>
            {/if}
          </div>
          {#if page === 'Approvals'}
            <div class="tabs" role="group" aria-label={t($locale, 'tabs.approvalView')}>
              <button
                aria-pressed={approvalTab === 'queue'}
                class={{ active: approvalTab === 'queue' }}
                onclick={() => (approvalTab = 'queue')}
              >
                {t($locale, 'tabs.queue', { count: pending })}
              </button>
              <button
                aria-pressed={approvalTab === 'channels'}
                class={{ active: approvalTab === 'channels' }}
                onclick={() => (approvalTab = 'channels')}
              >
                {t($locale, 'tabs.channels')}
              </button>
            </div>
          {/if}
          {#if page === 'Policies'}
            <div class="tabs" role="group" aria-label={t($locale, 'tabs.policiesView')}>
              <button
                aria-pressed={policyTab === 'rules'}
                class={{ active: policyTab === 'rules' }}
                onclick={() => (policyTab = 'rules')}
              >
                {t($locale, 'tabs.rules')}
              </button>
              <button
                aria-pressed={policyTab === 'concurrency'}
                class={{ active: policyTab === 'concurrency' }}
                onclick={() => (policyTab = 'concurrency')}
              >
                {t($locale, 'tabs.concurrency')}
              </button>
            </div>
          {/if}
          {#if page === 'Overview'}
            <button class="ghost" disabled={busy || snapshot.locked} onclick={pause}>
              {snapshot.policy.paused
                ? t($locale, 'action.resume')
                : t($locale, 'action.pauseAccess')}
            </button>
          {/if}
          {#if ['Overview', 'Connections'].includes(page) && !issuing && !issued}
            <button
              class={page === 'Connections' ? 'primary' : ''}
              disabled={snapshot.policy.paused}
              onclick={newConnection}
            >
              {t($locale, 'action.addConnection')}
            </button>
          {/if}
        </div>
        {#if updateResult?.update_available && page !== 'Settings'}
          <div class="notice update-banner" role="status">
            <span
              >{t($locale, 'settings.updateBanner', {
                version: updateResult.latest,
                current: updateResult.current,
              })}</span
            >
            <button type="button" class="link" onclick={() => navigate('Settings')}>
              {t($locale, 'settings.openUpdates')}
            </button>
          </div>
        {/if}
        {#if error || message}
          <div class={['notice', { warn: !!error }]} role="status">
            {error || message}<button
              class="icon"
              aria-label={t($locale, 'action.dismiss')}
              onclick={() => (error = message = '')}
            >
              <X size={16} />
            </button>
          </div>
        {/if}
        {#if snapshot.policy.paused && !snapshot.locked}<p class="warn notice">
            {t($locale, 'notice.paused')}
          </p>{/if}
        {#if page === 'Overview'}
          {#if snapshot.agents.length === 0 && recentRuns.length === 0 && !snapshot.locked && !snapshot.policy.paused}
            <section class="start-here" aria-labelledby="start-title">
              <div class="start-head">
                <span class="badge"><ListChecks size={20} /></span>
                <div>
                  <h2 id="start-title">{t($locale, 'start.title')}</h2>
                  <p>{t($locale, 'start.intro')}</p>
                </div>
              </div>
              <ol class="start-steps">
                <li>
                  <strong>{t($locale, 'start.step1Title')}</strong>
                  <span>{t($locale, 'start.step1')}</span>
                </li>
                <li>
                  <strong>{t($locale, 'start.step2Title')}</strong>
                  <span>{t($locale, 'start.step2')}</span>
                </li>
                <li>
                  <strong>{t($locale, 'start.step3Title')}</strong>
                  <span>{t($locale, 'start.step3')}</span>
                </li>
              </ol>
              <div class="start-actions">
                <button class="primary" type="button" onclick={newConnection}>
                  <Plus size={16} />{t($locale, 'start.addFirst')}
                </button>
                <button type="button" onclick={openHelp}>
                  <CircleHelp size={15} />{t($locale, 'start.openGuide')}
                </button>
              </div>
            </section>
          {/if}
          <section class="vitals">
            <div class="vital">
              <div class="vital-label">
                {t($locale, 'ov.mcpEndpoint')}<span class="tag">{t($locale, 'ov.tagLocal')}</span>
              </div>
              <div class="endpoint">
                <code>{snapshot.local_endpoint}</code>
                <button
                  class="ov-copy"
                  aria-label={t($locale, 'conn.copyEndpoint')}
                  onclick={() => copy(snapshot!.local_endpoint)}
                >
                  <Copy size={14} />
                </button>
              </div>
            </div>
            <div class="vital">
              <div class="vital-label">{t($locale, 'ov.gateway')}</div>
              <div class="vital-value">
                <span class={['good', { muted: offline }]}>
                  <span class="ov-state-dot"></span>{offline
                    ? t($locale, 'status.offline')
                    : t($locale, 'ov.running')}
                </span>
              </div>
              <div class="vital-sub">{t($locale, 'ov.ownerApi')} {ownerLabel}</div>
              <div class="vital-sub mono">v{snapshot.version}</div>
            </div>
            <div class="vital">
              <div class="vital-label">{t($locale, 'ov.connections')}</div>
              <div class="vital-value">
                {t($locale, 'ov.activeCount', { count: snapshot.agents.length })}
              </div>
              <div class="vital-sub">
                {t($locale, 'ov.inFlightSummary', {
                  a: runningCalls,
                  b: snapshot.concurrency.limits.calls,
                })}
              </div>
            </div>
            <div class="vital">
              <div class="vital-label">{t($locale, 'ov.newTokens')}</div>
              <div class="vital-value">
                {snapshot.policy.readonly
                  ? t($locale, 'ov.readOnly')
                  : t($locale, 'ov.followRules')}
              </div>
              <div class="vital-sub">
                {t($locale, 'ov.approvalWindow')} {t($locale, 'ov.minutes', {
                  count: snapshot.policy.approval_minutes,
                })}
              </div>
            </div>
          </section>
          <div class="ov-main">
            <div>
              <div class="ov-head">
                <h2>{t($locale, 'ov.decisionQueue')}</h2>
                <div class="right">
                  <span class="pending-count"
                    ><span class="dot"></span>{t($locale, 'ov.pending', { count: pending })}</span
                  >
                  <button class="ov-link" onclick={() => navigate('Approvals')}>
                    {t($locale, 'ov.allApprovals')}<ChevronRight size={13} />
                  </button>
                </div>
              </div>
              <div class="ov-dq">
                {#if firstApproval}
                  <article class="request expanded">
                    <div class="req-layout">
                      <div class="req-main">
                        <div class="req-head">
                          <div class="req-title">
                            <span class="tool-glyph">
                              {#if firstApproval.tool === 'write_file'}<FilePenLine size={18} />{:else}<FileCode
                                  size={18}
                                />{/if}
                            </span>
                            <div>
                              <div class="req-name">
                                {toolLabel(firstApproval.tool)}
                                <code class="tool-raw">{firstApproval.tool}</code>
                              </div>
                              <div class="req-meta">
                                <span>{firstApproval.name} #{firstApproval.agent}</span>
                              </div>
                            </div>
                          </div>
                          <div class="req-time">
                            <span class="status pending"
                              ><span class="ov-state-dot"></span>{t($locale, 'appr.pendingTag')}</span
                            >
                            <span class="when">{minutesLeft(firstApproval.expires)}</span>
                          </div>
                        </div>
                        <div class="pathline">
                          <FileCode size={15} /><code>{approvalPath(firstApproval)}</code>
                        </div>
                        <p class="req-summary">{approvalSummary(firstApproval)}</p>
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
                      </div>
                      <div class="req-context">
                        <dl class="ctx-facts">
                          <div class="ctx-fact">
                            <dt>{t($locale, 'ov.agent')}</dt>
                            <dd>{firstApproval.name} #{firstApproval.agent}</dd>
                          </div>
                          <div class="ctx-fact">
                            <dt>{t($locale, 'ov.request')}</dt>
                            <dd class="mono">{firstApproval.id}</dd>
                          </div>
                          <div class="ctx-fact">
                            <dt>{t($locale, 'ov.expiresLabel')}</dt>
                            <dd class="amber">{minutesLeft(firstApproval.expires)}</dd>
                          </div>
                        </dl>
                      </div>
                      <div class="req-actions">
                        <button class="primary" onclick={() => navigate('Approvals')}>
                          {t($locale, 'action.reviewRequest')}
                        </button>
                        <button
                          class="ghost"
                          disabled={busy}
                          onclick={() =>
                            action(
                              'reject',
                              { id: firstApproval.id },
                              t($locale, 'msg.requestRejected'),
                            )}
                        >
                          {t($locale, 'action.reject')}
                        </button>
                        <span class="hint">
                          <Clock size={14} />
                          {t($locale, 'ov.expires', { time: timestamp(firstApproval.expires) })}
                        </span>
                      </div>
                    </div>
                  </article>
                  {#each pendingApprovals.slice(1, 4) as item (item.id)}
                    <article class="request compact">
                      <span class="tool-glyph amber">
                        {#if item.tool === 'write_file'}<FilePenLine size={17} />{:else if item.tool === 'run_task'}<Terminal
                            size={17}
                          />{:else}<FileCode size={17} />{/if}
                      </span>
                      <div class="compact-main">
                        <div class="req-name">
                          {toolLabel(item.tool)} <code class="tool-raw">{item.tool}</code>
                        </div>
                        <div class="req-meta">
                          <span class="path-inline">{approvalPath(item)}</span>
                          <span>{item.name} #{item.agent}</span>
                          <span class="mono">{item.id}</span>
                        </div>
                      </div>
                      <div class="compact-right">
                        <span class="when">{minutesLeft(item.expires)}</span>
                        <button onclick={() => navigate('Approvals')}>{t($locale, 'ov.review')}</button>
                      </div>
                    </article>
                  {/each}
                {:else}
                  <div class="empty">
                    <span class="badge"><ShieldCheck size={21} /></span>
                    <div>
                      <strong>{t($locale, 'ov.emptyApprovals')}</strong>
                      <small>{t($locale, 'ov.emptyApprovalsSub')}</small>
                    </div>
                  </div>
                {/if}
              </div>

              <div class="ov-head resolved-head">
                <h2>{t($locale, 'ov.recentlyResolved')}</h2>
                <div class="right">
                  <button
                    class="ov-link"
                    aria-label={t($locale, 'ov.allActivity')}
                    onclick={() => navigate('Activity')}
                  >
                    {t($locale, 'ov.activity')}<ChevronRight size={13} />
                  </button>
                </div>
              </div>
              <div class="ov-resolved">
                {#each recentRuns as run (run.id)}
                  <div class="ov-res-row">
                    <div>
                      <div class="name">{run.tool}</div>
                      <div class="sub">
                        <span>{run.actor}</span>
                        <span
                          >{run.ms != null ? `${run.ms} ms` : t($locale, 'ov.inProgress')}</span
                        >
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
                      {#if run.outcome === 'ok'}<Check size={13} />{/if}{runOutcomeLabel(
                        run.outcome,
                        $locale,
                      )}
                    </span>
                    <span class="time">{timestamp(run.at)}</span>
                  </div>
                {:else}
                  <div class="ov-res-row">
                    <div>
                      <div class="name">{t($locale, 'ov.noRuns')}</div>
                      <div class="sub">{t($locale, 'ov.noRunsSub')}</div>
                    </div>
                  </div>
                {/each}
              </div>
            </div>
          </div>
        {/if}
        {#if page === 'Connections'}
          <div
            class="segmented connections-tabs"
            role="group"
            aria-label={t($locale, 'conn.tabs')}
          >
            <button
              type="button"
              aria-pressed={connectionTab === 'ai'}
              onclick={() => (connectionTab = 'ai')}
            >
              {t($locale, 'conn.tabAi')}
            </button>
            <button
              type="button"
              aria-pressed={connectionTab === 'advanced'}
              onclick={() => (connectionTab = 'advanced')}
            >
              {t($locale, 'conn.tabAdvanced')}
            </button>
          </div>
          {#if connectionTab === 'ai'}
            <ConnectWeb owner={key} snapshot={snapshot} {refresh} />
          {:else}
            <p class="section-help">{t($locale, 'conn.advancedIntro')}</p>
            <div class="section-head">
              <h2>{t($locale, 'conn.gatewayEndpoint')}</h2>
            </div>
            <section class="gateway-endpoint">
              <div class="endpoint-bar">
                <div class="endpoint">
                  <code>{snapshot.endpoint}</code>
                </div>
                <button type="button" onclick={() => copy(snapshot!.endpoint)}>
                  <Copy size={15} />{t($locale, 'conn.copyEndpoint')}
                </button>
              </div>
              <small class="helper">{t($locale, 'conn.helper')}</small>
              <BuiltinTunnel
                reverse={snapshot.reverse_tunnel}
                {busy}
                connect={(args) =>
                  action('tunnel_connect', args, t($locale, 'msg.tunnelConnected'))}
                reconnect={() =>
                  action('tunnel_connect', {}, t($locale, 'msg.tunnelReconnecting'))}
                disconnect={(forget) =>
                  action(
                    'tunnel_disconnect',
                    { forget },
                    t(
                      $locale,
                      forget ? 'msg.tunnelForgot' : 'msg.tunnelDisconnected',
                    ),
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
                            t($locale, 'msg.tunnelRemoved'),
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
                      t($locale, mode === 'remove' ? 'msg.tunnelRemoved' : 'msg.tunnelSaved'),
                    )}
                />
              {/key}
            </section>
          {/if}
        {/if}
        {#if page === 'Connections' && connectionTab === 'ai'}
          <div class="section-head">
            <h2>{t($locale, 'conn.active')}</h2>
            <small class="mono">{t($locale, 'conn.tokens', { count: snapshot.agents.length })}</small>
          </div>
          <div class="ledger">
            {#each snapshot.agents as a}
              <article class="entry">
                <div class="entry-head">
                  <strong>{a.name} #{a.id}</strong>
                  <span class="tag"
                    >{a.readonly ? t($locale, 'conn.readOnly') : t($locale, 'conn.followRules')}</span
                  >
                  <span class="right entry-end">
                    <span class="tag approved">{t($locale, 'conn.activeTag')}</span>
                    <button
                      class="small"
                      disabled={busy}
                      onclick={() => editConnection(a)}
                    >
                      {t($locale, 'action.edit')}
                    </button>
                    <button
                      disabled={busy}
                      class="danger small"
                      onclick={() =>
                        confirm(t($locale, 'conn.revokeConfirm')) &&
                        action('revoke', { id: a.id }, t($locale, 'msg.tokenRevoked'))}
                    >
                      {t($locale, 'action.revoke')}
                    </button>
                  </span>
                </div>
                {#if snapshot}
                  <div class="entry-meta">
                    {t($locale, 'conn.endpoint')} · <code
                      >{connectionEndpoint(snapshot.endpoint, a.id)}</code
                    >
                    <button
                      type="button"
                      class="link small"
                      disabled={busy}
                      onclick={() => copy(connectionEndpoint(snapshot!.endpoint, a.id))}
                    >
                      {t($locale, 'conn.copyEndpoint')}
                    </button>
                  </div>
                {/if}
                {#if a.scope}<div class="entry-meta">
                    {t($locale, 'conn.scope')} · {[...a.scope.tools, ...a.scope.jobs].join(', ')}
                  </div>{/if}
                <div class="entry-meta">
                  {a.expires
                    ? t($locale, 'ov.expires', { time: timestamp(a.expires) })
                    : t($locale, 'conn.noLease')}
                  {a.readonly
                    ? ' · ' + t($locale, 'conn.readToolsOnly')
                    : ' · ' + t($locale, 'conn.allTools')}
                </div>
              </article>
            {:else}
              <div class="entry">
                <div class="entry-summary">{t($locale, 'conn.noActive')}</div>
              </div>
            {/each}
          </div>
          <small class="page-note">{t($locale, 'conn.pageNote')}</small>
        {/if}

        <div>
          {#if page === 'Approvals' && approvalTab === 'queue'}
            <div class={['notice', 'amber', { muted: !pending }]}>
              <span>
                <strong>{t($locale, 'appr.pendingNotice', { count: pending })}</strong>
                {t($locale, 'appr.noticeRest')}
              </span>
            </div>
            <div class="section-head">
              <h2>{t($locale, 'appr.queue')}</h2>
              <small class="mono">{t($locale, 'appr.live')}</small>
            </div>
            <div class="ledger">
              {#each snapshot.approvals as a (a.id)}
                <article class={['entry', { pending: a.state === 'pending', approved: a.state !== 'pending' }]}>
                  <div class="entry-head">
                    <strong>{toolLabel(a.tool)}</strong>
                    <code class="tool-raw">{a.tool}</code>
                    {#if a.state === 'pending'}
                      <span class="tag pending">{t($locale, 'appr.pendingTag')}</span>
                    {:else}
                      <span class={['tag', a.state === 'rejected' ? 'denied' : 'approved']}>
                        {a.state === 'rejected'
                          ? t($locale, 'appr.rejectedTag')
                          : t($locale, 'appr.approvedTag')}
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
                        {channelLabel(channel, $locale)} · {t(
                          $locale,
                          status === 'sent'
                            ? 'delivery.accepted'
                            : status === 'failed'
                              ? 'delivery.failed'
                              : 'delivery.queued',
                        )}
                      </small>
                    {/each}
                    <div class="entry-actions">
                      <button
                        class="danger"
                        disabled={busy}
                        onclick={() =>
                          action('reject', { id: a.id }, t($locale, 'msg.requestRejected'))}
                      >
                        {t($locale, 'action.reject')}
                      </button>
                      <button
                        class="primary"
                        disabled={busy}
                        onclick={() =>
                          action('approve', { id: a.id }, t($locale, 'msg.approvedResume'))}
                      >
                        <Check size={16} /> {t($locale, 'action.approveOnce')}
                      </button>
                    </div>
                  {:else}
                    <small>
                      {a.state === 'rejected'
                        ? t($locale, 'appr.rejectedNote')
                        : t($locale, 'appr.approvedNote')}
                    </small>
                  {/if}
                </article>
              {:else}
                <div class="empty entry-empty">
                  <span class="badge"><ShieldCheck size={21} /></span>
                  <div>
                    <strong>{t($locale, 'appr.empty')}</strong><small>{t($locale, 'appr.emptySub')}</small>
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
                action('channel_test', { channel }, t($locale, 'msg.channelTestSent'))}
            />
          {/if}
          {#if page === 'Policies' && policyTab === 'rules'}
            <form
              onsubmit={preventDefault(() =>
                action('policy', draft, t($locale, 'msg.policySaved')))}
            >
              <div class="section-head">
                <h2>{t($locale, 'pol.defaults')}</h2>
                <button type="button" onclick={resetPolicy}>
                  {t($locale, 'action.discardEdits')}
                </button>
              </div>
              <section>
                <p class="section-help">{t($locale, 'pol.defaultsHelp')}</p>
                <div class="fields">
                  <label>
                    {t($locale, 'conn.lifetime')}<select bind:value={draft.no_lease}>
                      <option value={false}>{t($locale, 'conn.timedLease')}</option><option
                        value={true}
                        >{t($locale, 'conn.noLeaseOption')}</option
                      >
                    </select>
                  </label>
                  <label>
                    {t($locale, 'conn.access')}<select bind:value={draft.readonly}>
                      <option value={true}>{t($locale, 'conn.readOnly')}</option><option
                        value={false}
                        >{t($locale, 'conn.followRules')}</option
                      >
                    </select>
                  </label>
                  {#if !draft.no_lease}<label>
                      {t($locale, 'conn.leaseIn')}<input
                        type="number"
                        required
                        min="1"
                        max="1440"
                        bind:value={draft.lease_minutes}
                      /><small>{t($locale, 'pol.leaseHelp')}</small>
                    </label>{/if}
                  <label>
                    {t($locale, 'pol.approvalIn')}<input
                      type="number"
                      required
                      min="1"
                      max="60"
                      bind:value={draft.approval_minutes}
                    /><small>{t($locale, 'pol.approvalHelp')}</small>
                  </label>
                </div>
              </section>
              <div class="section-head">
                <h2>{t($locale, 'pol.toolPermissions')}</h2>
                <span class="tag pending">
                  {draft.rules.write_file === 'ask' || draft.rules.run_task === 'ask'
                    ? t($locale, 'pol.askOnWrites')
                    : t($locale, 'pol.customRules')}
                </span>
              </div>
              <section>
                <p class="section-help">
                  <strong>{t($locale, 'pol.ruleAllow')}</strong> {t($locale, 'pol.allowRuns')}
                  <strong>{t($locale, 'pol.ruleAsk')}</strong> {t($locale, 'pol.askWaits')}
                  <strong>{t($locale, 'pol.ruleDeny')}</strong> {t($locale, 'pol.denyBlocks')}
                  {t($locale, 'pol.rulesRest')}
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
                <small>{t($locale, 'pol.saveNote')}</small>
                <button
                  class="primary"
                  disabled={busy || !changed || base !== JSON.stringify(snapshot.policy)}
                >
                  {t($locale, 'action.savePolicy')}
                </button>
              </div>
              {#if changed && base !== JSON.stringify(snapshot.policy)}<p>
                  {t($locale, 'pol.changedElsewhere')}
                </p>{/if}
            </form>
          {/if}
          {#if page === 'Policies' && policyTab === 'concurrency'}
            {#key JSON.stringify(snapshot.concurrency.limits)}
              <Concurrency {snapshot} {action} {busy} />
            {/key}
          {/if}
          {#if page === 'Settings'}
            <div class="section-head"><h2>{t($locale, 'settings.desktopApp')}</h2></div>
            <section class="settings-panel">
              <div class="ledger">
                <div class="entry">
                  <div class="entry-head">
                    <strong
                      >{desktop
                        ? t($locale, 'settings.ownerLoaded')
                        : t($locale, 'settings.ownerTab')}</strong
                    >
                    <span class="tag approved">{t($locale, 'settings.verified')}</span>
                  </div>
                  <div class="entry-meta">
                    {desktop
                      ? (desktopHome ? desktopHome + '/admin.key' : '~/.anywheremcp/admin.key') +
                        ' · ' +
                        t($locale, 'settings.keyLocal')
                      : t($locale, 'settings.keyEntered') +
                        ' · ' +
                        t($locale, 'settings.keyLocal')}
                  </div>
                </div>
                <div class="entry">
                  <div class="entry-head">
                    <strong>{t($locale, 'settings.gatewayAttached')}</strong
                    ><span class="tag">{t($locale, 'settings.local')}</span>
                  </div>
                  <div class="entry-meta">
                    {snapshot.workspace} · v{snapshot.version} · MCP {endpointHost(
                      snapshot.local_endpoint,
                    )} · Owner API {ownerLabel}
                  </div>
                </div>
                {#if desktop}
                  <div class="entry">
                    <div class="entry-head">
                      <strong>{t($locale, 'settings.keepTray')}</strong>
                      <span class="tag approved">{t($locale, 'settings.on')}</span>
                    </div>
                    <div class="entry-meta">{t($locale, 'settings.trayHelp')}</div>
                  </div>
                {:else}
                  <div class="entry">
                    <div class="entry-head">
                      <strong>{t($locale, 'settings.desktopFeatures')}</strong
                      ><span class="tag">{t($locale, 'settings.browserConsole')}</span>
                    </div>
                    <div class="entry-meta">{t($locale, 'settings.browserHelp')}</div>
                  </div>
                {/if}
              </div>
            </section>
            {#if snapshot.release}
              <div class="section-head">
                <h2>{t($locale, 'settings.versionUpdates')}</h2>
              </div>
              <section class="settings-panel">
                <div class="ledger">
                  <div class="entry">
                    <div class="entry-head">
                      <strong>{t($locale, 'settings.currentVersion')}</strong>
                      <span class="tag approved">v{snapshot.version}</span>
                    </div>
                    <div class="entry-meta">
                      {t($locale, 'settings.build')} · {snapshot.release.commit === 'local'
                        ? t($locale, 'settings.localBuild')
                        : snapshot.release.commit.slice(0, 8)} · {t(
                        $locale,
                        'settings.updateCheckUnavailable',
                      )}
                    </div>
                  </div>
                  <div class="entry">
                    <div class="entry-head">
                      <strong>{t($locale, 'settings.releaseCheck')}</strong>
                      <span class="right entry-end">
                        <button
                          type="button"
                          class="small"
                          disabled={updateBusy}
                          onclick={checkUpdates}
                        >
                          {updateBusy
                            ? t($locale, 'settings.checkingUpdates')
                            : t($locale, 'settings.checkUpdates')}
                        </button>
                      </span>
                    </div>
                    {#if updateError}
                      <div class="entry-meta danger" role="alert">{updateError}</div>
                    {/if}
                    {#if updateResult}
                      <div class="entry-meta" role="status">
                        {updateResult.update_available
                          ? t($locale, 'settings.updateAvailable', {
                              version: updateResult.latest,
                            })
                          : t($locale, 'settings.upToDate', { version: updateResult.latest })}
                      </div>
                      {#if updateResult.update_available && updateResult.release_url}
                        <div class="entry-meta">
                          <code>{updateResult.release_url}</code>
                          <button
                            type="button"
                            class="link small"
                            onclick={() => copy(updateResult!.release_url || '')}
                          >
                            {t($locale, 'settings.copyReleaseLink')}
                          </button>
                        </div>
                      {/if}
                    {/if}
                  </div>
                  <div class="entry">
                    <div class="entry-head">
                      <strong>{t($locale, 'settings.whatsNew')}</strong>
                    </div>
                    {#if snapshot.release.notes.length}
                      <ul class="release-notes">
                        {#each snapshot.release.notes as note}
                          <li>{note}</li>
                        {/each}
                      </ul>
                    {:else}
                      <div class="entry-meta">{t($locale, 'settings.noReleaseNotes')}</div>
                    {/if}
                  </div>
                </div>
              </section>
            {/if}
            <div class="section-head"><h2>{t($locale, 'settings.appearance')}</h2></div>
            <section class="settings-panel">
              <div class="ledger">
                <div class="entry appearance-row">
                  <strong>{t($locale, 'settings.theme')}</strong>
                  <div class="segmented" role="group" aria-label={t($locale, 'settings.theme')}>
                    {#each themeOptions as option}
                      <button
                        type="button"
                        aria-pressed={appearance === option.id}
                        onclick={() => setAppearance(option.id)}
                      >
                        {t($locale, option.label)}
                      </button>
                    {/each}
                  </div>
                  <small>{t($locale, 'settings.themeHelp')}</small>
                </div>
                <div class="entry appearance-row">
                  <strong>{t($locale, 'settings.language')}</strong>
                  <div
                    class="segmented"
                    role="group"
                    aria-label={t($locale, 'settings.language')}
                  >
                    {#each LOCALES as option}
                      <button
                        type="button"
                        aria-pressed={$locale === option.id}
                        onclick={() => setLocale(option.id)}
                      >
                        {option.label}
                      </button>
                    {/each}
                  </div>
                  <small>{t($locale, 'settings.languageHelp')}</small>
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
            <Models
              owner={key}
              ai={snapshot.ai}
              hardware={snapshot.hardware}
              {refresh}
              {navigate}
            />
          {/if}
          {#if page === 'Workflows'}
            <Workflows {snapshot} owner={key} {refresh} />
            <div class="section-head">
              <h2>{t($locale, 'jobs.title')}</h2>
              <small class="mono"
                >{t($locale, 'jobs.count', { count: Object.keys(snapshot.jobs).length })}</small
              >
            </div>
            <p class="section-help">{t($locale, 'jobs.help')}</p>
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
                      ? t($locale, 'jobs.docker', { memory: job.container.memory_mib })
                      : t($locale, 'jobs.runs', { tool: job.tool })}
                    {job.workflow_only ? ' · ' + t($locale, 'jobs.workflowOnly') : ''}
                  </div>
                  {#if job.container}<small><code>{job.container.image}</code></small>{/if}
                  <pre class="command">{job.connector
                      ? JSON.stringify(job.connector)
                      : [job.program, ...job.args].join(' ')}</pre>
                </article>
              {:else}
                <div class="entry">
                  <div class="entry-summary">{t($locale, 'jobs.empty')}</div>
                </div>
              {/each}
            </div>
            <JobHelper owner={key} />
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
              <h2>{t($locale, 'act.events')}</h2>
              <small class="mono"
                >{t($locale, 'act.recorded', { count: snapshot.events.length })}</small
              >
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
                  <div class="entry-summary">{t($locale, 'act.empty')}</div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </main>
    </div>
  </div>
  {#if issuing || issued || editing !== null}
    <button class="drawer-backdrop" type="button" aria-label="Close dialog" onclick={closeDrawer}></button>
    <div class="drawer" role="dialog" aria-modal="true" aria-labelledby="drawer-title">
      {#if issuing || editing !== null}
        <div class="drawer-head">
          <div>
            <small class="kicker">{t($locale, 'page.connections')}</small>
            <h2 id="drawer-title">
              {t($locale, editing !== null ? 'conn.editTitle' : 'conn.newTitle')}
            </h2>
          </div>
          <button
            class="icon"
            type="button"
            aria-label="Close"
            onclick={() => {
              if (editing !== null) editing = null
              else issuing = false
            }}
          >
            <X size={18} />
          </button>
        </div>
        <p class="drawer-help">
          {t($locale, editing !== null ? 'conn.editHelp' : 'conn.newHelp')}
        </p>
        <form
          bind:this={formEl}
          onsubmit={preventDefault(async () => {
            if (editing !== null) {
              const ok = await action(
                'connection_update',
                {
                  id: editing,
                  name,
                  readonly,
                  no_lease: unlimited,
                  minutes: unlimited ? null : duration,
                  scope: limited ? { tools: grants, jobs } : null,
                },
                t($locale, 'msg.connectionUpdated'),
              )
              if (ok) editing = null
              return ok
            }
            return action(
              'issue',
              {
                name,
                readonly,
                no_lease: unlimited,
                minutes: unlimited ? null : duration,
                scope: limited ? { tools: grants, jobs } : null,
              },
              t($locale, 'msg.connectionCreated'),
            )
          })}
        >
          <label>
            {t($locale, 'conn.agentName')}<input
              required
              maxlength="48"
              placeholder="Coding assistant"
              bind:value={name}
            />
            <small>{t($locale, 'conn.agentNameHelp')}</small>
          </label>
          <div class="fields two">
            <label>
              {t($locale, 'conn.access')}<select bind:value={readonly}>
                <option value={true}>{t($locale, 'conn.readOnly')}</option><option value={false}
                  >{t($locale, 'conn.followRules')}</option
                >
              </select>
              <small>{t($locale, 'conn.accessHelp')}</small>
            </label>
            <label>
              {t($locale, 'conn.lifetime')}<select bind:value={unlimited}>
                <option value={false}>{t($locale, 'conn.timedLease')}</option><option value={true}
                  >{t($locale, 'conn.noLeaseOption')}</option
                >
              </select>
              <small>{t($locale, 'conn.lifetimeHelp')}</small>
            </label>
          </div>
          {#if !unlimited}
            <label>
              {t($locale, 'conn.leaseIn')}<input
                type="number"
                required
                min="1"
                max="1440"
                bind:value={duration}
              />
              <small>{t($locale, 'conn.leaseHelp')}</small>
            </label>
          {/if}
          <label class="check-line">
            <input type="checkbox" bind:checked={limited} />
            <span>
              <strong>{t($locale, 'conn.limitTools')}</strong>
              <small>{t($locale, 'conn.limitToolsHelp')}</small>
            </span>
          </label>
          {#if limited}
            <p class="drawer-help">{t($locale, 'conn.limitHelp')}</p>
            <div class="check-grid">
              {#each Object.keys(snapshot.policy.rules).filter((t) => !['run_task', 'browser_snapshot', 'connector_call'].includes(t)) as tool}
                <label class="check-item">
                  <input type="checkbox" value={tool} bind:group={grants} /><code>{tool}</code>
                </label>
              {/each}
              {#each Object.keys(snapshot.jobs).filter((id) => !snapshot!.jobs[id].workflow_only) as job}
                <label class="check-item">
                  <input type="checkbox" value={job} bind:group={jobs} /><span
                    >{t($locale, 'conn.jobLabel', { name: job })}</span
                  >
                </label>
              {/each}
            </div>
          {/if}
          {#if editing !== null}
            <div class="notice drawer-note">{t($locale, 'conn.editNotice')}</div>
          {:else}
            <div class="notice amber drawer-note">{t($locale, 'conn.tokenNotice')}</div>
          {/if}
          <div class="drawer-actions">
            <button
              type="button"
              onclick={() => {
                if (editing !== null) editing = null
                else issuing = false
              }}
            >
              {t($locale, 'action.cancel')}
            </button>
            <button class="primary" disabled={busy || (limited && !grants.length && !jobs.length)}>
              {t($locale, editing !== null ? 'action.saveChanges' : 'action.createToken')}
            </button>
          </div>
        </form>
      {:else}
        <div class="drawer-head">
          <div>
            <small class="kicker">{t($locale, 'page.connections')}</small>
            <h2 id="drawer-title">{t($locale, 'conn.copyNow')}</h2>
          </div>
          <button
            class="icon"
            type="button"
            aria-label="Close"
            onclick={() => {
              issued = ''
              revealTest = null
            }}
          >
            <X size={18} />
          </button>
        </div>
        <p class="drawer-help">{t($locale, 'conn.copyNowHelp')}</p>
        <small class="reveal-label">{t($locale, 'conn.mcpAddress')}</small>
        <div class="endpoint reveal">
          <code>{snapshot.endpoint}</code>
          <button
            aria-label={t($locale, 'conn.copyAddress')}
            class="icon"
            onclick={() => copy(snapshot!.endpoint)}
          >
            <Copy size={16} />
          </button>
        </div>
        <small class="reveal-label">{t($locale, 'conn.connectionToken')}</small>
        <div class="endpoint reveal">
          <code>{issued}</code>
          <button
            aria-label={t($locale, 'conn.copyToken')}
            class="icon"
            onclick={() => copy(issued)}
          >
            <Copy size={16} />
          </button>
        </div>
        <small class="drawer-help">{t($locale, 'conn.tokenHelp')}</small>
        <div class="connection-test">
          <button type="button" onclick={testConnection} disabled={busy}>
            {busy ? t($locale, 'action.testingConnection') : t($locale, 'action.testConnection')}
          </button>
          <small>{t($locale, 'conn.testHelp')}</small>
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
            {t($locale, 'action.done')}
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
