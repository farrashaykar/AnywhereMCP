<script lang="ts">
  import { untrack } from 'svelte'
  import { request, type Snapshot } from './api'
  import { connectionEndpoint } from './endpoints'
  import { locale, t, type MessageKey } from './i18n'

  let {
    owner,
    snapshot,
    refresh,
  }: {
    owner: string
    snapshot: Snapshot
    refresh: () => Promise<void>
  } = $props()

  type Agent = { id: number; token: string; name: string }
  type EndpointCheck = {
    ok: boolean
    checks: { name: string; ok: boolean; status: number | null; message: string }[]
  }

  const checkNames: Record<string, MessageKey> = {
    reachable: 'cw.checkReachable',
    token: 'cw.checkToken',
    owner_api: 'cw.checkOwner',
    oauth_metadata: 'cw.checkOauth',
  }
  const MANAGED_KEY = 'anywheremcp.managedAgents'
  function readManagedIds(): number[] {
    try {
      const parsed = JSON.parse(localStorage.getItem(MANAGED_KEY) || '[]')
      return Array.isArray(parsed)
        ? parsed.filter((item): item is number => typeof item === 'number')
        : []
    } catch {
      return []
    }
  }
  function storeManagedIds(ids: number[]) {
    try {
      localStorage.setItem(MANAGED_KEY, JSON.stringify(ids))
    } catch {
      // Storage is optional; the current panel still keeps the ids in memory.
    }
  }

  let agent = $state<Agent | null>(null)
  let busy = $state(false)
  let error = $state('')
  let info = $state('')
  let copied = $state('')
  let result = $state<EndpointCheck | null>(null)

  let host = $state('')
  let email = $state('')
  let invite = $state('')
  let advancedOpen = $state(false)
  let relaySetupOpen = $state(false)
  let oauthIssuer = $state(untrack(() => snapshot.oauth?.issuer ?? ''))
  let oauthIntrospection = $state('')
  let oauthUser = $state('')
  let oauthPassword = $state('')
  let oauthSubject = $state(untrack(() => snapshot.oauth?.subject ?? ''))
  let oauthClientId = $state(untrack(() => snapshot.oauth?.client_id ?? ''))

  let quick = $derived(snapshot.quick_tunnel)
  let relay = $derived(snapshot.reverse_tunnel)
  let providerChoice = $state(
    untrack(() =>
      snapshot.reverse_tunnel.configured && !snapshot.quick_tunnel.configured
        ? 'relay'
        : snapshot.quick_tunnel.provider || 'cloudflare',
    ),
  )
  const providerLabels: Record<string, MessageKey> = {
    cloudflare: 'qa.providerCloudflare',
    localhostrun: 'qa.providerLocalhostRun',
    pinggy: 'qa.providerPinggy',
    relay: 'qa.providerRelay',
  }
  const providerNotes: Record<string, MessageKey> = {
    cloudflare: 'qa.autoNote',
    localhostrun: 'qa.noteLocalhostRun',
    pinggy: 'qa.notePinggy',
    relay: 'qa.noteRelay',
  }
  const providerBadges: Record<string, MessageKey> = {
    cloudflare: 'qa.autoBadge',
    localhostrun: 'qa.autoBadge',
    pinggy: 'qa.autoBadge',
    relay: 'qa.relayBadge',
  }
  let providers = $derived([
    ...(snapshot.quick_tunnel.providers?.length
      ? snapshot.quick_tunnel.providers
      : [{ id: 'cloudflare', available: true, reason: null }]),
    {
      id: 'relay',
      available: snapshot.reverse_tunnel.configured,
      reason: snapshot.reverse_tunnel.configured ? null : 'relay setup required',
    },
  ])
  let providerInfo = $derived(providers.find((item) => item.id === providerChoice))
  let providerAvailable = $derived(providerInfo?.available ?? true)
  let providerNote = $derived(t($locale, providerNotes[providerChoice] ?? 'qa.autoNote'))
  let providerBadge = $derived(t($locale, providerBadges[providerChoice] ?? 'qa.autoBadge'))
  let usingRelay = $derived(providerChoice === 'relay')
  let quickStarting = $derived(quick.state === 'starting')
  let quickOn = $derived(quick.state === 'on' || quick.state === 'starting')
  let relayStarting = $derived(relay.state === 'connecting' || relay.state === 'reconnecting')
  let relayOn = $derived(relay.state === 'connected' || relayStarting)
  let managedIds = $state<number[]>(untrack(readManagedIds))
  let aiWebAgents = $derived(
    snapshot.agents.filter((item) => item.name === 'AI web' || managedIds.includes(item.id)),
  )
  let hasAiAgent = $derived(aiWebAgents.length > 0)
  $effect(() => {
    const agents = snapshot.agents
    const active = new Set(agents.map((item) => item.id))
    const current = untrack(() => managedIds)
    const next = [
      ...new Set([
        ...current.filter((id) => active.has(id)),
        ...agents.filter((item) => item.name === 'AI web').map((item) => item.id),
      ]),
    ]
    if (next.length !== current.length || next.some((id, index) => id !== current[index])) {
      managedIds = next
      storeManagedIds(next)
    }
  })
  let accessOn = $derived(usingRelay ? relayOn && hasAiAgent : quickOn)
  let accessStarting = $derived(usingRelay ? relayStarting : quickStarting)
  let providerState = $derived(
    usingRelay
      ? relay.state === 'connected'
        ? 'on'
        : relayStarting
          ? 'starting'
          : relay.state === 'stopped'
            ? 'stopped'
            : relay.state === 'error'
              ? 'error'
              : 'off'
      : quick.state,
  )
  let providerError = $derived(usingRelay ? relay.error : quick.error)
  let hasManagedAccess = $derived(
    quick.configured ||
      quickOn ||
      hasAiAgent ||
      ['connected', 'connecting', 'reconnecting'].includes(relay.state) ||
      snapshot.tunnels.length > 0 ||
      !!snapshot.oauth?.configured,
  )
  let singleConnection = $derived(
    snapshot.concurrency.limits.agents === 1 && snapshot.concurrency.limits.calls === 1,
  )
  let activeEndpoint = $derived(
    usingRelay
      ? relay.state === 'connected'
        ? relay.endpoint || ''
        : ''
      : quick.endpoint || '',
  )
  let currentAgentId = $derived(agent?.id ?? aiWebAgents[0]?.id ?? null)
  let publicEndpoint = $derived(
    activeEndpoint && currentAgentId
      ? connectionEndpoint(activeEndpoint, currentAgentId)
      : activeEndpoint,
  )
  let authHeader = $derived(agent ? `Authorization: Bearer ${agent.token}` : '')
  let quickHost = $derived(quick.host || '')
  let activeHost = $derived(usingRelay ? relay.host || '' : quickHost)
  let oauthHost = $derived(
    activeHost || snapshot.reverse_tunnel.host || snapshot.oauth?.host || '',
  )

  let hostValid = $derived(
    /^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)+$/.test(
      host.trim().toLowerCase(),
    ),
  )
  let emailValid = $derived(/^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}$/.test(email.trim()))
  let relayCommand = $derived(
    hostValid && emailValid
      ? `curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-relay.sh | sudo sh -s -- --host ${host.trim().toLowerCase()} --email ${email.trim()}`
      : '',
  )

  function quickStateLabel(state: string) {
    if (state === 'on') return t($locale, 'qa.on')
    if (state === 'starting') return t($locale, 'qa.starting')
    if (state === 'error') return t($locale, 'qa.error')
    if (state === 'stopped') return t($locale, 'qa.stopped')
    return t($locale, 'qa.off')
  }

  function quickStateClass(state: string) {
    if (state === 'on') return 'approved'
    if (state === 'error') return 'denied'
    return 'pending'
  }

  function providerLabel(id: string) {
    return t($locale, providerLabels[id] ?? 'qa.providerCloudflare')
  }

  function providerChanged(event: Event) {
    const next = (event.currentTarget as HTMLSelectElement).value
    if (next === 'relay' && !snapshot.reverse_tunnel.configured) {
      advancedOpen = true
      relaySetupOpen = true
    }
  }

  async function copyText(text: string, message: MessageKey) {
    if (!text) return
    try {
      await navigator.clipboard.writeText(text)
      copied = t($locale, message)
    } catch {
      copied = t($locale, 'qa.copyFailed')
    }
  }

  async function createPersistentAgent() {
    const created = await request<{ id: number; token: string }>(owner, 'issue', {
      name: 'AI web',
      minutes: null,
      no_lease: true,
      readonly: true,
      scope: { tools: ['list_files', 'read_file'], jobs: [] },
    })
    agent = { id: created.id, token: created.token, name: 'AI web' }
    if (!managedIds.includes(created.id)) {
      managedIds = [...managedIds, created.id]
      storeManagedIds(managedIds)
    }
    return agent
  }

  async function activate() {
    if (busy) return
    busy = true
    error = ''
    info = t($locale, 'qa.startingInfo')
    result = null
    try {
      if (!hasAiAgent && !agent) {
        await createPersistentAgent()
        await refresh()
      }
      if (providerChoice === 'relay') {
        const current = await request<Snapshot>(owner, 'state')
        if (!current.reverse_tunnel.configured) {
          throw new Error(t($locale, 'qa.relayNeedsSetup'))
        }
        if (
          current.quick_tunnel.configured ||
          current.quick_tunnel.state === 'on' ||
          current.quick_tunnel.state === 'starting'
        ) {
          await request(owner, 'quick_tunnel', { action: 'stop' })
        }
        await request(owner, 'tunnel_connect', {})
        await refresh()
        const latest = await request<Snapshot>(owner, 'state')
        if (latest.reverse_tunnel.state === 'connected') {
          info = t($locale, 'qa.activated')
        } else {
          error = latest.reverse_tunnel.error || t($locale, 'qa.startFailed')
          info = ''
        }
      } else {
        await request(owner, 'quick_tunnel', {
          action: 'start',
          provider: providerChoice,
        })
        let latest: Snapshot | null = null
        for (let i = 0; i < 240; i++) {
          await new Promise((resolve) => setTimeout(resolve, 500))
          latest = await request<Snapshot>(owner, 'state')
          if (['on', 'error', 'stopped'].includes(latest.quick_tunnel.state)) break
        }
        await refresh()
        if (latest?.quick_tunnel.state === 'on') {
          info = t($locale, 'qa.activated')
        } else if (['error', 'stopped'].includes(latest?.quick_tunnel.state || '')) {
          error = latest?.quick_tunnel.error || t($locale, 'qa.startFailed')
          info = ''
        } else {
          error = t($locale, 'qa.startTimeout')
          info = ''
        }
      }
    } catch (e) {
      error = (e as Error).message
      info = ''
    } finally {
      busy = false
    }
  }

  async function deactivate() {
    if (busy) return
    busy = true
    error = ''
    info = ''
    result = null
    try {
      if (usingRelay) {
        await request(owner, 'tunnel_disconnect', { forget: false })
      } else {
        await request(owner, 'quick_tunnel', { action: 'stop' })
      }
      info = t($locale, 'qa.deactivated')
      await refresh()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }

  async function rotateToken() {
    if (busy) return
    if (!confirm(t($locale, 'qa.rotateConfirm'))) return
    busy = true
    error = ''
    info = ''
    result = null
    const failures: string[] = []
    const ids = new Set<number>()
    for (const item of aiWebAgents) ids.add(item.id)
    if (agent) ids.add(agent.id)
    for (const id of ids) {
      try {
        await request(owner, 'revoke', { id })
      } catch (e) {
        failures.push((e as Error).message)
      }
    }
    try {
      await createPersistentAgent()
      info = t($locale, 'qa.rotated')
    } catch (e) {
      failures.push((e as Error).message)
    }
    await refresh()
    if (failures.length) error = failures.join(' ')
    busy = false
  }

  async function revokeAccess() {
    if (busy) return
    if (!confirm(t($locale, 'qa.revokeConfirm'))) return
    busy = true
    error = ''
    info = ''
    result = null
    const failures: string[] = []
    const attempt = async (work: () => Promise<unknown>) => {
      try {
        await work()
      } catch (e) {
        failures.push((e as Error).message)
      }
    }
    await attempt(() => request(owner, 'quick_tunnel', { action: 'cleanup' }))
    if (snapshot.oauth?.configured) {
      await attempt(() => request(owner, 'oauth_config', { clear: true }))
    }
    const reverse = snapshot.reverse_tunnel
    if (reverse.configured) {
      // Keep the paired relay credential so the owner can reconnect without reinstalling.
      await attempt(() => request(owner, 'tunnel_disconnect', { forget: false }))
    }
    for (const url of snapshot.tunnels) {
      try {
        const savedHost = new URL(url).hostname
        if (quickHost && savedHost === quickHost) continue
      } catch {
        // Remove malformed saved URLs through the owner operation below.
      }
      await attempt(() => request(owner, 'tunnel', { url, mode: 'remove' }))
    }
    const ids = new Set<number>()
    if (agent) ids.add(agent.id)
    for (const item of aiWebAgents) ids.add(item.id)
    for (const id of ids) {
      await attempt(() => request(owner, 'revoke', { id }))
    }
    await refresh()
    if (failures.length) {
      error = failures.join(' ')
    } else {
      managedIds = managedIds.filter((id) => !ids.has(id))
      storeManagedIds(managedIds)
      agent = null
      info = t($locale, 'qa.revoked')
    }
    busy = false
  }

  async function toggleSingle(event: Event) {
    if (busy) return
    const target = event.currentTarget as HTMLInputElement
    const next = target.checked
    busy = true
    error = ''
    info = ''
    try {
      const limits = snapshot.concurrency.limits
      await request(owner, 'limits', {
        agents: next ? 1 : 8,
        calls: next ? 1 : 8,
        idle_seconds: next ? 60 : 0,
        tunnels: limits.tunnels,
      })
      info = t($locale, next ? 'qa.singleOn' : 'qa.singleOff')
      await refresh()
    } catch (e) {
      error = (e as Error).message
      target.checked = singleConnection
      await refresh()
    } finally {
      busy = false
    }
  }

  async function testEndpoint() {
    if (busy) return
    if (!agent) {
      error = t($locale, 'qa.needToken')
      return
    }
    if (!publicEndpoint) {
      error = t($locale, 'qa.needUrl')
      return
    }
    busy = true
    error = ''
    info = ''
    result = null
    try {
      const oauth = !!(
        snapshot.oauth?.configured && snapshot.oauth.host === activeHost
      )
      result = await request<EndpointCheck>(owner, 'endpoint_check', {
        url: publicEndpoint,
        token: agent.token,
        oauth,
      })
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }

  async function saveOAuth() {
    if (busy) return
    if (!agent) {
      error = t($locale, 'qa.oauthNeedsToken')
      return
    }
    if (!oauthHost) {
      error = t($locale, 'qa.needUrl')
      return
    }
    if (
      !oauthIssuer.trim() ||
      !oauthIntrospection.trim() ||
      !oauthUser.trim() ||
      !oauthPassword ||
      !oauthSubject.trim() ||
      !oauthClientId.trim()
    ) {
      error = t($locale, 'cw.oauthRequired')
      return
    }
    busy = true
    error = ''
    info = ''
    try {
      const saved = await request<{ restart_required: boolean }>(owner, 'oauth_config', {
        host: oauthHost,
        issuer: oauthIssuer.trim(),
        introspection: oauthIntrospection.trim(),
        user: oauthUser.trim(),
        password: oauthPassword,
        subject: oauthSubject.trim(),
        client_id: oauthClientId.trim(),
        agent_token: agent.token,
      })
      oauthPassword = ''
      info = t($locale, saved.restart_required ? 'cw.oauthSavedRestart' : 'cw.oauthSaved')
      await refresh()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }

  async function clearOAuth() {
    if (busy) return
    busy = true
    error = ''
    info = ''
    try {
      await request(owner, 'oauth_config', { clear: true })
      info = t($locale, 'cw.oauthCleared')
      await refresh()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }

  async function connectInvite() {
    if (busy || !invite.trim()) return
    busy = true
    error = ''
    info = ''
    try {
      await request(owner, 'tunnel_connect', { invite: invite.trim() })
      invite = ''
      info = t($locale, 'cw.tunnelConnected')
      await refresh()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }

  async function reconnect() {
    if (busy) return
    busy = true
    error = ''
    info = ''
    try {
      await request(owner, 'tunnel_connect', {})
      info = t($locale, 'cw.tunnelReconnected')
      await refresh()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }

  function checkName(name: string) {
    return name in checkNames ? t($locale, checkNames[name]) : name
  }
</script>

<section class="connect-web" aria-labelledby="qw-title">
  <div class="cw-head">
    <small class="cw-kicker">{t($locale, 'qa.kicker')}</small>
    <h2 id="qw-title">{t($locale, 'qa.title')}</h2>
    <p class="section-help">{t($locale, 'qa.intro')}</p>
  </div>

  <div class="quick-panel">
    <div class="quick-head">
      <div>
        <strong>{t($locale, 'qa.autoTitle')}</strong>
        <small>{providerBadge}</small>
      </div>
      <span class={['tag', quickStateClass(providerState)]}>{quickStateLabel(providerState)}</span>
    </div>
    <div class="quick-provider">
      <label>
        <span>{t($locale, 'qa.provider')}</span>
        <select bind:value={providerChoice} disabled={busy || accessOn} onchange={providerChanged}>
          {#each providers as item (item.id)}
            <option value={item.id}>
              {providerLabel(item.id)}
            </option>
          {/each}
        </select>
      </label>
      {#if accessOn}
        <small>{t($locale, 'qa.providerLocked')}</small>
      {:else if !providerAvailable}
        <small class="quick-warn"
          >{t(
            $locale,
            providerChoice === 'relay' ? 'qa.relayNeedsSetup' : 'qa.providerUnavailable',
          )}</small
        >
      {:else if !snapshot.reverse_tunnel.configured}
        <small>{t($locale, 'qa.relayNeedsSetup')}</small>
      {/if}
    </div>
    <p class="quick-note">{providerNote}</p>
    {#if providerChoice === 'relay' && !snapshot.reverse_tunnel.configured}
      <p class="quick-note">{t($locale, 'qa.relaySetupHelp')}</p>
    {/if}
    {#if providerError}
      <p class="cw-error" role="alert">{providerError}</p>
    {/if}

    {#if providerState === 'on' && publicEndpoint}
      <div class="cw-copyrow">
        <span class="cw-copy-label">{t($locale, 'qa.publicUrl')}</span>
        <code>{publicEndpoint}</code>
        <button type="button" onclick={() => copyText(publicEndpoint, 'qa.urlCopied')}>
          {t($locale, 'qa.copyUrl')}
        </button>
      </div>
    {/if}

    {#if agent}
      <div class="cw-copyrow">
        <span class="cw-copy-label">{t($locale, 'qa.token')}</span>
        <code class="cw-secret">{authHeader}</code>
        <button type="button" onclick={() => copyText(authHeader, 'qa.headerCopied')}>
          {t($locale, 'qa.copyHeader')}
        </button>
      </div>
      <small>{t($locale, 'qa.tokenReady')}</small>
    {:else if hasAiAgent}
      <div class="cw-note">
        <span>{t($locale, 'qa.tokenPersisted')}</span>
        <button type="button" disabled={busy} onclick={rotateToken}>{t($locale, 'qa.rotate')}</button>
      </div>
    {:else}
      <small>{t($locale, 'qa.tokenNone')}</small>
    {/if}

    <div class="quick-actions">
      {#if accessOn}
        <button type="button" class="primary" disabled={busy} onclick={deactivate}>
          {busy ? t($locale, 'qa.busy') : t($locale, 'qa.deactivate')}
        </button>
      {:else}
        <button
          type="button"
          class="primary"
          disabled={busy || !providerAvailable}
          onclick={activate}
        >
          {busy ? t($locale, 'qa.starting') : t($locale, 'qa.activate')}
        </button>
      {/if}
      {#if providerState === 'on' && agent}
        <button type="button" disabled={busy} onclick={testEndpoint}>
          {t($locale, 'qa.test')}
        </button>
      {:else if providerState === 'on' && hasAiAgent && !agent}
        <button type="button" disabled={busy} onclick={rotateToken}>
          {t($locale, 'qa.rotateForTest')}
        </button>
      {/if}
      {#if hasManagedAccess}
        <button
          type="button"
          class="link danger"
          disabled={busy}
          onclick={revokeAccess}
        >
          {t($locale, 'qa.revoke')}
        </button>
      {/if}
    </div>

    {#if accessStarting}
      <small class="quick-progress">{t($locale, 'qa.startingInfo')}</small>
    {/if}

    {#if result}
      <div class={['cw-checks', { ok: result.ok, failed: !result.ok }]}>
        <strong>{result.ok ? t($locale, 'cw.testPassed') : t($locale, 'cw.testFailed')}</strong>
        <ul>
          {#each result.checks as item}
            <li class={{ ok: item.ok, failed: !item.ok }}>
              <span>{item.ok ? 'OK' : 'FAIL'}</span>
              <strong>{checkName(item.name)}</strong>
              <small>{item.message}</small>
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    <label class="quick-limit">
      <input
        type="checkbox"
        checked={singleConnection}
        disabled={busy}
        onchange={toggleSingle}
      />
      <span>
        <strong>{t($locale, 'qa.single')}</strong>
        <small>{t($locale, 'qa.singleHelp')}</small>
      </span>
    </label>
  </div>

  {#if error}<p class="cw-error" role="alert">{error}</p>{/if}
  {#if info}<p class="cw-ok" role="status">{info}</p>{/if}
  {#if copied}<p class="cw-copied" aria-live="polite">{copied}</p>{/if}

  <details class="cw-advanced" bind:open={advancedOpen}>
    <summary>{t($locale, 'qa.advanced')}</summary>
    <p class="section-help">{t($locale, 'qa.advancedHelp')}</p>

    <details class="cw-sub" bind:open={relaySetupOpen}>
      <summary>{t($locale, 'qa.vpsTitle')}</summary>
      <p>{t($locale, 'cw.vpsHelp')}</p>
      <div class="fields two">
        <label>
          {t($locale, 'cw.publicHost')}
          <input
            type="text"
            placeholder="mcp.example.org"
            autocomplete="off"
            bind:value={host}
          />
        </label>
        <label>
          {t($locale, 'cw.email')}
          <input
            type="email"
            placeholder="you@example.org"
            autocomplete="email"
            bind:value={email}
          />
        </label>
      </div>
      {#if relayCommand}
        <div class="cw-cmd">
          <pre>{relayCommand}</pre>
          <button type="button" onclick={() => copyText(relayCommand, 'cw.commandCopied')}>
            {t($locale, 'cw.copyCommand')}
          </button>
        </div>
      {:else}
        <small>{t($locale, 'cw.commandHelp')}</small>
      {/if}
      {#if snapshot.reverse_tunnel.configured}
        <div class="cw-state">
          <div>
            <small>{t($locale, 'cw.publicEndpoint')}</small>
            <code>{snapshot.reverse_tunnel.endpoint || t($locale, 'cw.pending')}</code>
          </div>
          <span class="tag approved">{t($locale, 'cw.configured')}</span>
        </div>
        {#if snapshot.reverse_tunnel.state !== 'connected'}
          <button type="button" disabled={busy} onclick={reconnect}>
            {t($locale, 'cw.reconnect')}
          </button>
        {/if}
      {:else}
        <label>
          {t($locale, 'cw.invite')}
          <textarea
            rows="2"
            placeholder="anywheremcp://tunnel?..."
            autocomplete="off"
            bind:value={invite}
          ></textarea>
          <small>{t($locale, 'cw.inviteHelp')}</small>
        </label>
        <button
          type="button"
          class="primary"
          disabled={busy || !invite.trim()}
          onclick={connectInvite}
        >
          {t($locale, 'cw.connect')}
        </button>
      {/if}
    </details>

    <details class="cw-sub">
      <summary>{t($locale, 'qa.oauthTitle')}</summary>
      <p class="section-help">{t($locale, 'cw.oauthHelp')}</p>
      {#if snapshot.oauth?.configured}
        <p class="cw-oauth-active">
          {t($locale, 'cw.oauthActive', {
            host: snapshot.oauth.host ?? '',
            issuer: snapshot.oauth.issuer ?? '',
          })}
        </p>
      {/if}
      <div class="fields two">
        <label>
          {t($locale, 'cw.oauthIssuer')}
          <input
            type="url"
            placeholder="https://id.example.org/realms/team"
            bind:value={oauthIssuer}
          />
        </label>
        <label>
          {t($locale, 'cw.oauthIntrospection')}
          <input
            type="url"
            placeholder="https://id.example.org/realms/team/protocol/openid-connect/token/introspect"
            bind:value={oauthIntrospection}
          />
        </label>
        <label>
          {t($locale, 'cw.oauthClientId')}
          <input type="text" bind:value={oauthClientId} />
        </label>
        <label>
          {t($locale, 'cw.oauthClientSecret')}
          <input type="password" autocomplete="new-password" bind:value={oauthPassword} />
        </label>
        <label>
          {t($locale, 'cw.oauthUser')}
          <input type="text" autocomplete="off" bind:value={oauthUser} />
        </label>
        <label>
          {t($locale, 'cw.oauthSubject')}
          <input type="text" autocomplete="off" bind:value={oauthSubject} />
        </label>
      </div>
      <small>{t($locale, 'cw.oauthTokenNote')}</small>
      {#if !agent && !oauthHost}
        <small>{t($locale, 'qa.oauthNeedsToken')}</small>
      {/if}
      <div class="cw-actions">
        <button
          type="button"
          disabled={busy || !agent || !oauthHost}
          onclick={saveOAuth}
        >
          {t($locale, 'cw.oauthSave')}
        </button>
        {#if snapshot.oauth?.configured}
          <button
            type="button"
            class="link danger"
            disabled={busy}
            onclick={clearOAuth}
          >
            {t($locale, 'cw.oauthClear')}
          </button>
        {/if}
      </div>
    </details>
  </details>
</section>

<style>
  .connect-web {
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--surface);
    padding: 18px;
    margin: 4px 0 18px;
  }
  .cw-kicker {
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--accent);
  }
  .cw-head h2 {
    margin-top: 4px;
  }
  .cw-head .section-help {
    margin-bottom: 0;
  }
  .quick-panel {
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 15px;
    margin-top: 16px;
    background: var(--bg);
  }
  .quick-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }
  .quick-head strong {
    display: block;
    font-size: 14px;
  }
  .quick-head small {
    margin-top: 2px;
  }
  .quick-provider {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 12px;
  }
  .quick-provider label {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12px;
    font-weight: 600;
  }
  .quick-provider select {
    max-width: 320px;
    padding: 7px 9px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }
  .quick-warn {
    color: var(--danger);
  }
  .quick-note {
    margin: 10px 0 12px;
    font-size: 12.5px;
    line-height: 1.55;
  }
  .cw-copyrow {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 10px 0;
    padding: 9px 10px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 8px;
  }
  .cw-copy-label {
    flex: none;
    color: var(--sub);
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .cw-copyrow code {
    flex: 1;
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 12px;
    color: var(--text);
  }
  .cw-copyrow code.cw-secret {
    max-height: 72px;
    overflow: auto;
  }
  .cw-copyrow button,
  .cw-cmd button {
    flex: none;
    padding: 6px 9px;
    font-size: 12px;
  }
  .cw-note {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    margin: 10px 0;
    padding: 9px 10px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--surface);
    font-size: 12.5px;
    line-height: 1.5;
  }
  .quick-actions,
  .cw-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
  .quick-progress {
    margin-top: 8px;
  }
  .quick-limit {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
    cursor: pointer;
  }
  .quick-limit input {
    margin-top: 2px;
    width: auto;
  }
  .quick-limit strong {
    display: block;
    font-size: 12.5px;
  }
  .quick-limit small {
    margin-top: 2px;
  }
  .cw-advanced {
    border-top: 1px solid var(--line);
    margin-top: 16px;
    padding-top: 12px;
  }
  .cw-advanced > summary {
    cursor: pointer;
    font-size: 13px;
    font-weight: 600;
  }
  .cw-sub {
    border-top: 1px solid var(--line);
    margin-top: 12px;
    padding-top: 10px;
  }
  .cw-sub > summary {
    cursor: pointer;
    font-size: 12.5px;
    font-weight: 600;
  }
  .cw-sub p {
    margin: 8px 0 10px;
    font-size: 12.5px;
  }
  .cw-cmd {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 10px 0;
    padding: 9px 10px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 8px;
  }
  .cw-cmd pre {
    flex: 1;
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 12px;
    color: var(--text);
  }
  .cw-state {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 9px 10px;
    border: 1px solid var(--line);
    border-radius: 8px;
    margin-bottom: 10px;
  }
  .cw-state code {
    display: block;
    margin-top: 2px;
  }
  .cw-state span.tag {
    flex: none;
  }
  .cw-oauth-active {
    margin: 0 0 8px;
    color: var(--accent);
    font-size: 12.5px;
    font-weight: 600;
  }
  .cw-checks {
    margin-top: 12px;
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 10px 12px;
    background: var(--surface);
  }
  .cw-checks.ok {
    border-color: var(--mint-ink, #2f7d5b);
  }
  .cw-checks.failed {
    border-color: var(--danger);
  }
  .cw-checks ul {
    list-style: none;
    padding: 0;
    margin: 8px 0 0;
    display: grid;
    gap: 8px;
  }
  .cw-checks li {
    display: grid;
    grid-template-columns: 42px 1fr;
    column-gap: 8px;
    font-size: 12.5px;
  }
  .cw-checks li span {
    font-weight: 650;
  }
  .cw-checks li.ok span {
    color: var(--mint-ink, #2f7d5b);
  }
  .cw-checks li.failed span {
    color: var(--danger);
  }
  .cw-checks li small {
    grid-column: 2;
  }
  .cw-error,
  .cw-ok,
  .cw-copied {
    margin: 12px 0 0;
    font-size: 13px;
  }
  .cw-error {
    color: var(--danger);
  }
  .cw-ok,
  .cw-copied {
    color: var(--mint-ink, #2f7d5b);
  }
</style>
