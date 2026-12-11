# Hybrid LLM Chat

> **English summary:** Hybrid LLM Chat is a proof of concept that runs a local model (Qwen3 1.7B via Ollama) and measures latency, token usage and API cost per request, to find out when a local model can replace paid cloud LLM calls. The backend is written in Rust (Axum) with PostgreSQL, and the React + TypeScript frontend streams answers over Server-Sent Events (SSE). Unit tests run without external services, and an end-to-end Playwright test exercises the full stack against the real local model, with no mocked LLM responses. Cloud providers and automatic routing are planned but not implemented yet.

PoC para medir quando um modelo local atende solicitações com qualidade suficiente e reduz chamadas pagas a LLMs cloud. A primeira versão usa **Qwen3 1.7B no Ollama**, Rust/Axum, PostgreSQL e React. Funciona sem chave de API. Cloud está não configurado; Auto permanece desativado. RAG está fora do escopo deste MVP.

```mermaid
flowchart LR
  UI[React + TypeScript] -->|REST + SSE| API[Axum / ChatService]
  API --> DB[(PostgreSQL)]
  API --> LP[LlmProvider]
  LP --> Ollama[OllamaProvider]
  Ollama --> Model[Qwen3 1.7B local]
  LP -. futura implementação .-> Cloud[CloudProvider]
```

## Requisitos

- Windows 10/11, Node.js 20+, npm, Rust stable e Cargo. Para compilar no Windows, use Visual Studio C++ Build Tools (alvo MSVC) ou WinLibs POSIX/MSVCRT e o alvo Rust GNU.
- Docker Desktop com engine Linux para PostgreSQL, ou PostgreSQL 16 instalado localmente.
- Ollama para Windows e modelo `qwen3:1.7b`. GPU NVIDIA e CUDA não são necessários. O modelo é pequeno, mas inferência em CPU ainda pode demorar.

## Início rápido

No PowerShell, a partir da raiz do projeto:

```powershell
Copy-Item .env.example .env
docker compose up -d postgres
ollama pull qwen3:1.7b
```

Se a API do Ollama não estiver ativa, execute `ollama serve` em outro terminal antes de `ollama pull`. No Windows, a instalação do Ollama normalmente já inicia o serviço. Em terminais separados:

```powershell
cargo run --manifest-path backend/Cargo.toml
```

```powershell
Set-Location frontend
npm install
npm run dev
```

Abra <http://localhost:5173>. Caso o Ollama já esteja em execução no Windows, `ollama serve` pode indicar que a porta está ocupada; isso é esperado. As migrations são aplicadas automaticamente pelo backend. O banco de desenvolvimento usa a senha definida no Compose; altere-a antes de utilizar em outra rede ou ambiente.

Se não houver MSVC Build Tools no Windows, instale a alternativa sem administrador e use o script de desenvolvimento:

```powershell
winget install --id BrechtSanders.WinLibs.POSIX.MSVCRT --exact --scope user
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
powershell -ExecutionPolicy Bypass -File .\scripts\rust-windows.ps1 run
```

O script configura GCC, linker e Cargo apenas para a execução iniciada. Os artefatos ficam em `%LOCALAPPDATA%\hybrid-llm-chat-target`, pois o linker GNU não lida bem com espaços e acentos no caminho do projeto. Os comandos de validação do backend abaixo também podem ser chamados com ele, por exemplo `powershell -ExecutionPolicy Bypass -File .\scripts\rust-windows.ps1 test --jobs 2`.

## Configuração

Copie `.env.example` para `.env` na raiz. Não versionar `.env`. O frontend usa proxy do Vite para a API na porta 3000 durante desenvolvimento.

| Variável | Padrão | Uso |
|---|---|---|
| `DATABASE_URL` | `postgres://hybrid:hybrid_dev@127.0.0.1:5432/hybrid_llm_chat` | Obrigatória; conexão PostgreSQL |
| `OLLAMA_BASE_URL` | `http://localhost:11434` | Endereço do Ollama |
| `OLLAMA_MODEL` | `qwen3:1.7b` | Nome exato do modelo instalado |
| `BACKEND_PORT` | `3000` | Porta da API |
| `FRONTEND_URL` | `http://localhost:5173` | Origem permitida em CORS |
| `RUST_LOG` | `info` | Filtro de logs |

Cloud não é exigido nesta versão. Chaves de OpenAI ou Azure só serão necessárias quando os provedores futuros forem implementados; não preencha valores fictícios.

## API

| Método | Rota | Descrição |
|---|---|---|
| GET | `/health` | Liveness da API |
| GET | `/api/runtime/status` | Estado do banco, Ollama e modelo |
| GET | `/api/conversations` | Até 200 conversas recentes |
| POST | `/api/conversations` | Cria conversa |
| GET | `/api/conversations/{id}` | Conversa e mensagens |
| DELETE | `/api/conversations/{id}` | Exclui conversa, mensagens e execuções |
| POST | `/api/conversations/{id}/messages` | Envia `{ "content": "...", "mode": "LOCAL" }`; retorna SSE |
| GET | `/api/metrics/summary` | Métricas agregadas |

