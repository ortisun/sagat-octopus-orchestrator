# Sagat Octopus · revisão de arquitetura e plano de entrega

15 de dezembro de 2026 · plano aprovado em OD-2026-12-15-1 · [Resultado da integração](evidence.md) · [Ordem de execução e testes](todo.md)

## Recomendação

**Tratar o Studio e os seis SDKs como editores do mesmo workflow.** O primeiro marco é conseguir criar um fluxo no SDK, abrir no Studio, editar e testar o código de uma etapa no próprio grafo, publicar uma versão e acompanhar a execução pelo SDK. Uma execução iniciada antes da mudança deve terminar com o código antigo, inclusive após uma queda.

Manter o monólito modular Rust, PostgreSQL como autoridade e o transporte como aviso descartável. O verificador de arquitetura passou para os 25 crates. A evidência de desempenho aponta para disputa ao obter trabalho e custo por transação. Dividir o motor em serviços agora acrescentaria chamadas de rede sem demonstrar ganho. A recomendação é medir o caminho atual e preservar uma única semântica de execução.

**Decisão sugerida agora** — aprovar uma campanha de implementação com integração e demonstração finais conjuntas. Corrigir os bloqueios primeiro, medir antes de otimizar e manter mudanças de protocolo separadas. Não publicar nem antecipar versões sem decisão do proprietário.

### Base da análise

