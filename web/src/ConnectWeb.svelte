<script lang="ts">
  import { untrack } from 'svelte'
  import { request, type Snapshot } from './api'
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

  type Mode = 'vps' | 'quick' | 'url'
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

  let mode = $state<Mode>('vps')
  let host = $state('')
  let email = $state('')
  let invite = $state('')
  let publicUrl = $state('')
  let oauth = $state(untrack(() => snapshot.oauth?.configured ?? false))
  let oauthIssuer = $state(untrack(() => snapshot.oauth?.issuer ?? ''))
  let oauthIntrospection = $state('')
  let oauthUser = $state('')
  let oauthPassword = $state('')
  let oauthSubject = $state(untrack(() => snapshot.oauth?.subject ?? ''))
  let oauthClientId = $state(untrack(() => snapshot.oauth?.client_id ?? ''))
  let agent = $state<Agent | null>(null)
  let busy = $state(false)
  let error = $state('')
  let info = $state('')
  let copied = $state('')
  let result = $state<EndpointCheck | null>(null)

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
  let quickCommand = $derived(`cloudflared tunnel --url ${snapshot.local_endpoint.replace(/\/mcp$/, '')}`)

  function normalizeUrl(value: string) {
    const raw = value.trim()
    if (!raw) return ''
    if (!raw.startsWith('https://')) return raw
    try {
      const parsed = new URL(raw)
      if (parsed.pathname === '/' || parsed.pathname === '') {
        return raw.replace(/\/+$/, '') + '/mcp'
      }
    } catch {
      return raw
    }
    return raw
  }

  let activeUrl = $derived.by(() => {
    if (mode === 'vps') {
      if (snapshot.reverse_tunnel.endpoint) return snapshot.reverse_tunnel.endpoint
      if (hostValid) return `https://${host.trim().toLowerCase()}/mcp`
      return ''
    }
    const typed = normalizeUrl(publicUrl)
    if (typed) return typed
    return snapshot.tunnels[0] || ''
  })

  let authHeader = $derived(agent ? `Authorization: Bearer ${agent.token}` : '')
  let oauthHost = $derived.by(() => {
    const raw = normalizeUrl(activeUrl)
    if (!raw) return ''
    try {
      return new URL(raw).hostname
    } catch {
      return ''
    }
  })
  let hasManagedAccess = $derived(
    !!agent ||
      snapshot.reverse_tunnel.configured ||
      snapshot.tunnels.length > 0 ||
      !!snapshot.oauth?.configured ||
      snapshot.agents.some((item) => item.name === 'AI web'),
  )

  async function copyText(text: string, message: MessageKey) {
    if (!text) return
    try {
      await navigator.clipboard.writeText(text)
      copied = t($locale, message)
    } catch {
      copied = t($locale, 'cw.copyFailed')
    }
  }

  async function createToken() {
    if (busy) return
    busy = true
    error = ''
    info = ''
    try {
      const created = await request<{ id: number; token: string }>(owner, 'issue', {
        name: 'AI web',
        minutes: 60,
        readonly: true,
        no_lease: false,
        scope: { tools: ['list_files', 'read_file'], jobs: [] },
      })
      agent = { id: created.id, token: created.token, name: 'AI web' }
      info = t($locale, 'cw.tokenReady')
      await refresh()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }

  async function saveUrl() {
    if (busy) return
    const url = normalizeUrl(publicUrl)
    if (!url.startsWith('https://') || !url.endsWith('/mcp')) {
      error = t($locale, 'cw.invalidUrl')
      return
    }
    busy = true
    error = ''
    info = ''
    result = null
    try {
      await request(owner, 'tunnel', { url, mode: 'add' })
      publicUrl = url
      info = t($locale, 'cw.urlSaved')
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
    result = null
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

  async function testEndpoint() {
    if (busy) return
    if (!agent) {
      error = t($locale, 'cw.needToken')
      return
    }
    const url = normalizeUrl(activeUrl)
    if (!url.startsWith('https://') || !url.endsWith('/mcp')) {
      error = t($locale, 'cw.needUrl')
      return
    }
    busy = true
    error = ''
    info = ''
    result = null
    try {
      result = await request<EndpointCheck>(owner, 'endpoint_check', {
        url,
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
      error = t($locale, 'cw.needToken')
      return
    }
    if (!oauthHost) {
      error = t($locale, 'cw.needUrl')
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

  async function disconnectAccess() {
    if (busy) return
    if (!confirm(t($locale, 'cw.disconnectConfirm'))) return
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
    if (snapshot.oauth?.configured) {
      await attempt(() => request(owner, 'oauth_config', { clear: true }))
    }
    const reverse = snapshot.reverse_tunnel
    if (reverse.configured) {
      await attempt(() => request(owner, 'tunnel_disconnect', { forget: true }))
    }
    for (const url of snapshot.tunnels) {
      if (reverse.configured && reverse.host) {
        try {
          if (new URL(url).hostname === reverse.host) continue
        } catch {
          // Remove malformed saved URLs through the owner operation below.
        }
      }
      await attempt(() => request(owner, 'tunnel', { url, mode: 'remove' }))
    }
    const ids = new Set<number>()
    if (agent) ids.add(agent.id)
    for (const item of snapshot.agents) {
      if (item.name === 'AI web') ids.add(item.id)
    }
    for (const id of ids) {
      await attempt(() => request(owner, 'revoke', { id }))
    }
    await refresh()
    if (failures.length) {
      error = failures.join(' ')
    } else {
      agent = null
      publicUrl = ''
      invite = ''
      info = t($locale, 'cw.disconnected')
    }
    busy = false
  }

  function checkName(name: string) {
    return name in checkNames ? t($locale, checkNames[name]) : name
  }
</script>

<section class="connect-web" aria-labelledby="cw-title">
  <div class="cw-head">
    <div>
      <small class="cw-kicker">{t($locale, 'cw.kicker')}</small>
      <h2 id="cw-title">{t($locale, 'cw.title')}</h2>
      <p class="section-help">{t($locale, 'cw.intro')}</p>
    </div>
  </div>

  <ol class="cw-steps">
    <li class="cw-step">
      <div class="cw-step-head">
        <span class="cw-num">1</span>
        <strong>{t($locale, 'cw.step1Title')}</strong>
      </div>
      <p>{t($locale, 'cw.step1Help')}</p>
      {#if !agent}
        <button type="button" class="primary" disabled={busy} onclick={createToken}>
          {t($locale, 'cw.createToken')}
        </button>
      {:else}
        <div class="cw-copyrow">
          <code class="cw-secret">{authHeader}</code>
          <button
            type="button"
            onclick={() => copyText(authHeader, 'cw.headerCopied')}
          >
            {t($locale, 'cw.copyHeader')}
          </button>
        </div>
        <small>{t($locale, 'cw.tokenNote')}</small>
      {/if}
    </li>

    <li class="cw-step">
      <div class="cw-step-head">
        <span class="cw-num">2</span>
        <strong>{t($locale, 'cw.step2Title')}</strong>
      </div>
      <div class="cw-modes" role="group" aria-label={t($locale, 'cw.modeLabel')}>
        <button
          type="button"
          aria-pressed={mode === 'vps'}
          class={{ active: mode === 'vps' }}
          onclick={() => (mode = 'vps')}
        >
          {t($locale, 'cw.modeVps')}
        </button>
        <button
          type="button"
          aria-pressed={mode === 'quick'}
          class={{ active: mode === 'quick' }}
          onclick={() => (mode = 'quick')}
        >
          {t($locale, 'cw.modeQuick')}
        </button>
        <button
          type="button"
          aria-pressed={mode === 'url'}
          class={{ active: mode === 'url' }}
          onclick={() => (mode = 'url')}
        >
          {t($locale, 'cw.modeUrl')}
        </button>
      </div>

      {#if mode === 'vps'}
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
      {:else if mode === 'quick'}
        <p>{t($locale, 'cw.quickHelp')}</p>
        <div class="cw-warning">{t($locale, 'cw.quickWarning')}</div>
        <div class="cw-cmd">
          <pre>{quickCommand}</pre>
          <button type="button" onclick={() => copyText(quickCommand, 'cw.commandCopied')}>
            {t($locale, 'cw.copyCommand')}
          </button>
        </div>
        <label>
          {t($locale, 'cw.publicMcpUrl')}
          <input
            type="url"
            placeholder="https://example.trycloudflare.com/mcp"
            bind:value={publicUrl}
          />
        </label>
        <button type="button" disabled={busy || !publicUrl.trim()} onclick={saveUrl}>
          {t($locale, 'cw.saveUrl')}
        </button>
      {:else}
        <p>{t($locale, 'cw.urlHelp')}</p>
        <label>
          {t($locale, 'cw.publicMcpUrl')}
          <input
            type="url"
            placeholder="https://gateway.example.org/mcp"
            bind:value={publicUrl}
          />
        </label>
        <button type="button" disabled={busy || !publicUrl.trim()} onclick={saveUrl}>
          {t($locale, 'cw.saveUrl')}
        </button>
      {/if}
    </li>

    <li class="cw-step">
      <div class="cw-step-head">
        <span class="cw-num">3</span>
        <strong>{t($locale, 'cw.step3Title')}</strong>
      </div>
      <p>{t($locale, 'cw.step3Help')}</p>
      {#if activeUrl}
        <div class="cw-copyrow">
          <code>{activeUrl}</code>
          <button type="button" onclick={() => copyText(activeUrl, 'cw.urlCopied')}>
            {t($locale, 'cw.copyUrl')}
          </button>
        </div>
      {:else}
        <small>{t($locale, 'cw.noUrl')}</small>
      {/if}
      {#if agent}
        <div class="cw-test">
          <label class="check-line">
            <input type="checkbox" bind:checked={oauth} />
            <span>{t($locale, 'cw.oauth')}</span>
          </label>
          <button
            type="button"
            class="primary"
            disabled={busy || !activeUrl}
            onclick={testEndpoint}
          >
            {t($locale, 'cw.test')}
          </button>
        </div>
        {#if oauth}
          <div class="cw-oauth">
            {#if snapshot.oauth?.configured}
              <p class="cw-oauth-active">
                {t($locale, 'cw.oauthActive', {
                  host: snapshot.oauth.host ?? '',
                  issuer: snapshot.oauth.issuer ?? '',
                })}
              </p>
            {/if}
            <p class="section-help">{t($locale, 'cw.oauthHelp')}</p>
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
          </div>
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
      {:else}
        <small>{t($locale, 'cw.needToken')}</small>
      {/if}
    </li>
  </ol>

  {#if error}<p class="cw-error" role="alert">{error}</p>{/if}
  {#if info}<p class="cw-ok" role="status">{info}</p>{/if}
  {#if copied}<p class="cw-copied" aria-live="polite">{copied}</p>{/if}
  {#if hasManagedAccess}
    <div class="cw-footer">
      <button type="button" class="link danger" disabled={busy} onclick={disconnectAccess}>
        {t($locale, 'cw.disconnect')}
      </button>
    </div>
  {/if}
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
  .cw-steps {
    list-style: none;
    margin: 16px 0 0;
    padding: 0;
    display: grid;
    gap: 16px;
  }
  .cw-step {
    border-top: 1px solid var(--line);
    padding-top: 14px;
  }
  .cw-step-head {
    display: flex;
    align-items: center;
    gap: 9px;
    margin-bottom: 6px;
  }
  .cw-num {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--accent);
    color: #fff;
    font-size: 12px;
    font-weight: 650;
  }
  .cw-step p {
    margin: 0 0 10px;
    font-size: 13px;
    line-height: 1.55;
  }
  .cw-modes {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0 0 12px;
  }
  .cw-modes button.active {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }
  .cw-cmd,
  .cw-copyrow {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 10px 0;
    padding: 9px 10px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 8px;
  }
  .cw-cmd pre,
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
  .cw-cmd button,
  .cw-copyrow button {
    flex: none;
    padding: 6px 9px;
    font-size: 12px;
  }
  .cw-warning {
    border-left: 3px solid var(--pending, #b7791f);
    background: var(--bg);
    border-radius: 6px;
    padding: 9px 11px;
    margin: 8px 0;
    font-size: 12.5px;
    line-height: 1.5;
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
  .cw-test {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 12px;
  }
  .cw-test .check-line {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
  }
  .cw-checks {
    margin-top: 12px;
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 10px 12px;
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
  .cw-oauth {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 12px;
    margin-top: 12px;
    background: var(--bg);
  }
  .cw-oauth .section-help {
    margin: 0 0 10px;
  }
  .cw-oauth-active {
    margin: 0 0 8px;
    color: var(--accent);
    font-size: 12.5px;
    font-weight: 600;
  }
  .cw-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 10px;
  }
  .cw-footer {
    border-top: 1px solid var(--line);
    margin-top: 14px;
    padding-top: 10px;
  }
</style>
