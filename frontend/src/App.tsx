import { useEffect, useRef, useState, type FormEvent } from 'react'
import Markdown from 'react-markdown'
import remarkGfm from 'remark-gfm'
import { api, streamMessage, type Conversation, type Detail, type Metrics, type Runtime } from './api'

function errorText(error: unknown): string { return error instanceof Error ? error.message : 'Ocorreu um erro inesperado.' }

function App() {
  const [conversations, setConversations] = useState<Conversation[]>([])
  const [activeId, setActiveId] = useState<string | null>(null)
  const [detail, setDetail] = useState<Detail | null>(null)
  const [runtime, setRuntime] = useState<Runtime | null>(null)
  const [metrics, setMetrics] = useState<Metrics | null>(null)
  const [draft, setDraft] = useState('')
  const [streaming, setStreaming] = useState('')
  const [pendingUser, setPendingUser] = useState('')
  const [busy, setBusy] = useState(false)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')
  const controller = useRef<AbortController | null>(null)
  const bottom = useRef<HTMLDivElement | null>(null)

  useEffect(() => {
    let cancelled = false
    async function load() {
      const [listResult, statusResult, metricsResult] = await Promise.allSettled([api.conversations(), api.status(), api.metrics()])
      if (cancelled) return
      if (listResult.status === 'fulfilled') {
        setConversations(listResult.value)
        if (listResult.value[0]) {
          setActiveId(listResult.value[0].id)
          try { setDetail(await api.detail(listResult.value[0].id)) } catch (err) { setError(errorText(err)) }
        }
      } else { setError(errorText(listResult.reason)) }
      if (statusResult.status === 'fulfilled') setRuntime(statusResult.value)
      if (metricsResult.status === 'fulfilled') setMetrics(metricsResult.value)
      setLoading(false)
    }
    void load()
    return () => { cancelled = true; controller.current?.abort() }
  }, [])

  useEffect(() => { bottom.current?.scrollIntoView({ behavior: 'smooth' }) }, [detail?.messages.length, streaming, pendingUser])

  async function refresh(id: string) {
    const [updated, list, summary, status] = await Promise.allSettled([api.detail(id), api.conversations(), api.metrics(), api.status()])
    if (updated.status === 'fulfilled') setDetail(updated.value)
    if (list.status === 'fulfilled') setConversations(list.value)
    if (summary.status === 'fulfilled') setMetrics(summary.value)
    if (status.status === 'fulfilled') setRuntime(status.value)
  }

  async function create() {
    if (busy) return
    setError('')
    try {
      const conversation = await api.create()
      setConversations(current => [conversation, ...current])
      setActiveId(conversation.id)
      setDetail({ conversation, messages: [], executions: [] })
    } catch (err) { setError(errorText(err)) }
  }

  async function select(id: string) {
    if (busy || id === activeId) return
    setActiveId(id)
    setDetail(null)
    setError('')
    try { setDetail(await api.detail(id)) } catch (err) { setError(errorText(err)) }
  }

  async function remove(id: string) {
    if (busy) return
    if (!window.confirm('Excluir esta conversa e todas as mensagens?')) return
    try {
      await api.delete(id)
      const next = conversations.filter(item => item.id !== id)
      setConversations(next)
      if (id === activeId) {
        setActiveId(next[0]?.id ?? null)
        setDetail(next[0] ? await api.detail(next[0].id) : null)
      }
      setError('')
    } catch (err) { setError(errorText(err)) }
  }

  async function send(event: FormEvent) {
    event.preventDefault()
    const content = draft.trim()
    if (!content || busy || controller.current || !activeId || content.length > 8000) return
    setDraft('')
    setError('')
    setPendingUser(content)
    setStreaming('')
    setBusy(true)
    const request = new AbortController()
    controller.current = request
    try {
      await streamMessage(activeId, content, request.signal, text => setStreaming(current => current + text))
    } catch (err) {
      setError(request.signal.aborted ? 'Geração cancelada.' : errorText(err))
    } finally {
      controller.current = null
      setBusy(false)
      setPendingUser('')
      setStreaming('')
      await refresh(activeId)
    }
  }

  const status = !runtime ? 'Status indisponível' : !runtime.database ? 'PostgreSQL indisponível' : !runtime.ollama ? 'Ollama offline' : !runtime.model_available ? `Modelo ${runtime.model} ausente` : 'Pronto para conversar'

  return <div className="app-shell">
    <aside className="sidebar">
      <div className="brand"><span className="brand-mark">H</span><div><strong>Hybrid LLM Chat</strong><small>Inferência local</small></div></div>
      <button className="new-button" onClick={() => void create()} disabled={busy}>+ Nova conversa</button>
      <div className="section-label">CONVERSAS</div>
      <nav className="conversation-list" aria-label="Histórico de conversas">
        {conversations.length === 0 && <p className="empty-list">Nenhuma conversa ainda.</p>}
        {conversations.map(item => <div className={`conversation-row ${activeId === item.id ? 'selected' : ''}`} key={item.id}>
          <button className="conversation-name" onClick={() => void select(item.id)} disabled={busy} title={item.title}>{item.title}</button>
          <button className="delete-button" onClick={() => void remove(item.id)} disabled={busy} aria-label={`Excluir ${item.title}`} title="Excluir conversa">×</button>
        </div>)}
      </nav>
      <div className="sidebar-footer"><span className="status-dot" data-ready={status === 'Pronto para conversar'} />{status}</div>
    </aside>
    <main className="main-panel">
      <header className="topbar">
        <div><div className="eyebrow">CONVERSA</div><h1>{detail?.conversation.title ?? 'Chat local'}</h1></div>
        <div className="model-badge"><span>LOCAL</span><strong>{runtime?.model ?? 'Carregando modelo'}</strong></div>
      </header>
      <div className="content-scroll">
        {error && <div className="error-banner" role="alert">{error}<button onClick={() => setError('')} aria-label="Fechar aviso">×</button></div>}
        {runtime && (!runtime.database || !runtime.ollama || !runtime.model_available) && <div className="notice">{status}. Consulte o README para configurar os serviços locais.</div>}
        {loading ? <div className="welcome">Carregando conversas...</div> : !activeId ? <div className="welcome"><div className="welcome-icon">✦</div><h2>Seu laboratório de IA local</h2><p>Crie uma conversa para testar o modelo no seu computador e acompanhar os resultados.</p><button onClick={() => void create()}>Iniciar conversa</button></div> : !detail ? <div className="welcome">Carregando mensagens...</div> : <div className="messages">
          {detail.messages.length === 0 && !pendingUser && <div className="welcome inner"><div className="welcome-icon">✦</div><h2>Faça sua primeira pergunta</h2><p>As respostas são geradas localmente pelo Ollama e ficam salvas no PostgreSQL.</p></div>}
          {detail.messages.map(message => { const run = detail.executions.find(item => item.message_id === message.id); return <article className={`message ${message.role}`} aria-label={message.role === 'assistant' ? 'Resposta do assistente' : 'Mensagem do usuário'} key={message.id}>
            <div className="avatar">{message.role === 'user' ? 'Você' : '✦'}</div>
            <div className="message-body"><div className="message-heading">{message.role === 'user' ? 'Você' : 'Assistente'}{message.role === 'assistant' && <span className="local-tag">LOCAL · {message.model}</span>}</div><div className="message-content" data-testid={message.role === 'assistant' ? 'assistant-content' : undefined}>{message.role === 'assistant' ? <Markdown remarkPlugins={[remarkGfm]}>{message.content}</Markdown> : message.content}</div>{run && <details className="run-details"><summary>Detalhes da resposta</summary><div>Provedor: {run.provider} · Modelo: {run.model} · Latência: {(run.latency_ms / 1000).toFixed(1)} s · Tokens: {run.prompt_tokens ?? '—'} entrada / {run.completion_tokens ?? '—'} saída · Custo de API: US$ {run.api_cost_usd.toFixed(2)}</div></details>}</div>
          </article> })}
          {pendingUser && <article className="message user" aria-label="Mensagem do usuário"><div className="avatar">Você</div><div className="message-body"><div className="message-heading">Você</div><div className="message-content">{pendingUser}</div></div></article>}
          {busy && <article className="message assistant" aria-label="Resposta em geração"><div className="avatar">✦</div><div className="message-body"><div className="message-heading">Assistente <span className="local-tag">LOCAL · {runtime?.model ?? 'Modelo local'}</span></div><div className="message-content streaming-content" role="status" aria-label="Resposta em geração">{streaming || <span className="generating">Gerando resposta...</span>}</div></div></article>}
          <div ref={bottom} />
        </div>}
      </div>
      <div className="composer-area"><form className="composer" onSubmit={event => void send(event)}>
        <textarea value={draft} onChange={event => setDraft(event.target.value)} onKeyDown={event => { if (event.key === 'Enter' && !event.shiftKey) { event.preventDefault(); event.currentTarget.form?.requestSubmit() } }} placeholder={activeId ? 'Digite sua mensagem...' : 'Crie uma conversa para começar'} disabled={!activeId || busy} maxLength={8000} rows={2} aria-label="Mensagem" />
        {busy ? <button type="button" className="cancel-button" onClick={() => controller.current?.abort()}>Cancelar</button> : <button type="submit" disabled={!activeId || !draft.trim()}>Enviar ↗</button>}
      </form><div className="composer-hint">Enter para enviar · Shift+Enter para nova linha · Inferência local por CPU</div></div>
    </main>
    <aside className="insights" aria-label="Métricas e modos de execução"><div className="eyebrow">VISÃO GERAL</div><h2>Execuções</h2><div className="metric-card"><small>Total</small><strong data-testid="metric-total">{metrics?.total ?? '—'}</strong></div><div className="metric-grid"><div className="metric-card"><small>Concluídas</small><strong>{metrics?.successes ?? '—'}</strong></div><div className="metric-card"><small>Falhas</small><strong>{metrics?.errors ?? '—'}</strong></div></div><div className="metric-card"><small>Latência média</small><strong>{metrics?.avg_latency_ms == null ? '—' : `${(metrics.avg_latency_ms / 1000).toFixed(1)} s`}</strong></div><div className="metric-card"><small>Custo de API</small><strong>{metrics ? `US$ ${metrics.api_cost_usd.toFixed(2)}` : '—'}</strong></div><p className="cost-note">O uso local não gera cobrança de API. Energia e hardware não estão incluídos.</p><div className="section-label modes-title">MODOS DE EXECUÇÃO</div><div className="mode-row"><div><strong>LOCAL</strong><small>{runtime?.model ?? 'Carregando modelo'}</small></div><span className={`mode-state ${runtime?.database && runtime.ollama && runtime.model_available ? 'active' : ''}`}>{!runtime ? 'Verificando' : runtime.database && runtime.ollama && runtime.model_available ? 'Ativo' : 'Indisponível'}</span></div><div className="mode-row"><strong>CLOUD</strong><span className="mode-state">Não configurado</span></div><div className="mode-row"><strong>AUTO</strong><span className="mode-state">Desativado</span></div></aside>
  </div>
}

export default App
