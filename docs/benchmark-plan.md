# Plano de benchmark

## Objetivo

Determinar por tipo de solicitação quando o modelo local entrega qualidade aceitável com menor custo de API. Nenhuma conclusão deve ser feita antes da coleta.

## Conjunto de testes

Montar perguntas reais anonimizadas em categorias: explicação simples, resumo, escrita, código, raciocínio, informação especializada e contexto longo. Congelar prompts, versão dos modelos, parâmetros de geração e hardware. Usar a mesma entrada para local e cloud e executar múltiplas repetições. Separar um conjunto de desenvolvimento e outro de avaliação final.

## Medidas

| Medida | Como obter |
|---|---|
| Qualidade da resposta | Avaliação humana cega com rubrica de correção, completude e utilidade; dupla avaliação para amostra |
| Latência | Tempo até primeiro token e tempo total, com percentis p50/p95 |
| Tokens | Contagens informadas pelos providers; registrar indisponível quando não houver |
| Custo de API | Preço datado por milhão de tokens multiplicado pelo uso medido |
| RAM e CPU | Medição por processo e sistema durante inferência, com linha de base em repouso |
| Erros e fallback | Execuções com falha e razões; quantidade e resultado dos encaminhamentos |

Executar testes com a máquina em condição comparável, registrar apps concorrentes, temperatura/energia quando possível e aquecimento do modelo. Definir um limiar de qualidade por categoria antes de examinar os resultados. Comparar distribuição, não apenas média. Economia estimada de API deve ser calculada apenas com preços e tokens verificados; custo total local inclui hardware, energia e operação e é relatório separado.

