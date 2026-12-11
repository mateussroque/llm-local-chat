import { parseSseStream } from './sse'

export interface Conversation { id: string; title: string; created_at: string; updated_at: string }
export interface Message { id: string; conversation_id: string; role: 'user' | 'assistant'; content: string; provider: string | null; model: string | null; created_at: string }
export interface Execution { message_id: string | null; provider: string; model: string; latency_ms: number; prompt_tokens: number | null; completion_tokens: number | null; api_cost_usd: number; success: boolean; error_type: string | null }
export interface Detail { conversation: Conversation; messages: Message[]; executions: Execution[] }
export interface Runtime { database: boolean; ollama: boolean; model_available: boolean; provider: string; model: string; mode: 'LOCAL'; cloud_configured: boolean; auto_available: boolean }
export interface Metrics { total: number; local: number; cloud: number; auto: number; successes: number; errors: number; fallbacks: number; avg_latency_ms: number | null; prompt_tokens: number; completion_tokens: number; api_cost_usd: number; estimated_savings_usd: number | null }
export interface DoneEvent { provider: string; model: string; mode: string; latency_ms: number; prompt_tokens: number | null; completion_tokens: number | null; api_cost_usd: number }

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  let response: Response
  try { response = await fetch(url, init) } catch { throw new Error('Não foi possível conectar ao backend. Verifique se ele está em execução.') }
  if (!response.ok) {
    const body = await response.json().catch(() => null) as { message?: string } | null
    throw new Error(body?.message ?? `Erro HTTP ${response.status}`)
  }
  if (response.status === 204) return undefined as T
  return response.json() as Promise<T>
}

export const api = {
  status: () => request<Runtime>('/api/runtime/status'),
  metrics: () => request<Metrics>('/api/metrics/summary'),
  conversations: () => request<Conversation[]>('/api/conversations'),
  create: () => request<Conversation>('/api/conversations', { method: 'POST' }),
  detail: (id: string) => request<Detail>(`/api/conversations/${id}`),
  delete: (id: string) => request<void>(`/api/conversations/${id}`, { method: 'DELETE' }),
}

export async function streamMessage(id: string, content: string, signal: AbortSignal, onDelta: (text: string) => void): Promise<DoneEvent> {
  let response: Response
  try {
    response = await fetch(`/api/conversations/${id}/messages`, {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ content, mode: 'LOCAL' }), signal,
    })
  } catch (error) {
    if (signal.aborted) throw error
    throw new Error('Não foi possível conectar ao backend.')
  }
  if (!response.ok) {
    const body = await response.json().catch(() => null) as { message?: string } | null
    throw new Error(body?.message ?? `Erro HTTP ${response.status}`)
  }
  if (!response.body) throw new Error('O navegador não conseguiu ler o streaming.')
  for await (const event of parseSseStream(response.body)) {
    if (event.event === 'delta') onDelta((JSON.parse(event.data) as { text: string }).text)
    if (event.event === 'error') throw new Error((JSON.parse(event.data) as { message: string }).message)
    if (event.event === 'done') return JSON.parse(event.data) as DoneEvent
  }
  throw new Error('A conexão foi encerrada antes da resposta terminar.')
}
