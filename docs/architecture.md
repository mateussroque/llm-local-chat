# Arquitetura

O frontend usa REST para conversas, status e métricas, e `fetch` com SSE para receber tokens da geração. O backend Axum valida entradas e delega a geração a `ChatService`. O domínio usa a interface `LlmProvider`, implementada agora por `OllamaProvider`. SQLx executa consultas parametrizadas e migrations no startup.

```mermaid
sequenceDiagram
  participant UI as React
  participant API as Axum
  participant DB as PostgreSQL
  participant LLM as OllamaProvider
  UI->>API: POST /conversations/{id}/messages
  API->>DB: Salva mensagem do usuário
  API-->>UI: Abre SSE
  API->>LLM: /api/chat stream=true
  loop chunks
    LLM-->>API: fragmento
    API-->>UI: evento delta
  end
  LLM-->>API: done + contagem de tokens
  API->>DB: Transação: resposta e execução
  API-->>UI: evento done
  UI->>API: Recarrega conversa e métricas
```

O serviço mantém no máximo 20 mensagens recentes no contexto enviado ao modelo; todo o histórico continua no PostgreSQL. O limite de contexto do Ollama é 4096 tokens. Se o cliente desconectar, o serviço descarta o stream de inferência e registra erro `cancelled`. Falhas do Ollama geram um evento compreensível e um registro de execução sem resposta. O backend não grava o texto da conversa nos logs.

As tabelas `conversations`, `messages` e `executions` usam UUID, chaves estrangeiras, índices e constraints. `executions.execution_mode` registra o modo efetivo da execução. A tabela já contém provider, modelo, tokens, custo de API, fallback, sucesso e tipo de erro para comparações futuras. Ainda não existe uma cotação cloud confiável; por isso economia estimada é nula.

O serviço abre a API apenas em loopback e configura CORS para a origem do Vite. Sem autenticação, o projeto se destina a uso local. A senha do Compose é apenas para desenvolvimento.

Decisões relevantes: não existe orquestrador externo, fila nem serviço de cache. O streaming SSE é suficiente para respostas unidirecionais. Cloud e RAG entram pelas interfaces existentes e por migrations futuras. O estado de seleção da UI fica no navegador; as conversas são reconstruídas a partir do banco a cada carregamento.

