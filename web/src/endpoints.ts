export function connectionEndpoint(base: string, id: number): string {
  try {
    const url = new URL(base)
    url.pathname = `/mcp/${id}`
    url.search = ''
    url.hash = ''
    return url.toString()
  } catch {
    return `${base.replace(/\/+$/, '')}/mcp/${id}`
  }
}
