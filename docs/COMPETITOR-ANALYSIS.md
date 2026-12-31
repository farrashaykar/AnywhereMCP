# Competitor analysis

Research date: **2026-12-26**. Method: official repositories, docs and APIs
only; every competitor claim carries a source marker resolved in the appendix.
Cells marked **M†** mean "not documented in official sources as of the research
date" — absence of evidence, not proof of absence. **U** = unverifiable either
way. Published competitor numbers are quoted with their test conditions; none
were re-measured here. AnywhereMCP cells are grounded in this repository only.

## Projects and versions examined

| Project | Canonical source | Version seen |
| --- | --- | --- |
| Obot | `obot-platform/obot`, docs.obot.ai | v0.30.0 (2026-12-18) [O8] |
| Docker MCP Gateway | `docker/mcp-gateway` (docker-mcp CLI plugin) | tag v0.44.3, commit 7e0f342 [D7] |
| IBM ContextForge | `IBM/mcp-context-forge` | v1.1.4 (2026-12-22) [C2] |
| Bifrost | `maximhq/bifrost` (the `maxim-ai`/`getmaxim` guesses 404) | release ent-v2.9.2-base; tag transports/v2.9.2 [B6] |
| Composio | composio.dev (hosted SaaS); SDK `ComposioHQ/composio` | REST v3.1; docs updated 2026-12-15…22 [S1-S4] |

## Profiles (condensed)

- **Obot** — Go governance platform: MCP gateway (vMCPs), LLM gateway, hosted
  servers, registries, device management. Docker eval (built-in PostgreSQL,
  host socket mount) or Kubernetes+Helm for multi-tenant production; published
  minimum 2 CPU / 4 GB / 10 GB [O2]. IdP sign-in, SCIM, roles, scoped expiring
  agent keys [O4]. Programmatic guardrail/webhook filters; a per-call human
  approval queue with out-of-band channels is not documented [O3]. Outbound
  WebSocket tunnels + MCP Registry API [O1][O9].
- **Docker MCP Gateway** — Go CLI plugin/container: AI client → gateway →
  catalog servers in containers. stdio default, SSE and Streamable HTTP with a
  gateway Bearer token [D1-D3]. Per-server containers with no-new-privileges,
  limits, mount/secret scoping, image signature verification for `mcp/` [D3].
  Interceptors are programmatic hooks; interactive approval UI not documented
  [D4]. Published security model incl. `--block-secrets` [D3].
- **IBM ContextForge** — Python/FastAPI registry+proxy federating MCP, A2A,
  REST/gRPC; virtual servers, plugins, Admin UI. Single container (SQLite) or
  compose stack (PostgreSQL+Redis+nginx); arm64 not supported for production
  containers [C1]. JWT/Basic/SSO, RBAC, teams. OpenTelemetry + Prometheus +
  Grafana [C1]. Published performance figures are **SLA targets** (1k/4k/10k
  RPS with P95/P99 bounds), not measured results [C3]. Built-in per-call human
  approval not documented [C4].
- **Bifrost** — Go AI gateway: LLM routing (23+ providers), MCP client/gateway,
  agent gateway, plugins, Web UI. Zero-config npx/Docker start [B1]. Virtual
  Keys with scopes/expiry/budgets [B5]. Tool calls from LLMs are suggestions;
  execution needs a separate explicit API call so *your app* obtains approval
  [B3]. Stateless by design; semantic cache is response caching, not memory
  [B3]. Published benchmark: **11 µs added overhead at 5,000 RPS on mocked
  OpenAI calls** (t3.xlarge), peak memory 3,340 MB; the repo description says
  "<200 µs" — conflicting, and both are LLM-proxy numbers, not MCP tool-call
  numbers [B4][B2].
- **Composio** — hosted SaaS (backend language not public → U); BYOC and
  customer-managed keys are enterprise options [S4]. Shared Streamable HTTP
  MCP endpoint, managed per-user OAuth, 1,500+ apps per docs / 2,500+ toolkits
  per repo description (different units/dates) [S1][S2][S6]. Human approval is
  **experimental** MCP elicitation, client-dependent [S3]. Triggers are
  event-driven SaaS webhooks [S5].

## Feature gap matrix

**I** implemented (documented) · **P** partial · **M†** not documented as of
2026-12-26 · **U** unknown.

