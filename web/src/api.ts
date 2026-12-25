export type Policy = {
  rules: Record<string, 'allow' | 'ask' | 'deny'>
  no_lease: boolean
  readonly: boolean
  lease_minutes: number
  approval_minutes: number
  paused: boolean
}
export type Channel = 'telegram' | 'whatsapp' | 'webhook' | 'ntfy'
export type Channels = Record<Channel, { configured: boolean; enabled: boolean }> & {
  share_paths: boolean
  owner_chat: boolean
}
export type Snapshot = {
  locked: boolean
  channels: Channels
  workspace: string
  version: string
  ai: ModelStatus
  endpoint: string
  local_endpoint: string
  tunnels: string[]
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
      outcome: string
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
    tool: string
    args: Record<string, string>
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
export async function request<T>(key: string, op: string, args: unknown = {}): Promise<T> {
  const response = await fetch('/api/' + op, {
    method: 'POST',
    body: JSON.stringify(args),
    headers: { 'Content-Type': 'application/json', Authorization: 'Bearer ' + key.trim() },
  })
  if (response.status === 401) throw new Error('Check your owner key and try again.')
  if (!response.ok) throw new Error((await response.json()).error || 'Request failed')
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
