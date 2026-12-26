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
  import { onMount } from 'svelte'
  import Octagon from '@lucide/svelte/icons/octagon-x'
  import Activity from '@lucide/svelte/icons/activity'
  import Boxes from '@lucide/svelte/icons/boxes'
  import Check from '@lucide/svelte/icons/check'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import Copy from '@lucide/svelte/icons/copy'
  import Database from '@lucide/svelte/icons/database'
  import GatewayArt from './GatewayArt.svelte'
  import History from './History.svelte'
  import ChangePreview from './ChangePreview.svelte'
  import Workflows from './Workflows.svelte'
  import Concurrency from './Concurrency.svelte'
  import Tunnel from './Tunnel.svelte'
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
  import Sun from '@lucide/svelte/icons/sun'
  import X from '@lucide/svelte/icons/x'
  import Terminal from '@lucide/svelte/icons/terminal'
  import { request, timestamp, type Snapshot, type Policy } from './api'
  const pages = [
    { label: 'Overview', icon: LayoutDashboard },
    { label: 'Connections', icon: Monitor },
    { label: 'Approvals', icon: ShieldCheck },
    { label: 'Policies', icon: SlidersHorizontal },
    { label: 'Memory', icon: Database },
    { label: 'Models', icon: Cpu },
    { label: 'Chat', icon: MessageSquare },
    { label: 'Jobs', icon: Boxes },
    { label: 'Activity', icon: Activity },
  ]
  let key = $state(''),
    page = $state('Overview'),
    message = $state(''),
    error = $state(''),
    busy = $state(false),
    offline = $state(false)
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
  let dark = $state(localStorage.getItem('appearance') === 'dark')
  let issuing = $state(false),
    name = $state(''),
    readonly = $state(true),
    unlimited = $state(false),
    duration = $state(60),
    issued = $state('')
  let limited = $state(false),
    grants = $state<string[]>([]),
    jobs = $state<string[]>([])
  let revision = 0
  let pending = $derived(snapshot?.approvals.filter((x) => x.state === 'pending').length || 0)
  let changed = $derived(!!base && JSON.stringify(draft) !== base)
  $effect(() => {
    document.documentElement.dataset.mode = dark ? 'dark' : 'light'
  })
  function resetPolicy() {
    if (snapshot) {
      draft = $state.snapshot(snapshot.policy)
      base = JSON.stringify(draft)
    }
  }
  function navigate(next: string) {
    if (page === 'Policies' && changed && !confirm('Discard unsaved policy changes?')) return
    page = next
    issuing = false
    issued = error = message = ''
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
      if (!changed) resetPolicy()
    } catch (e) {
      if (seq !== revision) return
      offline = true
      error = (e as Error).message
    }
  }
  onMount(() => {
    const timer = setInterval(() => {
      if (snapshot && !busy && !document.hidden) void refresh()
    }, 4000)
    return () => clearInterval(timer)
  })
  function newConnection() {
    if (!snapshot) return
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
  async function action(op: string, args: unknown, success: string) {
    if (busy) return
    busy = true
    error = message = ''
    try {
      const result = await request<{ token?: string }>(key, op, args)
      if (op === 'issue') {
        issued = result.token || ''
        issuing = false
      }
      if (op === 'policy') base = JSON.stringify(draft)
      message = success
      await refresh()
    } catch (e) {
      error = (e as Error).message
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

{#snippet brand()}
  <div class="brand">
    <svg width="32" height="32" viewBox="0 0 32 32" aria-hidden="true">
      <path d="M1 27 14 4h6L7 27Zm11 0 9-16 10 16h-7l-3-5-3 5Z" fill="#ff8046" />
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
        Run this command on the gateway host to get the owner key. Without a terminal, open the
        <code>admin.key</code> file in the private state directory (default
        <code>~/.anywheremcp</code>) created by <code>init</code> and copy its single line.
      </p>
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
    </div>
  </main>
{:else}
  <div class="shell">
    <aside>
      {@render brand()}
      <div class="instance">
        <span class={['dot', { muted: offline || snapshot.policy.paused }]}></span>{offline
          ? 'Offline'
          : snapshot.locked
            ? 'Emergency lock'
            : snapshot.policy.paused
              ? 'Access paused'
              : 'Gateway running'}
      </div>
      <nav>
        {#each pages as item, index}
          {#if [0, 4, 7].includes(index)}
            <span class="group">
              {index === 0 ? 'Gateway' : index === 4 ? 'Workspace' : 'System'}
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
      <footer>Local console <code>v{snapshot.version}</code></footer>
    </aside>
    <div class="body">
      <header>
        <div class="crumb">
          <Boxes size={18} /><strong>{snapshot.workspace}</strong><ChevronRight size={14} />{page}
        </div>
        <button class="icon" aria-label="Refresh" onclick={refresh}><RefreshCw size={16} /></button>
        <button
          class="icon"
          aria-label="Toggle theme"
          onclick={() => {
            dark = !dark
            localStorage.setItem('appearance', dark ? 'dark' : 'light')
          }}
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
          <h1>{page}</h1>
          {#if page === 'Overview'}
            <button disabled={busy || snapshot.locked} onclick={pause}>
              {#if snapshot.policy.paused}<Play size={15} /> Resume{:else}<Pause size={15} /> Pause access{/if}
            </button>
          {/if}
          {#if ['Overview', 'Connections'].includes(page) && !issuing && !issued}
            <button class="primary" disabled={snapshot.policy.paused} onclick={newConnection}>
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
          <section class="gateway">
            <div class="gateway-main">
              <span class="group">Streamable HTTP</span>
              <h2>MCP endpoint</h2>
              <div class="endpoint">
                <code>{snapshot.endpoint}</code>
                <button
                  class="icon"
                  aria-label="Copy endpoint"
                  onclick={() => copy(snapshot!.endpoint)}
                >
                  <Copy size={16} />
                </button>
              </div>
              <small>Use an agent token as the Bearer credential in your MCP client.</small>
            </div>
            <div class="schematic"><GatewayArt /></div>
            <div class="metrics">
              {#each [{ page: 'Connections', name: 'Active tokens', value: snapshot.agents.length }, { page: 'Approvals', name: 'Awaiting review', value: pending }, { page: 'Memory', name: 'Memory entries', value: snapshot.ai.total }] as item}
                <button onclick={() => navigate(item.page)}>
                  <strong>{item.value}</strong>{item.name}<ChevronRight size={15} />
                </button>
              {/each}
            </div>
          </section>
        {/if}
        {#if page === 'Connections'}
          <section>
            <h2>MCP endpoint</h2>
            <div class="endpoint">
              <code>{snapshot.endpoint}</code><button
                aria-label="Copy endpoint"
                class="icon"
                onclick={() => copy(snapshot!.endpoint)}
              >
                <Copy size={16} />
              </button>
            </div>
            <small>Streamable HTTP · Send the agent token as a Bearer header.</small>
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
          {#if issuing}
            <section>
              <h2>New connection</h2>
              <form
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
                <div class="fields">
                  <label>
                    Agent name<input
                      required
                      maxlength="48"
                      placeholder="Coding assistant"
                      bind:value={name}
                    />
                  </label>
                  <label>
                    Access<select bind:value={readonly}>
                      <option value={true}>Read only</option><option value={false}>
                        Follow tool rules
                      </option>
                    </select>
                  </label>
                  <label>
                    Lifetime<select bind:value={unlimited}>
                      <option value={false}>Timed lease</option><option value={true}>
                        No lease · until revoked
                      </option>
                    </select>
                  </label>
                  {#if !unlimited}<label>
                      Lease in minutes<input
                        type="number"
                        required
                        min="1"
                        max="1440"
                        bind:value={duration}
                      />
                    </label>{/if}
                </div>
                <label class="inline">
                  <input type="checkbox" bind:checked={limited} />Limit this connection to selected
                  tools
                </label>
                {#if limited}
                  <p>
                    Choose tools and individual jobs. Read-only restrictions and global tool rules
                    still apply.
                  </p>
                  <div class="fields">
                    {#each Object.keys(snapshot.policy.rules).filter((t) => !['run_task', 'browser_snapshot', 'connector_call'].includes(t)) as tool}
                      <label class="inline">
                        <input type="checkbox" value={tool} bind:group={grants} /><code>
                          {tool}
                        </code>
                      </label>
                    {/each}
                    {#each Object.keys(snapshot.jobs).filter((id) => !snapshot!.jobs[id].workflow_only) as job}
                      <label class="inline">
                        <input type="checkbox" value={job} bind:group={jobs} />Job · {job}
                      </label>
                    {/each}
                  </div>
                {/if}
                {#if unlimited}<p>
                    This token stays valid after restarts. Revoke it when the agent no longer needs
                    access.
                  </p>{/if}
                <div class="actions">
                  <button type="button" onclick={() => (issuing = false)}>Cancel</button><button
                    class="primary"
                    disabled={busy || (limited && !grants.length && !jobs.length)}
                  >
                    Create token
                  </button>
                </div>
              </form>
            </section>
          {:else if issued}
            <section>
              <h2>Copy this token now</h2>
              <p>You won't be able to retrieve it again.</p>
              <div class="endpoint">
                <code>{issued}</code><button
                  aria-label="Copy token"
                  class="icon"
                  onclick={() => copy(issued)}
                >
                  <Copy size={16} />
                </button>
              </div>
              <button onclick={() => (issued = '')}>Done</button>
            </section>
          {/if}
          <section>
            <h2>Active tokens</h2>
            {#each snapshot.agents as a}
              <div class="row">
                <Monitor size={18} />
                <div class="grow">
                  <strong>{a.name} #{a.id}</strong>
                  {#if a.scope}<small>
                      Scope · {[...a.scope.tools, ...a.scope.jobs].join(', ')}
                    </small>{/if}
                  <small>
                    {a.readonly ? 'Read only' : 'Tool rules'} · {a.expires
                      ? 'Expires ' + timestamp(a.expires)
                      : 'No lease · until revoked'}
                  </small>
                </div>
                <button
                  disabled={busy}
                  class="danger"
                  onclick={() =>
                    confirm('Revoke this token and cancel its approvals?') &&
                    action('revoke', { id: a.id }, 'Token revoked.')}
                >
                  Revoke
                </button>
              </div>
            {:else}<p>No active tokens. Add a connection to grant an agent access.</p>{/each}
          </section>
        {/if}

        <div class={{ overview: page === 'Overview' }}>
          {#if ['Overview', 'Approvals'].includes(page)}
            <section>
              <div class="split">
                <h2>Approval queue</h2>
                <small>{pending} pending</small>
              </div>
              {#each snapshot.approvals as a (a.id)}
                <article>
                  <div class="split">
                    <strong>{a.tool}</strong><small>Expires {timestamp(a.expires)}</small>
                  </div>
                  <small>{a.name} #{a.agent} · {a.id}</small>
                  {#if a.tool === 'write_file' && a.state === 'pending'}
                    <ChangePreview owner={key} id={a.id} path={a.args.path} />
                    <details>
                      <summary>Request arguments</summary>
                      <pre>{JSON.stringify(a.args, null, 2)}</pre>
                    </details>
                  {:else}
                    <pre>{JSON.stringify(a.args, null, 2)}</pre>
                  {/if}
                  {#each Object.entries(a.deliveries) as [channel, status]}
                    <small class={{ danger: status === 'failed' }}>
                      {channel === 'telegram' ? 'Telegram' : 'WhatsApp'} · {status === 'sent'
                        ? 'Accepted by provider'
                        : status === 'failed'
                          ? 'Delivery failed. Review here.'
                          : 'Queued'}
                    </small>
                  {/each}
                  {#if a.state === 'pending'}
                    <div class="actions">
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
                  {:else}<small>Approved · Waiting for the agent to resume</small>{/if}
                </article>
              {:else}
                <div class="empty">
                  <span class="badge"><ShieldCheck size={21} /></span>
                  <div>
                    <strong>Nothing to review</strong><small>
                      Requests that need your approval will appear here.
                    </small>
                  </div>
                </div>
              {/each}
            </section>
          {/if}
          {#if page === 'Approvals'}
            <ChannelSettings
              channels={snapshot.channels}
              {busy}
              update={(channel, enabled) => action('channels', { channel, enabled }, '')}
            />
          {/if}
          {#if page === 'Policies'}
            {#key JSON.stringify(snapshot.concurrency.limits)}
              <Concurrency {snapshot} {action} {busy} />
            {/key}
            <form onsubmit={preventDefault(() => action('policy', draft, 'Policy saved.'))}>
              <section>
                <div class="split">
                  <h2>Connection defaults</h2>
                  <button type="button" onclick={resetPolicy}>Discard edits</button>
                </div>
                <p>
                  These defaults apply to new connections. You can override them when issuing a
                  token.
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
                      />
                    </label>{/if}
                  <label>
                    Approval in minutes<input
                      type="number"
                      required
                      min="1"
                      max="60"
                      bind:value={draft.approval_minutes}
                    />
                  </label>
                </div>
              </section>
              <section>
                <h2>Tool permissions</h2>
                <p>Rules apply to all tokens. Read-only tokens can never write or start jobs.</p>
                {#each Object.keys(draft.rules) as tool}
                  <div class="row">
                    <code class="grow">{tool}</code><select
                      aria-label={tool}
                      bind:value={draft.rules[tool]}
                    >
                      <option value="allow">Allow</option><option value="ask">Ask</option><option
                        value="deny"
                      >
                        Deny
                      </option>
                    </select>
                  </div>
                {/each}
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
          {#if page === 'Memory'}
            <Memory owner={key} ai={snapshot.ai} recent={snapshot.memory} {refresh} {navigate} />
          {/if}
          {#if page === 'Models'}
            <Models owner={key} ai={snapshot.ai} {refresh} {navigate} />
          {/if}
          {#if page === 'Jobs'}
            {#if snapshot.desktop && !snapshot.locked}<Desktop
                owner={key}
                program={snapshot.desktop}
              />{/if}
            <Connectors {snapshot} {action} {busy} />
            <Workflows {snapshot} owner={key} {refresh} />
            <section>
              <h2>Registered jobs</h2>
              <p>
                Define fixed commands in jobs.toml in the state directory. Restart the gateway to
                load changes.
              </p>
              {#each Object.entries(snapshot.jobs) as [id, job]}
                <article>
                  <strong>{id}</strong><small>
                    {job.tool} · {job.seconds}s timeout · {snapshot.policy.rules[job.tool]}
                    {job.workflow_only ? '· Workflow only' : ''}
                    {#if job.container}
                      · Isolated Docker job · {job.container.memory_mib} MiB per process{/if}
                  </small>
                  {#if job.container}<small><code>{job.container.image}</code></small>{/if}
                  <pre>{JSON.stringify(job.connector || [job.program, ...job.args], null, 2)}</pre>
                </article>
              {:else}<div class="empty"><Boxes size={22} />No jobs registered.</div>{/each}
            </section>
          {/if}
          <div class="chat-tab" hidden={page !== 'Chat'}>
            {#key JSON.stringify(snapshot.ai.settings.chat)}
              <Chat owner={key} ai={snapshot.ai} {refresh} {navigate} />
            {/key}
          </div>
          {#if page === 'Activity'}
            <History history={snapshot.history} events={snapshot.events} {busy} {action} />
          {/if}
          {#if ['Overview', 'Activity'].includes(page)}
            <section>
              <div class="split">
                <h2>{page === 'Overview' ? 'Recent activity' : 'Last 100 events'}</h2>
                {#if page === 'Overview'}<button class="link" onclick={() => navigate('Activity')}>
                    View all <ChevronRight size={14} />
                  </button>{/if}
              </div>
              {#each snapshot.events.slice(0, page === 'Overview' ? 5 : 100) as event}
                <div class="row">
                  <span
                    class={[
                      'event-mark',
                      { failed: ['failed', 'denied', 'rejected'].includes(event.outcome) },
                    ]}
                  ></span>
                  <div class="grow">
                    <code>{event.operation}</code><small>
                      {event.actor} · {timestamp(event.at)}
                    </small>
                  </div>
                  <span class="tag">{event.outcome}</span>
                </div>
              {:else}<p>Issue a token or call a tool to see events here.</p>{/each}
            </section>
          {/if}
        </div>
      </main>
    </div>
  </div>
{/if}
