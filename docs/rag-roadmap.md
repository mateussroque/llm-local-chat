# Roadmap de RAG

RAG não faz parte da primeira versão. A evolução prevista é: upload de PDF → extração de texto e páginas → normalização → chunking → embeddings locais → PostgreSQL com pgvector → busca por similaridade → contexto com limites de tokens → `LlmProvider` → resposta com referências de página.

Uma migration futura pode criar `documents` (id, nome, hash, data de ingestão, número de páginas, metadata) e `document_chunks` (id, document_id, página, texto, ordem, embedding, metadata). O hash permite detectar reingestão. O índice vetorial só deve ser escolhido depois de medir volume e dimensão dos embeddings. Texto extraído deve ser tratado como dado não confiável e isolado das instruções do sistema.

Antes de implementar, escolher um modelo de embedding local compatível com a máquina, medir RAM/latência de ingestão e busca, definir tamanho e sobreposição de chunks, e construir um conjunto de perguntas com fontes esperadas. As respostas devem citar documentos e páginas recuperadas. Documentos não devem ser enviados a serviços cloud sem uma decisão explícita de privacidade.