| Capability | Obot | Docker MCP GW | ContextForge | Bifrost | Composio | AnywhereMCP |
| --- | --- | --- | --- | --- | --- | --- |
| Low-complexity self-host | P [O2] | I [D1] | P [C1] | I [B1] | M† [S4] | **I** one binary, embedded UI, SQLite |
| MCP stdio | I [O1] | I [D1] | I [C1] | I [B3] | M† [S2] | **I** |
| MCP Streamable HTTP | I [O5] | I [D1] | I [C1] | I [B3] | I [S2] | **I** |
| MCP SSE | I [O3] | I [D2] | I [C1] | I [B3] | U | **M†** |
| Protocol version claim | U | P [D1] | I [C1] | P [B3] | P [S3] | **U** (not stated) |
| Remote access / tunnels / registry | I [O1][O9] | P [D3] | P [C1] | P [B1] | I [S2] | **I** operator-managed HTTPS, ≤8 routes, no relay |
| Tokens/scopes/OAuth | I [O4] | P [D3] | I [C1] | I [B5] | I [S4] | **I** leased scoped tokens + OAuth resource route |
| Multi-tenant | I [O2] | M† [D1] | I [C2] | I [B5] | I [S4] | **M† by design** |
| Human approval | P [O3] | P [D4] | M† [C4] | P [B3] | P experimental [S3] | **I** console/CLI/Telegram/WhatsApp/webhook/ntfy, first decision wins |
| Process/tool isolation | I [O2] | I [D3] | P [C1] | P [B3] | P [S2] | **P** service-account jobs; Docker jobs Unix and Windows named pipes; Xvfb ≠ privileges |
| Persistent cross-session memory | M† [O9] | M† [D1] | M† [C4] | M† stateless [B3] | M† [S1] | **I** notes/handoffs + keyword/semantic/hybrid |
| Workflows / scheduling | P [O1] | P [D1] | P [C1] | P [B3] | P [S5] | **I** jobs, ordered workflows, intervals |
| Observability | I [O6] | P [D1] | I OTel [C1] | I [B1] | I [S5] | **P** Activity/approvals; no metrics/tracing |
| Secrets & audit posture | I [O9] | I [D3] | I [C1] | P [B1] | I [S4] | **I with stated limits** (plaintext SQLite except sealed vault) |
| Published perf numbers | P min reqs [O2] | U | P SLA targets [C3] | I mocked-LLM µs [B4] | U | **U** until evaluation suite runs |
| DX (SDK/UI/docs) | I [O1] | I [D1] | I [C1] | I [B1] | I [S1] | **P** console+CLI, Rust SDK, offline demo |

## Differentiators (grounded) and honest counterpoints

Differentiators: built-in human approvals with phone/chat buttons and
first-decision-wins; persistent gateway-side memory with semantic/hybrid
search; single-binary loopback-first self-host with no operated relay;
persistent emergency kill switch; default-deny fixed-argument job registry
with interval scheduling in the same binary; optional Xvfb desktop; scoped
leased tokens by default. No competitor documents phone/chat approval buttons
or gateway-side agent memory as of the research date.

Counterpoints where competitors lead: multi-tenant governance and IdP/SCIM
(Obot, ContextForge, Composio); federation/registries/protocol translation
(ContextForge, Obot, Docker catalogs); LLM routing/failover (Bifrost, Obot);
SaaS app breadth (Composio); OTel/Prometheus-grade observability (ContextForge,
Bifrost). AnywhereMCP's single-owner scope is a deliberate trade, not parity.

## Like-for-like evaluation fairness notes

Bifrost's 11 µs figure is for mocked LLM calls, not MCP tool calls; ContextForge's
RPS figures are targets. A fair comparison (`docs/EVALUATION.md`, once executed)
uses the same upstream stdio server container, the same Streamable HTTP client
and payload, repeated trials, pinned image tags/digests and recorded runner
specs. Obot and Docker gateway launch sibling containers via the host socket;
gateway overhead is measured against the same backend for all products.

## Sources appendix (all accessed 2026-12-26)

Obot: [O1] github.com/obot-platform/obot · [O2] docs.obot.ai/v0.30.0/installation/docker-deployment.md ·
[O3] …/functionality/filters.md · [O4] …/security/agent-identities.md · [O5] …/mcp-gateway/connect-clients.md ·
[O6] …/operations/monitoring.md · [O8] api.github.com/repos/obot-platform/obot/releases/latest ·
[O9] docs.obot.ai/v0.30.0/llms.txt · [O10] api.github.com/repos/obot-platform/obot
Docker: [D1] github.com/docker/mcp-gateway · [D2] raw …/docs/mcp-gateway.md · [D3] raw …/docs/security.md ·
[D4] raw …/examples/interceptors/README.md · [D5] raw …/examples/container/README.md ·
[D6] hub.docker.com/v2/repositories/docker/mcp-gateway · [D7] api.github.com/repos/docker/mcp-gateway/tags
ContextForge: [C1] github.com/IBM/mcp-context-forge · [C2] api.github.com/repos/IBM/mcp-context-forge/releases/latest ·
[C3] ibm.github.io/mcp-context-forge/testing/performance/ · [C4] ibm.github.io/mcp-context-forge/sitemap.xml
Bifrost: [B1] github.com/maximhq/bifrost · [B2] api.github.com/repos/maximhq/bifrost ·
[B3] docs.getbifrost.ai/mcp/overview.md · [B4] docs.getbifrost.ai/benchmarking/getting-started.md ·
[B5] docs.getbifrost.ai/features/governance/virtual-keys.md · [B6] api.github.com/repos/maximhq/bifrost/releases/latest ·
[B7] docs.getbifrost.ai/llms.txt
Composio: [S1] docs.composio.dev/llms.txt · [S2] docs.composio.dev/docs/composio-connect.md ·
[S3] docs.composio.dev/docs/governance/approvals.md · [S4] docs.composio.dev/docs/security/token-custody.md ·
[S5] docs.composio.dev/llms-index.txt · [S6] api.github.com/repos/ComposioHQ/composio
Runner facts: [G1] docs.github.com/en/actions/reference/runners/github-hosted-runners ·
[G2] github.com/actions/runner-images (Ubuntu2404-Readme: Docker 28.0.4, Compose 2.38.2)