- O checkout local `develop` estava em `6b6f0fa4b`, 1.687 commits atrás. Analisei em cópia temporária o [develop confirmado no remoto, 66d051725](https://github.com/ortisun/sagat-octopus-orchestrator/tree/66d0517254e09df111ae4755a0c385a86504d0da). Os caminhos e linhas abaixo se referem a ele. A análise abrangeu os fluxos críticos, contratos, testes e branches com trabalho concorrente. É amostral.
- Há dois planos de versão. O [roadmap integrado](https://github.com/ortisun/sagat-octopus-orchestrator/blob/66d0517254e09df111ae4755a0c385a86504d0da/docs/roadmap.md) concentra a paridade na 0.3.0. A [revisão de 12/12](https://github.com/ortisun/sagat-octopus-orchestrator/blob/abfacafee2686e61a51ce3aa189e1a8a2d10a030/docs/project/roadmap.md) está 22 commits à frente, em `feature/project-revamp`. A [decisão do proprietário de 12/12](https://github.com/ortisun/sagat-octopus-orchestrator/blob/abfacafee2686e61a51ce3aa189e1a8a2d10a030/docs/project/owner-decisions.md) registra entregas a cada seis semanas e no máximo uma versão menor do protocolo por entrega. Usei essa decisão como referência de planejamento. Ela ainda precisa ser conciliada com a documentação integrada.
- A proposta abaixo antecipa a validação da jornada de autoria. O plano de 12/12 reserva 0.3 para estabilização com protocolo 1.6, 0.4 para sinais, timeouts e logs, 0.5 para escala e upgrades, 0.6 para desempenho e prévia de workflows em código, 0.7–0.9 para mais linguagens e Studio. Uma campanha conjunta pode preparar esses blocos sem acoplá-los à mesma publicação.

## O que impede integrar tudo hoje

### 1. Três colisões de migrações entre branches

Comparei os nomes dos arquivos `*.up.sql` pelo prefixo numérico, incluindo o trabalho local de 016. O migrador é embutido por SQLx em `crates/infra-postgres/src/lib.rs:128–129`. **As colisões estão no conjunto a integrar**, não no `develop` isolado.

| Versão repetida | Primeiro trabalho | Segundo trabalho |
|---|---|---|
| `20270216000000` | 022, `flow_control_grant_failures` | `delivery-acknowledgement`, `delivery_acknowledgement_marks` |
| `20270218000000` | 045, `requirement_hold` | worktree 016, `reveal_grants_write_grantee_membership`, ainda local |
| `20270219000000` | correção de auditoria, `platform_security_audit` | 041, `step_log_carry` |

Há também migrações de 022 anteriores à última integrada, `20270211000300`. Reservar uma ordem única e verificar os bancos que já as aplicaram. Renumerar somente migrações inéditas e sem aplicação persistente. Para históricos já distribuídos, preparar uma migração de compatibilidade e ensaiar a atualização. Exigir uma verificação automática de unicidade, ordem e pares de subida e descida antes de unir as branches.

### 2. Isolamento e compatibilidade

Os itens de segurança abaixo já têm registro interno ou correções em andamento. A revisão conferiu caminhos e estado de integração, sem executar testes de segurança contra instalações.

| Risco de liberação | Evidência e ação |
|---|---|
| Confidencialidade de payloads | A lacuna G665 continua aberta em `specs/016-payload-classification/research.md:630`. O histórico ainda faz a projeção em `crates/infra-postgres/src/execution.rs:1705` e `crates/api-http/src/dto_exec.rs:667`. Revisar a correção #292, validar referências opacas e compatibilidade com leitores antigos. |
| Limite entre tenants | A auditoria de recurso ausente distingue casos em `crates/application/src/runs.rs:3196–3215`. Rever #304 em todos os caminhos equivalentes. A auditoria visível ao tenant deve ser uniforme e o registro restrito deve seguir a política da plataforma. |
| Revogação de acesso | A correção G2500 está no worktree `sagat-wt-016-reveal-race`, com alterações locais. Preservar o trabalho, revisar a ordem dos locks e provar revogação concorrente no PostgreSQL. |
| Integrações e dependências | O ajuste de NATS #312 e atualizações #311 já entraram. Revalidar os itens pendentes de Kafka, configurações Helm e avisos de dependências no candidato, conforme o plano de 12/12. |
| Protocolo e logs | `crates/application/src/worker.rs:74–97` limita a oferta a 1.6. `sdks/SPEC.md:337` descreve 1.7. Manter a trava até provar a persistência do lote final, leitura, retenção e captura nos seis SDKs. O trabalho de 041 inclui alterações locais em Java. |

O fluxo em `.github/workflows/ci.yml:3–27` seleciona testes por alteração e não dispara a suíte completa no merge em `develop`. A lacuna G711 registra dois problemas anteriores que passaram por essa seleção. Usar o disparo manual já existente sobre o commit integrado e guardar o resultado. Qualquer alteração da política de CI deve seguir a constituição.

## Bugs e lacunas na autoria

| Prioridade | Achado | Evidência e consequência |
|---|---|---|
| Alta | **Renomear ou excluir quebra destinos de um switch.** | Reproduzido no modelo do Studio com o exemplo canônico dos SDKs. O editor reporta seis nós órfãos, mantém a referência antiga e anuncia que os links acompanharam a mudança. `frontend/apps/studio/src/model/registry.ts:227`, `model/edit.ts:64–129`, `features/workflows/WorkflowEditor.tsx:210–220`. Um rascunho pode ficar inconsistente. |
| Alta | **O mesmo programa de saga produz resultados diferentes.** | Reproduzido. Um `end` anexado ao corpo depois de compor a saga passa no `build()` de TypeScript e Python. Go retorna `VALIDATION_FAILED`. O domínio rejeita o caso em `crates/domain/src/workflow.rs:135`. O erro está na validação dos builders. |
| Alta | **Testar ou publicar pode usar uma revisão diferente da revisada.** | Risco deduzido do código. O Studio consulta a revisão antes do POST, que não informa a revisão esperada. Outro editor pode salvar entre as duas ações. O PostgreSQL confere a revisão que o servidor acabou de ler. Isso cobre uma janela posterior. Ver `PublishDialog.tsx:116–128`, `useTestRun.ts:112–128`, `scripts/api.ts:61–64`, `crates/application/src/scripts.rs:1171–1212,1270–1327` e `crates/infra-postgres/src/scripts.rs:748`. Falta reproduzir com duas sessões. |
| Média | **O seletor esconde scripts e versões.** | `features/workflows/ScriptPicker.tsx:25–51` consulta apenas os primeiros 200 scripts e as 50 versões recentes. Se uma versão pronta está na página seguinte, o seletor pode informar que nenhuma compilou. A API já aceita `after` e `before`. A lista separada usa paginação e chaves de cache diferentes em `features/scripts/queries.ts:7–30`. |
| Média | **Go e Java bloqueados na criação.** | O teste `features/scripts/languages.test.ts:8–11` exige a restrição. `crates/domain/src/scripts.rs:109–113` e o OpenAPI em `specs/001-platform-foundation/contracts/openapi.yaml:3555` aceitam as cinco linguagens. Distinguir suporte à autoria de disponibilidade do runner. |
| Média | **O builder TypeScript compartilha objetos e aceita composição circular.** | Reproduzido em `sdks/typescript/src/workflow.ts:167–175,475–523`. Alterar o `retry.maxAttempts` do resultado de `build()` de 2 para 4 mudou a construção seguinte. Um fluxo incorporado a si mesmo causou `RangeError`. Definir isolamento da saída e validar o grafo antes da expansão. |

### Como repetir as duas divergências principais

1. No Studio, usar `JSON.parse(fixture.canonical.ordered)` de `tests/contract/sdk-conformance/expected/switch-builders.workflows.json`. Chamar `orphans(doc)`, depois `renameNode(doc, "positive", "renamed")`. O primeiro caso de `route` ainda tem `target = positive`. Em uma cópia original, `removeNode(doc, "positive")` devolve `cleared = []` e `dangling = []`. É um teste do modelo puro, sem navegador. Corrigir também o destino padrão e referências de aprovação. Para uma extensão desconhecida, bloquear a edição destrutiva que o editor não consiga validar.
2. Em cada SDK, criar o corpo com uma atividade `a`, anexá-lo à saga `s` de um workflow terminado por `done`, acrescentar `end("e")` ao corpo e chamar `build()`. Comparar com o controle em que o mesmo fim já existe ao anexar. O controle foi rejeitado nas três linguagens executadas. Ver `sdks/SPEC.md` seção 7, `sdks/typescript/src/workflow.ts:490–523`, `sdks/python/sagat_octopus_orchestrator/workflow.py:736–771,938–945` e `sdks/go/workflow/workflow.go:604–640`. Rust e C# têm checagens posteriores pelo código. Java merece o mesmo teste. Não executei essas três linguagens.

## Jornada proposta para o Studio e os SDKs

### Editar sem sair do grafo

O Studio já oferece Monaco, salvamento com controle de revisão, comparação, execução de teste e compilação na página de scripts. O nó de workflow hoje escolhe um artefato pronto ou aceita seu digest. Reutilizar `CodeEditor`, `DraftSaver`, `TryPanel` e o acompanhamento de build de `PublishDialog` no inspetor lateral. Integrar com o sistema visual 007 e o registro de capacidades 050. A edição dentro do nó é uma extensão proposta ao escopo de 050.

1. **Abrir.** Ao selecionar um nó de script, apresentar a versão fixada, a linguagem, o código permitido e as entradas. Disponibilizar “Criar script”, “Editar cópia” e “Usar versão existente”. Como mais de uma versão pode compartilhar o digest, preservar a proveniência do vínculo como metadado de autoria autorizado. Para documentos antigos, exigir seleção explícita em caso de ambiguidade. Nunca inferir a versão pela mais recente.
2. **Testar.** Salvar a revisão, oferecer entradas sintéticas ou resultados previamente autorizados e mostrar log filtrado, resultado, duração, memória e diagnóstico. O teste de script já existe. Testar até uma etapa, simular resultados e executar um fluxo em rascunho dependem de 022 e ficam em escopo separado. O [editor do Windmill](https://www.windmill.dev/docs/flows/test_flows) é a referência para essas três experiências.
3. **Fixar.** Levar a revisão esperada ao servidor no teste e na publicação, com evolução compatível do contrato. Conferir a revisão na operação de gravação e devolver conflito tipado se divergir. Vincular o resultado do teste à revisão em vez da comparação de horários de `features/scripts/status.ts:86`. Após build `READY`, exibir a diferença e aplicar o novo digest apenas ao nó escolhido, com opção de desfazer. Uma falha de gravação do workflow deve permitir reaplicar o artefato pronto sem recompilar. O digest anterior permanece até a confirmação.
4. **Executar.** Validar e publicar pelo canal autorizado. Manter os passos de script em runners isolados com limites, controle de saída de rede e sem segredos de produção nos testes. Mostrar indisponibilidade de runner, erro de compilação e falha do script separadamente. Nunca executar no navegador, no scheduler ou no plano de controle. Dependências externas seguem 046.

### Manipular workflows e etapas por código

| Operação | Hoje em develop | Entrega sugerida |
|---|---|---|
| Definir fluxo e etapas | Builders nas seis linguagens geram a representação intermediária comum. Todos têm operação de script por digest. | Estender a suíte de conformidade com ida e volta SDK → Studio → SDK, inclusive tipos e campos que um editor desconheça. |
| Operar uma execução | Cliente e worker já existem. Por exemplo, `sdks/typescript/src/client.ts:710–750` expõe pausa, retomada, cancelamento, nova tentativa e resolução de etapa. Há sinais, consulta, atualização e operações de cadeia. | Colocar exemplos e testes equivalentes nas seis linguagens. Usar versão esperada, motivo, autorização, chave idempotente e identificação da instância correta nas iterações. Recusar endereço ambíguo. |
| Alterar uma definição existente | O builder monta um documento. A publicação é responsabilidade da plataforma conforme `sdks/AGENTS.md`. | Propor edição tipada de rascunho com leitura, alteração de etapa, conexão, validação, diferença e gravação com revisão esperada. Começar pelo documento local. Acesso remoto de escrita exige ampliar o contrato. Preservar a aprovação do servidor e as versões de execuções em curso. |
| Executar só uma etapa | Há teste de script e execução avulsa específica do banco. | Implementar a fatia de 022 para execução avulsa durável com idempotência, quotas, cancelamento e resultado classificado. Separar esse comando do teste de rascunho. |
| Escrever a orquestração como função | 044 está aprovado e há trabalho parcial em várias branches. | Validar determinismo por linguagem, versão fixada e replay do histórico no worker. Efeitos externos ficam em atividades. Começar com o piloto TypeScript desligado e exigir os cenários comuns em cada linguagem antes de habilitá-la. |

A distinção entre [sinais, consultas e atualizações do Temporal](https://docs.temporal.io/encyclopedia/workflow-message-passing) orienta a API de controle. A [definição determinística](https://docs.temporal.io/workflow-definition) e o [histórico de execução](https://docs.temporal.io/encyclopedia/event-history) orientam o teste de recuperação de 044. Para repetição de operações, aplicar a orientação de [Malcolm Featonby, AWS Builders’ Library](https://aws.amazon.com/builders-library/making-retries-safe-with-idempotent-APIs/). Uma chave repetida com a mesma intenção recupera o resultado. A mesma chave com outro pedido deve produzir conflito. Efeitos externos permanecem sujeitos a repetição e reconciliação.

## Desempenho com critérios verificáveis

**O limite atual é desconhecido.** O [relatório de escalabilidade](https://github.com/ortisun/sagat-octopus-orchestrator/blob/66d0517254e09df111ae4755a0c385a86504d0da/tests/performance/reports/scalability-ha.md#step-transitions-per-second-again-on-2026-11-12-design-038) mediu três atividades encadeadas, 3.000 execuções por configuração, em uma máquina compartilhada. São transições de etapa por segundo. Um milhão de esperas persistidas mede outra dimensão.

| Medição de 12/11, commit `1e28a138` | Transições/s | p99 de conclusão de etapa |
|---|---:|---:|
| 1 réplica, 16 workers | 1.026 | 11 ms |
| 1 réplica, 128 workers | 702 | 26 ms |
| 8 réplicas, 128 workers | 474 | 103 ms |

Com os mesmos 128 workers, mais réplicas tiveram vazão menor nessa máquina. Houve espera no gerenciador de locks. A medição anterior de 1.513/s ocorreu sob carga diferente. Não se pode quantificar uma regressão entre datas. A marca de 5.000/s não foi demonstrada. Os 11 ms acima medem a conclusão, não a espera pelo despacho.

**Hipótese a testar.** `crates/application/src/worker.rs:1152–1265` escolhe até 64 candidatos na janela principal e tenta obter trabalho por candidato. A rotação é local ao processo. Réplicas podem disputar as mesmas linhas. O stream sem trabalho pode esperar o intervalo padrão de 500 ms em `crates/api-grpc/src/service.rs:1012–1014`. O teste `tests/integration/claim-transition-efficiency/work_budget.rs:223–225` fixa 38 comandos SQL em duas transações por concessão, 50 em uma conclusão que libera o próximo passo e 47 ao encerrar. São orçamentos do teste, não medições desta revisão.

| Ordem | Experimento e critério de aceite |
|---|---|
| 1 · referência | Repetir 038 com carga controlada. Manter o orçamento SQL, capturar tentativas por concessão, esperas de lock, WAL, CPU, fila, p50/p95/p99 e erros por perfil. Comparar tráfego baixo, saturação e tenant ruidoso. Medir à parte o tempo de compilação e a partida fria e quente dos scripts. |
| 2 · contenção | No cenário 052-005, duas instâncias com 2 e 8 consumidores por instância, lotes de 16, carga aberta a 80% da taxa sustentada. Limitar tentativas improdutivas e distribuir a busca. Aceitar até quatro sondagens por concessão, menos comandos SQL por concessão e nenhuma redução de concessões/s. |
| 3 · latência | Acordar o worker **depois do commit**. Revalidar autorização e concessão no PostgreSQL. Manter a busca periódica quando o aviso falhar. Meta 052-006 de p99 inferior a 50 ms entre prontidão e concessão a 10% da taxa sustentada por dez minutos. Medir o primeiro passo e os seguintes separadamente. |
| 4 · regressão | Medir cada ajuste ligado e desligado cinco vezes. Manter ganhos acima da variação observada, preservando justiça entre tenants e recuperação. Calibrar a verificação de CI com 30 pares de controle e provar que detecta uma perda induzida de 15% e passa após reversão, conforme 052. |
| 5 · comparação | Executar 051 em ambiente idêntico e isolado para Sagat, Temporal e Windmill. Oito variantes e uma rajada de timers, histórico de 100 mil workflows, cinco repetições e seis para falhas. Publicar comandos, versões, dados brutos, custos, perdas, repetições, itens presos e recuperação de três tipos de queda. Explicitar diferenças de semântica e casos incomparáveis. |

Medir os percentis altos segue o trabalho de [Jeff Dean e Luiz André Barroso, The Tail at Scale](https://research.google/pubs/the-tail-at-scale/). Não trocar durabilidade por velocidade. Se a contenção persistir depois de 052, avaliar uma fila de trabalho pronto com dados e nova decisão arquitetural. Não introduzir outra autoridade sobre o estado.

## Demonstração que encerra a campanha

Um SDK cria um pedido com um `switch`, um script de cálculo e uma atividade idempotente. No Studio, a equipe renomeia um destino, testa o cálculo, publica a versão A e inicia um pedido. Depois muda o cálculo no nó e publica B. O primeiro pedido termina em A após reinício do worker e perda de um aviso. O segundo usa B. Outro SDK consulta o resultado e opera uma etapa autorizada. Repetir com conflito entre editores, runner indisponível, erro de compilação, efeito incerto e rejeição por permissão. Exigir histórico completo, recuperação verificável e ausência de dados indevidos em logs.

**Decisões de produto propostas para a próxima etapa** — preservar o calendário mais recente, priorizar o editor no nó e a edição de documentos pelos SDKs, manter publicação na plataforma e tratar a escrita remota, o teste parcial de fluxo e a execução avulsa como extensões explícitas. Esta revisão não altera o registro de decisões, os contratos nem os estados das tarefas oficiais.

## Verificação desta revisão

| Comando executado na cópia de 66d051725 | Resultado |
|---|---|
| `python3 scripts/check-architecture.py` | Passou, 25 crates e sem ciclos |
| `python3 scripts/check-agent-config.py` e `python3 scripts/check-design-docs.py` | Ambos passaram |
| `python3 -m unittest discover -s scripts/tests` | 519 casos, 517 passaram e 2 foram ignorados, diagnóstico Docker real e nome de arquivo fora de UTF-8 |
| `cd frontend && npm run check:api` | Tipos do Studio conferem com OpenAPI |
| `cd frontend && npm test --workspace @sagat/studio -- --maxWorkers=2 src/features/workflows src/features/scripts` | 497 passaram em 36 arquivos, com aviso de localStorage experimental do Node |
| `cd sdks/typescript && npm test` | 190 passaram |
| `cd sdks/python && .venv/bin/python -m pytest -q tests` | 418 passaram com Python 3.13 |
| `cd sdks/go && go test -count=1 ./workflow` | Pacote aprovado |

As verificações extras de switch, saga e mutabilidade foram feitas em processos temporários e estão descritas acima para virarem testes de regressão. Nenhum arquivo de implementação ou teste foi alterado. Com 4,3 GiB livres no início, evitei compilar o workspace Rust e subir a infraestrutura. Faltam testes de integração real com PostgreSQL e runners, jornadas em navegador, falhas, conformidade completa, carga e auditoria atual de dependências. A revisão não certifica uma release.

Os especialistas citados são autores de trabalhos públicos consultados. As conclusões sobre o Sagat são desta revisão. Não houve contato pessoal, envio do código ou validação externa do projeto.
