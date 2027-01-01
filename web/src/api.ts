import { get } from 'svelte/store'
import { friendlyError, locale, t, type Locale } from './i18n'

export type ToolName =
  | 'list_files'
  | 'read_file'
  | 'write_file'
  | 'memory_search'
  | 'memory_save'
  | 'handoff_read'
  | 'handoff_create'
  | 'git_status'
  | 'git_diff'
  | 'run_task'
  | 'browser_snapshot'
  | 'connector_call'
  | 'desktop'

export type RunOutcome = 'ok' | 'failed' | 'interrupted' | 'running'

export type ApprovalArgs = {
  path?: string
  content?: string
  expected_sha256?: string
  body?: string
  query?: string
  mode?: string
  id?: string
  name?: string
  session?: string
  action?: string
  x?: string
  y?: string
  key?: string
}

export type Policy = {
  rules: Record<string, 'allow' | 'ask' | 'deny'>
  no_lease: boolean
  readonly: boolean
  lease_minutes: number
  approval_minutes: number
  paused: boolean
}
export type Channel = 'telegram' | 'whatsapp' | 'webhook' | 'ntfy'

export const CHANNEL_LABELS: Record<Channel, string> = {
  telegram: 'Telegram',
  whatsapp: 'WhatsApp',
  webhook: 'Signed webhook',
  ntfy: 'ntfy',
}

export const TOOL_DESCRIPTIONS: Record<ToolName, string> = {
  list_files: 'List up to 500 entries in one directory',
  read_file: 'Read a text file up to 128 KiB',
  write_file: 'Replace a file after a digest check',
  git_status: 'Show short Git status in a trusted checkout',
  git_diff: 'Summarize unstaged Git changes by file',
  memory_save: 'Store a note in shared memory',
  memory_search: 'Search notes by keyword or embeddings',
  handoff_create: 'Leave a task summary for another client',
  handoff_read: 'Read task summaries from shared memory',
  run_task: 'Run a registered fixed-command job',
  browser_snapshot: 'Inspect a page using a registered browser job',
  connector_call: 'Run a registered connector',
  desktop: 'Control the optional virtual desktop',
}

export const TOOL_LABELS: Record<ToolName, string> = {
  list_files: 'List a folder',
  read_file: 'Read a file',
  write_file: 'Change a file',
  git_status: 'Check Git status',
  git_diff: 'Review Git changes',
  memory_save: 'Save a note',
  memory_search: 'Search notes',
  handoff_create: 'Leave a handoff',
  handoff_read: 'Read handoffs',
  run_task: 'Run a job',
  browser_snapshot: 'Inspect a page',
  connector_call: 'Use a connector',
  desktop: 'Use virtual desktop',
}

export const RUN_OUTCOME_LABELS: Record<RunOutcome, string> = {
  ok: 'Completed',
  failed: 'Failed',
  interrupted: 'Interrupted',
  running: 'Running',
}

export function channelLabel(channel: string, lang: Locale = 'en'): string {
  if (channel === 'telegram') return t(lang, 'channel.telegram')
  if (channel === 'whatsapp') return t(lang, 'channel.whatsapp')
  if (channel === 'webhook') return t(lang, 'channel.webhook')
  if (channel === 'ntfy') return t(lang, 'channel.ntfy')
  return channel
}

export function toolDescription(tool: string): string {
  return tool in TOOL_DESCRIPTIONS
    ? TOOL_DESCRIPTIONS[tool as ToolName]
    : 'Uses the gateway policy and approval rules.'
}

export function toolLabel(tool: string): string {
  return tool in TOOL_LABELS ? TOOL_LABELS[tool as ToolName] : tool.replaceAll('_', ' ')
}

export function runOutcomeLabel(outcome: string, lang: Locale = 'en'): string {
  if (outcome === 'ok') return t(lang, 'outcome.ok')
  if (outcome === 'failed') return t(lang, 'outcome.failed')
  if (outcome === 'interrupted') return t(lang, 'outcome.interrupted')
  if (outcome === 'running') return t(lang, 'outcome.running')
  return outcome
}

export function runOutcomeTone(outcome: string): 'approved' | 'denied' | 'pending' {
  if (outcome === 'ok') return 'approved'
  if (['failed', 'denied', 'rejected', 'interrupted'].includes(outcome)) return 'denied'
  return 'pending'
}

export function approvalPath(a: { args: ApprovalArgs; tool: string }): string {
  return a.args.path || a.args.name || a.tool
}

export function approvalSummary(a: { args: ApprovalArgs; tool: string }): string {
  if (a.tool === 'write_file') {
    const size = new TextEncoder().encode(a.args.content || '').length
    return `Writes ${size} bytes to ${a.args.path || 'a workspace file'}.`
  }
  if (a.tool === 'read_file') return `Reads ${a.args.path || 'a workspace file'}.`
  if (a.tool === 'list_files') return `Lists ${a.args.path || 'the workspace root'}.`
  if (a.tool === 'git_status') return 'Shows short Git status.'
  if (a.tool === 'git_diff') return 'Summarizes unstaged Git changes by file.'
  if (a.tool === 'run_task') return `Runs registered job ${a.args.name || 'task'}.`
  if (a.tool === 'browser_snapshot')
    return `Runs registered browser job ${a.args.name || 'snapshot'}.`
  if (a.tool === 'connector_call')
    return `Calls registered connector ${a.args.name || 'connector'}.`
  if (a.tool === 'memory_save') return 'Saves a shared note.'
  if (a.tool === 'handoff_create') return 'Saves a shared handoff.'
  return `Requests ${a.tool}.`
}
export type Channels = Record<Channel, { configured: boolean; enabled: boolean }> & {
  share_paths: boolean
  owner_chat: boolean
}
export type UpdateCheck = {
  current: string
  latest: string
  update_available: boolean
  release_url: string | null
  release_name: string | null
  prerelease: boolean
  checked_at: number
}