O endpoint de mensagens retorna eventos SSE `delta` (`{"text":"..."}`), `done` (provider, modelo, latência, tokens e custo de API), ou `error` (`code`, `message`). O usuário é salvo antes da geração; a resposta final e a execução são salvas juntas quando a geração termina. Em falha, a execução registra o tipo de erro. Se o navegador interromper a conexão, a geração é cancelada e registrada. O modo `LOCAL` é o único aceito hoje; `CLOUD` e `AUTO` retornam erro explícito.

Mensagens vazias e mensagens acima de 8.000 caracteres são recusadas. A API escuta em `127.0.0.1` e CORS aceita somente `FRONTEND_URL`. Não há autenticação, portanto não exponha esta PoC na rede pública.

## Métricas e interpretação

`estimated_cost_usd = 0` para o provedor local significa **custo de API zero**, não custo total de infraestrutura zero. Latência e tokens, quando enviados pelo Ollama, são medidos. Economia estimada permanece `null` até existir uma base real de preços cloud para comparação. Não há valores inventados.

## Validação

```powershell
cargo fmt --manifest-path backend/Cargo.toml --check
cargo clippy --manifest-path backend/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path backend/Cargo.toml
cargo build --manifest-path backend/Cargo.toml
Set-Location frontend
npm run lint
npm run typecheck
npm test
npm run build
```

`docker compose config` valida a configuração do banco. Após iniciar os serviços, teste o fluxo pela interface: crie uma conversa, pergunte “Explique de forma simples o que é RAG.”, acompanhe os chunks, recarregue e confira histórico e métricas.

## E2E / Full-stack smoke test

O teste em `frontend/e2e/chat.real.spec.ts` usa navegador Chromium, frontend React, backend Rust, PostgreSQL, Ollama e o modelo real `qwen3:1.7b`. Não substitui a resposta da LLM por mock. Como a inferência por CPU pode demorar, o teste aguarda o estado da interface por até 120 segundos e usa um limite total de 180 segundos.

No PowerShell, a partir da raiz do projeto:

1. Inicie o Docker Desktop e o PostgreSQL: `docker compose up -d postgres`.
2. Confirme que Ollama está ativo e que `ollama list` mostra `qwen3:1.7b`. Caso a API do Ollama não esteja rodando, execute `ollama serve` em outro terminal. Para baixar o modelo uma única vez, use `ollama pull qwen3:1.7b`.
3. Inicie o backend em um terminal: `powershell -ExecutionPolicy Bypass -File .\scripts\rust-windows.ps1 run` nesta máquina, ou `cargo run --manifest-path backend/Cargo.toml` com MSVC configurado.
4. Inicie o frontend em outro terminal: `Set-Location frontend; npm install; npm run dev`.
5. Na primeira execução, instale o navegador: `Set-Location frontend; npx playwright install chromium`.
6. Execute o teste em outro terminal dentro de `frontend`: `npm run test:e2e`.

O teste exige que os serviços estejam ativos antes de começar. Por padrão, usa `http://127.0.0.1:5173`; defina `PLAYWRIGHT_BASE_URL` para outra origem, se necessário. Após verificar o reload, o teste remove a conversa que criou para manter o histórico limpo. O relatório HTML fica em `frontend/playwright-report/` e pode ser aberto com `npm run test:e2e:report`. Em falhas, screenshot e trace ficam em `frontend/test-results/`. Em sucesso, a captura `chat-local-concluido.png` também fica nos resultados do teste. Essas pastas são ignoradas pelo Git.

## Solução de problemas

- **PostgreSQL indisponível:** inicie o Docker Desktop, rode `docker compose up -d postgres`, confira `docker compose ps` e `DATABASE_URL`. O backend exige banco ativo na inicialização.
- **Ollama offline:** instale Ollama para Windows, rode `ollama serve` se necessário e confira `http://localhost:11434/api/tags`.
- **Modelo ausente:** `ollama pull qwen3:1.7b`; o nome deve coincidir com `OLLAMA_MODEL`.
- **Resposta lenta:** CPU é o recurso principal nesta máquina. Feche aplicativos que ocupam muita RAM. O contexto configurado para o Ollama é de 4096 tokens, e o modo de raciocínio está desativado para reduzir a latência inicial.
- **Porta ocupada:** ajuste `BACKEND_PORT` e o proxy em `frontend/vite.config.ts` de forma correspondente; para a UI, ajuste `FRONTEND_URL` se trocar a porta do Vite.
- **Erro após interrupção:** a pergunta permanece no histórico e a execução é registrada como falha; envie uma nova mensagem para tentar novamente.

## Estrutura e próximos passos

- `backend/`: API Rust, domínio, provedor, serviços, repositório e migrations.
- `frontend/`: interface React, cliente API, parser SSE e estilos.
- `docs/`: [arquitetura](docs/architecture.md), [roadmap RAG](docs/rag-roadmap.md), [roadmap cloud](docs/cloud-roadmap.md) e [plano de benchmark](docs/benchmark-plan.md).

Próximo passo: executar um conjunto de perguntas representativas, avaliar qualidade manualmente e registrar métricas antes de definir regras de encaminhamento para cloud.
