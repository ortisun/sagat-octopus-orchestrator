# Pagamento fictício na Livraria Aurora

Uma compra de R$ 129,90 passa pela validação do pedido, pela reserva de limite e pela cobrança do cartão. O [worker de demonstração](mocks.yaml) simula todas as operações localmente. Use apenas dados fictícios.

## Reproduzir no Studio

Prepare o [ambiente local](../../README.md) com o namespace `payments` e o arquivo de token de desenvolvimento. Execute os comandos na raiz do repositório. Configure as variáveis nos dois terminais.

```sh
export SAGAT_SERVER=http://127.0.0.1:18080/v1
export SAGAT_GRPC=http://127.0.0.1:19000
export SAGAT_NAMESPACE=payments
```

No primeiro terminal, valide e publique o [fluxo](workflow.json). Mantenha um único worker de demonstração ativo.

```sh
sagat --token-file target/local/admin.token workflow validate examples/pagamento-demo/workflow.json
sagat --token-file target/local/admin.token workflow publish examples/pagamento-demo/workflow.json
sagat --token-file target/local/admin.token worker dev --bind \
  --workflow examples/pagamento-demo/workflow.json --mocks examples/pagamento-demo/mocks.yaml
```

No segundo terminal, envie os pedidos em ordem.

```sh
sagat --token-file target/local/admin.token workflow run pagamento-demo --business-id AURORA-1001 \
  --input '{"pedido":"AURORA-1001","valorCentavos":12990,"moeda":"BRL"}' --wait
sagat --token-file target/local/admin.token workflow run pagamento-demo --business-id AURORA-1002 \
  --input '{"pedido":"AURORA-1002","valorCentavos":12990,"moeda":"BRL"}' --wait
```

Em **Runs** no [Studio local](http://127.0.0.1:18080/studio/), filtre por `pagamento-demo` e abra cada execução.

- **AURORA-1001** termina em `COMPENSATED`. A cobrança falha com `CARTAO_RECUSADO` e a saga chama `demo.liberar-limite` para desfazer a reserva.
- **AURORA-1002** termina em `SUCCEEDED`. A cobrança é aprovada e `emitir-recibo` gera um recibo simulado.

O worker recusa a primeira cobrança após iniciar e aprova as seguintes. Para repetir os dois casos, reinicie o worker e use novos identificadores em `--business-id` e `pedido`.

## Conferir integrações sem consumir mensagens

Na [configuração local](../../README.md#enable-secret-storage-and-script-authoring), use a
mesma chave persistente de segredos na API e no motor de execução. Sem um provedor de
segredos, a listagem de conectores pode retornar HTTP 404. Não exponha a chave no Studio.

Em **Integrations**, escolha **Amazon SNS via SQS** e digite `pagamentos-sns` em **Name**.
Cole um ARN de tópico fictício em **Queue URL** e clique em **Review fields**. O Studio
destaca o campo incorreto. Uma URL de fila como
`https://sqs.us-east-1.amazonaws.com/123456789012/payments` preenche a região.
Clique em **Cancel** para encerrar a demonstração sem salvar credenciais.
Consulte o [guia de eventos](../../docs/runbooks/events.md#receive-aws-events-through-sqs)
para configurar uma fila real. O pagamento de demonstração continua com disparo manual.

## Testar a validação em Scripts

O [exemplo em TypeScript](validar-pagamento.ts) permite experimentar a validação de um pedido separadamente.
O fluxo publicado continua usando o worker de demonstração. O teste abaixo cria ou atualiza
o rascunho `validar-pagamento` no namespace de demonstração e o executa sem publicar uma versão.

O ambiente precisa da [configuração de Scripts](../../docs/runbooks/scripts.md#2-setting-it-up).
Se a listagem em **Scripts** retornar 404, confira a chave de assinatura do serviço.
Se o teste permanecer na fila, confira o executor isolado, a validade de sua credencial e a imagem do TypeScript.

```sh
sagat --token-file target/local/admin.token script test examples/pagamento-demo/validar-pagamento.ts \
  --input '{"pedido":"AURORA-1003","valorCentavos":12990,"moeda":"BRL"}'
```

No Studio, abra **Scripts**, escolha **validar-pagamento** e cole o objeto do pedido em
**Test input (JSON)**. Clique em **Run in the sandbox**. O resultado traz `valido` igual a
`true`. Troque `12990` por `-1` e repita o teste. O script conclui com `valido` igual a
`false` e o motivo `PEDIDO_INVALIDO`. Nenhum teste reserva limite ou cobra o cartão.
