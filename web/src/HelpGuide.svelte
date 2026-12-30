<script lang="ts">
  import Copy from '@lucide/svelte/icons/copy'
  import X from '@lucide/svelte/icons/x'
  let {
    endpoint,
    paused,
    copy,
    onclose,
    addConnection,
    navigate,
  }: {
    endpoint: string
    paused: boolean
    copy: (text: string) => void
    onclose: () => void
    addConnection: () => void
    navigate: (page: string) => void
  } = $props()
  let copied = $state('')
  const terms = [
    ['Owner key', 'Unlocks this console on this computer. Never give it to an AI client.'],
    ['Connection', 'One AI client plus its own private token. You can revoke it without affecting others.'],
    ['Agent token', 'The secret a client sends with every request. Create it under Connections.'],
    ['MCP', 'The standard way AI clients talk to tools. AnywhereMCP gives each client one MCP address.'],
    ['Local only', 'The gateway listens on this computer. Remote clients need an HTTPS tunnel or proxy you control.'],
    ['Allow, Ask, Deny', 'Allow runs right away. Ask waits for your decision. Deny blocks the tool.'],
    ['Lease', 'How long a token works before it expires. Short leases contain a leaked token.'],
    ['Kill switch', 'Stops everything at once: revokes all tokens, clears requests, stops jobs and disables channels.'],
    ['Embeddings', 'Optional model that helps memory search find related meaning, not just exact words.'],
    ['Handoff', 'A short summary one assistant leaves for the next session.'],
  ]
</script>

<button class="drawer-backdrop" type="button" aria-label="Close guide" onclick={onclose}></button>
<div class="drawer help-drawer" role="dialog" aria-modal="true" aria-labelledby="help-title">
  <div class="drawer-head">
    <div>
      <small class="kicker">Guide</small>
      <h2 id="help-title">Help and guide</h2>
    </div>
    <button class="icon" type="button" aria-label="Close help" onclick={onclose}>
      <X size={18} />
    </button>
  </div>
  <p class="drawer-help">
    A short tour for first-time owners. Nothing here changes your setup until you choose a button.
  </p>

  <section class="help-section">
    <h3>Start here</h3>
    <ol class="help-steps">
      <li>
        <strong>Create a connection.</strong>
        <span>Give each AI client its own token. A read-only, timed connection is the safest first try.</span>
        <button type="button" disabled={paused} onclick={addConnection}>Add a connection</button>
      </li>
      <li>
        <strong>Copy the address and token into your AI client.</strong>
        <span>
          Look for custom MCP or Streamable HTTP settings in the client. Use the address below and send
          the token as a Bearer token in the Authorization header.
        </span>
        <div class="endpoint help-endpoint">
          <code>{endpoint}</code>
          <button
            type="button"
            class="icon"
            aria-label="Copy guide address"
            onclick={() => {
              copy(endpoint)
              copied = 'Address copied to the clipboard.'
            }}
          >
            <Copy size={15} />
          </button>
        </div>
        {#if copied}<small class="copied" aria-live="polite">{copied}</small>{/if}
      </li>
      <li>
        <strong>Review requests when they arrive.</strong>
        <span>
          Anything set to Ask waits under Approvals. Approve once or reject. A request expires if you
          do nothing, and the first decision wins.
        </span>
        <button
          type="button"
          class="link"
          onclick={() => {
            onclose()
            navigate('Approvals')
          }}
        >
          Open Approvals
        </button>
      </li>
    </ol>
  </section>

  <section class="help-section">
    <h3>Words you may see</h3>
    <dl class="help-terms">
      {#each terms as [term, meaning]}
        <div>
          <dt>{term}</dt>
          <dd>{meaning}</dd>
        </div>
      {/each}
    </dl>
  </section>

  <section class="help-section">
    <h3>Common questions</h3>
    <p>
      <strong>Where is my token?</strong> A connection token is shown once when you create it. If you lose
      it, revoke that connection and add a new one.
    </p>
    <p>
      <strong>Do I need a model or a GPU?</strong> No. Keyword memory search works without a model. Open
      Models for optional embedding and chat choices with device requirements.
    </p>
    <p>
      <strong>Can I approve from my phone?</strong> Yes, after you connect Telegram or another channel
      under Approvals, Channels. Channels start off and are optional.
    </p>
    <p>
      <strong>More detail:</strong> the repository docs include <code>docs/getting-started.md</code>,
      <code>docs/approvals.md</code>, <code>docs/models.md</code> and <code>docs/access.md</code>.
    </p>
  </section>
</div>

<style>
  .help-drawer {
    width: min(480px, 100vw);
  }
  .help-section {
    border: 0;
    box-shadow: none;
    padding: 0;
    margin: 20px 0 0;
    background: transparent;
  }
  .help-section h3 {
    margin: 0 0 8px;
    font-size: 13px;
    font-weight: 650;
    letter-spacing: -0.1px;
  }
  .help-section p {
    margin: 0 0 10px;
    font-size: 12.5px;
    line-height: 1.55;
  }
  .help-steps {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 14px;
  }
  .help-steps li {
    font-size: 12.5px;
    line-height: 1.55;
    color: var(--sub);
  }
  .help-steps li > span {
    display: block;
    margin-top: 2px;
  }
  .help-steps li > strong {
    color: var(--text);
    font-weight: 600;
  }
  .help-steps button {
    margin-top: 8px;
  }
  .help-endpoint {
    margin: 8px 0 0;
    padding: 8px 10px;
  }
  .copied {
    margin-top: 4px;
    color: var(--mint);
    font-weight: 500;
  }
  .help-terms {
    margin: 0;
    display: grid;
    gap: 10px;
  }
  .help-terms div {
    display: grid;
    gap: 1px;
  }
  .help-terms dt {
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
  }
  .help-terms dd {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--sub);
  }
</style>