export type Snapshot = {
  locked: boolean
  channels: Channels
  workspace: string
  version: string
  release: {
    version: string
    commit: string
    notes: string[]
    update_check: { status: string; available: boolean | null }
  }
  ai: ModelStatus
  endpoint: string
  local_endpoint: string
  tunnels: string[]
  reverse_tunnel: {
    configured: boolean
    host: string | null
    server: string | null
    endpoint: string | null
    state: string
    error: string | null
    connected_at: number | null
  }
  oauth: {
    configured: boolean
    host?: string
    issuer?: string
    subject?: string
    client_id?: string
  }
  quick_tunnel: {
    configured: boolean
    enabled: boolean
    provider: string
    providers: { id: string; available: boolean; reason: string | null }[]
    state: string
    endpoint: string | null
    host: string | null
    error: string | null
  }
  concurrency: {
    limits: { agents: number; calls: number; idle_seconds: number; tunnels: number }
    active: { id: number; running: number; remaining: number | null }[]
  }
  history: {
    enabled: boolean
    checkpoints: { id: number; at: number; actor: string; path: string; new: number }[]
    runs: {
      id: number
      at: number
      actor: string
      tool: string
      outcome: RunOutcome | (string & {})
      ms: number | null
    }[]
  }
  policy: Policy
  agents: {
    id: number
    name: string
    expires: number | null
    readonly: number
    scope: { tools: string[]; jobs: string[] } | null
  }[]
  approvals: {
    id: string
    agent: number
    name: string
    tool: ToolName | (string & {})
    args: ApprovalArgs
    deliveries: Record<string, 'queued' | 'sent' | 'failed'>
    state: string
    expires: number
  }[]
  events: { actor: string; operation: string; outcome: string; at: number }[]
  memory: { id: number; body: string; author: string; created: number; kind: string }[]
  workflows: {
    name: string
    id: number
    minutes: number
    steps: string[]
    next_at: number | null
    last_at: number | null
    position: number
    state: string
  }[]
  desktop: string | null
  hardware: { total_memory_mb: number | null; cpus: number | null }
  vault: { unlocked: boolean; entries: Record<string, { enabled: boolean; stored: boolean }> }
  jobs: Record<
    string,
    {
      connector?: { kind: string; view?: string; repository?: string }
      container: { image: string; memory_mib: number } | null
      workflow_only: boolean
      program: string
      tool: string
      args: string[]
      seconds: number
    }
  >
}
type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>
type TauriGlobal = {
  __TAURI__?: { core?: { invoke?: Invoke } }
  __TAURI_INTERNALS__?: { invoke?: Invoke }
}

function tauriInvoke(): Invoke | null {
  if (typeof window === 'undefined') return null
  const scope = window as unknown as TauriGlobal
  return scope.__TAURI__?.core?.invoke ?? scope.__TAURI_INTERNALS__?.invoke ?? null
}

export function isDesktop(): boolean {
  return tauriInvoke() !== null
}

export type DesktopStatus = {
  ready: boolean
  error?: string | null
  home?: string
  admin_port?: number
  mcp_port?: number
  gateway_running?: boolean
}

export async function desktopStatus(): Promise<DesktopStatus> {
  const invoke = tauriInvoke()
  if (!invoke) return { ready: false }
  try {
    return (await invoke('desktop_status')) as DesktopStatus
  } catch (e) {
    return { ready: false, error: e instanceof Error ? e.message : String(e) }
  }
}

export async function request<T>(key: string, op: string, args: unknown = {}): Promise<T> {
  const lang = get(locale)
  const invoke = tauriInvoke()
  if (invoke) {
    try {
      return (await invoke('owner_request', { op, args })) as T
    } catch (e) {
      const message = typeof e === 'string' ? e : e instanceof Error ? e.message : 'Request failed'
      throw new Error(friendlyError(message || t(lang, 'err.requestFailed'), lang))
    }
  }
  let response: Response
  try {
    response = await fetch('/api/' + op, {
      method: 'POST',
      body: JSON.stringify(args),
      headers: { 'Content-Type': 'application/json', Authorization: 'Bearer ' + key.trim() },
    })
  } catch {
    throw new Error(friendlyError('', lang))
  }
  if (response.status === 401) throw new Error(friendlyError('Check your owner key and try again.', lang))
  if (!response.ok) {
    const body = await response.json().catch(() => ({}))
    throw new Error(friendlyError(body.error || '', lang))
  }
  return response.json()
}
export const timestamp = (t: number) =>
  new Date(t * 1000).toLocaleString([], {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })

export type Provider = 'ollama' | 'compatible'
export type Task = 'embedding' | 'chat'
export type Mode = 'semantic' | 'hybrid' | 'keyword'
export type Model = { name: string; provider: Provider; endpoint: string; allow_remote: boolean }
export type Settings = {
  embedding: Model | null
  chat: Model | null
  mode: Mode
  threshold: number
  retention_days: number
}
export type ModelStatus = {
  settings: Settings
  dimensions: number
  indexed: number
  total: number
  endpoints: Record<Task, Record<Provider, { base: string; remote: boolean }>>
}
export type Entry = {
  id: number
  kind: string
  text: string
  author: string
  created: number
  score?: number
}
export type ConsoleProps = {
  owner: string
  ai: ModelStatus
  refresh: () => Promise<void>
  navigate: (name: string) => void
}
