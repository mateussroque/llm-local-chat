# Roadmap cloud e modo AUTO

Adicionar implementações de `LlmProvider` para OpenAI, Azure OpenAI ou outro serviço somente quando houver uma necessidade medida e credenciais válidas. Configuração por variáveis de ambiente; nunca persistir nem registrar chaves. As implementações devem normalizar chunks, uso de tokens, erros, timeout e metadados de modelo para o mesmo contrato do serviço de chat.

O modo `CLOUD` será habilitado apenas quando o provider escolhido estiver configurado. O modo `AUTO` poderá encaminhar a requisição localmente e recorrer a cloud mediante regras explícitas: serviço local offline, modelo ausente, timeout, contexto maior que o limite configurado ou regra de negócio. Cada tentativa deverá ser registrada para medir fallback e custo. É preciso evitar repetição automática após uma resposta parcial já enviada ao cliente.

Antes de calcular economia, registrar preço por modelo e data, tokens de entrada e saída e uma estimativa equivalente para cada execução local. `actual_api_cost` soma cobranças de cloud; `cloud_only_estimate` aplica preços à mesma carga; a diferença produz economia potencial de API. O custo de infraestrutura local deve ser analisado separadamente. Não implementar seleção por classificador sem dados de benchmark.

