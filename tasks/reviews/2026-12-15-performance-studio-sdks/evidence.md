# Resultado da integração de autoria

**Primeira medição** `032ca6a48`, na branch `feature/050-integrated-authoring`, com base em `origin/develop` no commit `e8d500190`. [Plano](plan.md) · [Lista de aceite](todo.md) · [Medição inicial](baseline.md)

[Candidato atualizado e medições de contenção](#despacho-com-duas-réplicas) · `9744d9107`

## O que já funciona em conjunto

Uma pessoa pode criar um script no inspetor de um nó, abrir um rascunho compartilhado ou copiar uma versão pronta para outro script. O editor carrega Monaco sob demanda, salva o rascunho e usa o runner isolado para executar o teste. Escolher uma versão pronta ou usar **Use this version** troca o digest do nó. Editar o rascunho ou fechar o editor conserva o vínculo anterior. A criação de uma cópia preserva os limites e a política de rede da versão de origem. O servidor continua verificando o acesso e as cotas.

Um digest antigo não identifica um único script. O inspetor pede uma seleção explícita de script e versão dentro do namespace. Isso evita escolher a origem errada quando dois scripts produzem o mesmo artefato. A origem não fica persistida no documento. Para editar sem alterar o rascunho compartilhado, escolha o script e a versão vinculada, clique em **Copy version** e dê um nome à cópia.

O Studio envia a revisão que salvou ao testar e publicar. Quando outra pessoa altera o código entre a leitura e a admissão do trabalho, o servidor devolve conflito. O teste concorrente mantém o lock até observar a espera no PostgreSQL e verifica a ausência de novos testes e versões. Clientes antigos ainda podem enviar a requisição sem revisão. Resultados anteriores à migração não comprovam qual revisão foi testada.

Os seis SDKs podem trocar localmente o artefato de um script no nível principal do documento. É preciso informar o digest anterior e o novo. Uma seleção ambígua, um digest inválido ou uma versão anterior divergente interrompem a operação. O caso compartilhado `classification` troca o artefato da etapa `score` e exige a representação canônica original, inclusive as classificações. A operação não cria uma versão no servidor. [Contrato](../../../sdks/SPEC.md#local-script-edits-od-2026-12-15-1)

Exemplo em TypeScript com os dois digests obtidos de versões prontas da mesma linguagem.

```ts
import { repinScript } from "@sagat-octopus-orchestrator/sdk";

const edited = repinScript(workflowDocument, "score", oldDigest, readyDigest);
```

O documento original permanece intacto. Validar a cópia na plataforma antes de publicá-la.

## O que foi integrado

| Commit | Mudança |
|---|---|
| `278db5a36` e `c493c67e8` | Verificação de ordem das migrações e compatibilidade do protocolo com a última versão publicada. |
| `5a77e2caf` | Correção G665. Referências opacas no histórico. Consumidores que interpretavam a referência como hash precisam ser revistos. |
| `3e08ac5e2` | Auditoria de tentativas entre tenants separada dos registros acessíveis ao tenant. |
| `c3d111c31` | Correção G2500. O grant altera a versão da linha de associação para que uma troca de função com snapshot obsoleto precise repetir a transação. O trabalho de 016 foi adaptado sem alterar o worktree de origem. |
| `21c821748` | Revisão no teste e na publicação de scripts, contrato REST e migração aditiva. |
| `fe4da5103` | O filtro de caminhos do protocolo 1.5 antecede os quatro limites de seleção. Uma etapa interna de compensação não consome a janela de um worker 1.4. A métrica de sondagem conta a tentativa de abrir a transação. |
| `262a87ee0` | SDKs, edição de artefato, validação de IDs, isolamento de documentos e composição tardia de sagas. |
| `032ca6a48` | Grafo, paginação de scripts e versões, cinco linguagens, editor inline e jornadas de navegador. |
| `e06176fd5` | Ajuste posterior, restrito ao teste de conectores. O repositório em memória registra a parte da recusa visível ao tenant. |

## Evidência executada

As suítes foram executadas durante a integração. A tabela distingue verificações direcionadas das baterias completas. Os resultados sobrepostos não devem ser somados. Nenhuma entrega externa foi feita.

| Área | Verificação | Resultado |
|---|---|---|
| Integridade | `cargo fmt --check`, verificadores de arquitetura, configuração de agentes, documentos de desenho, índice, documentação prévia e linguagem, `git diff --check` | Passaram. |
| Workspace | `cargo clippy --workspace --all-targets --locked -- -D warnings` e `cargo test --locked -p sagat-infra-connectors --lib` | O Clippy detectou a implementação ausente de `BoundaryAudit` no teste de conectores. Após a correção, o Clippy passou e os 30 testes do crate passaram. A dependência vendorizada rskafka emite avisos. |
| Contratos | `contract_developer_experience`, `contract_platform_foundation`, `contract_rest_workflow_studio`, `contract_workflow_primitives` | 8, 33, 1 e 50 testes aprovados, respectivamente. |
| Verificadores | `python3 -m unittest scripts.tests.test_migration_order scripts.tests.test_protocol_against_release` | 13 aprovados. |
| Migrações | `python3 scripts/check-migration-order.py --base origin/develop` e `python3 scripts/check-upgrade-boundary.py` | 117 migrações, versão mais recente `20270221000000`. Sem colisões na árvore candidata. |
| Protocolo | `python3 scripts/check-protocol-against-release.py` com Buf 1.76.0 | Compatível no fio com `v0.2.0`. Não habilita a negociação de 1.7. |
| Dependências | `cargo audit --deny warnings` no workspace e nos três arquivos Cargo.lock do SDK Rust, `npm audit --audit-level=moderate` no frontend, `helm lint infra/helm -f infra/helm/examples/ha.yaml` | Quatro verificações Rust aprovadas, nenhuma vulnerabilidade reportada pelo npm, chart válido. |
| Sandbox | `contract_rest_inline_code_sandbox`, `integration_inline_code_sandbox`, `fault_inline_code_sandbox` e `integration_inline_code_sandbox_containers` | 1 contrato, 54 integrações, 12 testes de falha e 30 de contêiner aprovados. O teste adicional `a_save_committing_between_read_and_admission_fences_tests_and_publications` passou separadamente. |
| Segurança | Com `SAGAT_TEST_AS_RUNTIME_ROLE=1`, `contract_payload_classification`, `integration_payload_classification`, `integration_platform_foundation` e `contract_rest_security_multitenancy` | Respectivamente 18, 48, 120 e 21 aprovados. Quatro testes de classificação marcados para execução separada. Os 10 testes de grants também passaram com o proprietário do banco. |
| Operação | `integration_security_multitenancy`, `integration_step_logs` e `integration_claim_transition_efficiency` durante a integração | 131, 69 e 77 aprovados, um teste de logs ignorado. Após a correção da seleção, passaram os 17 de `window_order` e `work_budget` e os 5 de `identity_storage`. |
| Studio | Vitest, verificação de tipos do Studio e Playwright, ESLint, build de produção e `check:api` | 1.557 testes aprovados. As quatro jornadas US01 e US02 passaram no Chromium com backend Rust, PostgreSQL e sandbox reais. |
| SDKs | Suítes TypeScript, Python, Go, .NET, Java e Rust | TypeScript 195, Python 422, .NET 557. Go passou com detector de corridas e vet, Java passou no Maven verify e Rust passou na formatação, no Clippy e em 178 testes. Python passou na análise de tipos e no Ruff após ordenação de imports. |
| Conformidade | `sdk_conformance`, com um cenário por vez nos seis SDKs | `builders`, `classification`, `switch-builders`, `approval-builders`, `collection-builders`, `loop-builders`, `saga-compensation`, `signals-and-events`, `run-lifecycle`, `state-operations`, `cancellation` e `compensation-safety` passaram. |
| Infraestrutura | `contract_scalability_ha` e o filtro `connectors::` de `integration_events_webhooks_messaging` | 31 testes de contrato e 12 de conectores aprovados. |
| Navegação | `e2e_workflow_studio` com `SAGAT_STUDIO_GREP='US01\|US02'` | Quatro jornadas. Incluem edição simultânea em dois navegadores, cópia de código, teste da cópia e aplicação do novo artefato. |

O frontend foi instalado em cópia privada com `npm ci --ignore-scripts` porque as dependências existentes na máquina não incluíam `lossless-json`. As jornadas usaram o build de produção dessa cópia. Para repetir cada cenário dos SDKs, preparar as seis ferramentas e configurar uma pasta exclusiva em `SAGAT_RUST_SDK_TARGET_DIR`, separada do alvo Rust do servidor. Executar `SAGAT_SDK_SCENARIO=classification cargo test -p sagat-tests --test sdk_conformance --locked -- --ignored --nocapture`, trocando o nome do cenário.

### Atualização e restauração

Os sete perfis de `scripts/test-release-upgrade-profile.py` passaram com os binários compilados da versão `v0.2.0` e do candidato. Foram executados `active-data`, `inflight-worker`, `applied-lookup`, `applied-output-quota`, `cron-trigger-upgrade`, `scoped-event-cutover` e `redis-callback-cutover`. O primeiro confirmou o avanço de `20261220000000` para `20270221000000`, incluindo leitura pelo código anterior.

O ensaio adicional usou PostgreSQL 16 descartável e o produtor `release_upgrade_phase::write_release_upgrade_profile` da versão antiga. O roteiro executado foi o seguinte.

1. Gerar os fluxos em curso e preservar o banco de origem. Gerar um backup com `pg_dump -Fc`. Restaurar com `pg_restore --exit-on-error` em outro banco vazio do mesmo cluster.
2. Comparar a contagem e a assinatura ordenada das linhas de cada tabela de aplicação, incluindo o histórico SQLx, e o último valor de cada sequência. As 98 comparações coincidiram.
3. Migrar a base restaurada com `sqlx migrate run --source crates/infra-postgres/migrations` (CLI 0.8.6). Fazer novo backup e recuperar em um terceiro banco. As 129 comparações coincidiram.
4. Reaplicar as migrações no terceiro banco. As assinaturas não mudaram e a base de origem conservou a versão anterior.

O ensaio verifica dados e reaplicação em PostgreSQL. A recuperação conjunta de OpenBao, papéis de um cluster novo, artefatos externos e processos após uma reversão continua em aberto.

### Como conferir as correções

- **G2500** · `a_repeatable_read_role_change_older_than_a_grant_never_keeps_it` e `a_serializable_role_change_older_than_a_grant_never_keeps_it` controlam a ordem com locks. O conjunto de grants passou com os dois papéis.
- **SDKs e grafo** · `roundTrip.test.ts` abre e regrava quatro documentos canônicos. `routingReferences.test.ts` cobre ordem, referências repetidas, renomeação e bloqueio de exclusão. `WorkflowEditor.inspector.test.tsx` alcança o script 201 e a versão pronta além dos 50 primeiros builds falhos. O cenário `builders` e os testes próprios dos SDKs cobrem a composição das sagas.
- **Revisão** · `a_save_committing_between_read_and_admission_fences_tests_and_publications` força uma gravação concorrente. Uma revisão ultrapassada recebe 409 sem criar trabalho indevido.

## Desempenho observado

[Referência e8d500190](baseline.md) · [Candidato 032ca6a48](candidate.md)

`SAGAT_PERF_REPORT=<arquivo-novo> SAGAT_PERF_SCENARIOS=step_transitions_per_second bash tests/performance/scalability-ha/run.sh`

Em cada árvore foram 81.000 transições em nove configurações. Cada configuração executou 3.000 fluxos de três atividades em sequência. Os workers requisitaram até 16 tarefas por chamada. A medição inclui a busca de tarefas e a confirmação da conclusão, com PostgreSQL e serviços na mesma máquina. Nenhuma sondagem esgotou as tentativas. O cenário não mede tempo de compilação ou execução de scripts.

| Réplicas | Workers | Base por segundo | Candidato por segundo | Variação | Busca p99 em ms | Conclusão p99 em ms |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 4 | 780 | 759 | -2,7% | 74 → 69 | 6 → 9 |
| 1 | 16 | 953 | 991 | +4,0% | 195 → 161 | 17 → 17 |
| 1 | 64 | 543 | 719 | +32,4% | 847 → 548 | 51 → 26 |
| 1 | 128 | 615 | 682 | +10,9% | 1011 → 589 | 47 → 25 |
| 2 | 64 | 729 | 699 | -4,1% | 380 → 391 | 43 → 43 |
| 2 | 128 | 648 | 553 | -14,7% | 556 → 923 | 40 → 62 |
| 4 | 64 | 630 | 576 | -8,6% | 660 → 720 | 83 → 104 |
| 4 | 128 | 468 | 386 | -17,5% | 906 → 1184 | 105 → 167 |
| 8 | 128 | 355 | 301 | -15,2% | 1109 → 1573 | 212 → 286 |

O melhor resultado nas duas árvores ocorreu com uma réplica e 16 workers. Com quatro réplicas e 128 workers, a taxa caiu 17,5% e a latência p99 de conclusão subiu de 105 para 167 ms. Com oito réplicas e 128 workers, a busca p99 chegou a 1.573 ms. A primeira hipótese a testar é disputa de trabalho entre réplicas. A relação causal segue em aberto. As cargas médias iniciais da máquina foram 14,46 e 16,71, respectivamente, com compilações e testes concorrentes.

O candidato ficou abaixo de 1.000 transições por segundo. Houve melhora de taxa em três configurações e queda em seis. Um ensaio por árvore não permite atribuir ganho ou regressão a uma mudança específica. Repetir em ambiente controlado, alternando base e candidato, com carga de chegada fixa e contagem de comandos SQL por concessão. Os critérios 052-005 a 052-008 ainda exigem medições próprias.

## Limites de implantação

Aplicar as migrações antes do servidor e atualizar o Studio por último. Drenar escritores de grants antigos antes de depender da proteção contra revogação concorrente. A migração de 016 usa `20270221000000` para deixar a numeração proposta por 045 disponível. O conflito da linha de trabalho 041 com a migração de auditoria continua exigindo conciliação antes de integrar 041. Não renumerar versões já instaladas. Em uma reversão, preservar a coluna de revisão enquanto houver resultados com essa evidência.

Não há autorização de release nesta campanha. A checklist mantém em aberto as partes sem evidência, inclusive as integrações de outras linhas de trabalho e os testes que dependem de CI. O roteiro de ativação precisa confirmar a versão de cada banco de destino.


## Despacho com duas réplicas

O candidato `9744d9107` incorpora `origin/develop` até `4311f03c4` pelo merge local `55a5ce570`. A implementação `c49922e44` separa dois controles no motor Rust. O limite interrompe uma sequência de disputas e busca outra janela uma vez, excluindo as execuções já sondadas antes de aplicar os limites de SQL. A rotação usa a ordem dos motores ativos no PostgreSQL e só atua após disputa no mesmo tenant e namespace. O banco continua decidindo cada concessão.

| Ensaio com PostgreSQL descartável e papel `sagat_app` | Resultado |
|---|---|
| Quatro workers, dois por réplica, quatro tarefas, transações presas por barreiras até todos chegarem à concessão | Sem rotação, cada worker fez 1, 1, 3 e 3 sondagens, respectivamente. Com rotação, os inícios das réplicas ficaram nas posições 0 e 2 e cada worker fez uma sondagem. As quatro tarefas foram concedidas uma vez em cada cenário. Testes de controle e de rotação em `07d6a6c7b`. |
| Vinte execuções bloqueadas no início da fila, janela de vinte, limite de oito | Antes da mudança houve 20 sondagens. Com o limite houve 16, oito por busca. Ambas as respostas ficaram vazias. Uma nova tentativa curta por sessão evita repetir imediatamente a mesma disputa. |
| Oito bloqueios e uma nona execução livre | A segunda busca encontrou a nona execução. O teste de tempo separado em `9744d9107` mediu 74,807 ms desde a entrada no poll até a entrega, incluindo as duas buscas. É uma observação local com Colima. |
| Cliente 1.4 e nove compensações com escopo, depois cliente 1.5 e réplica antiga | No primeiro caso apenas a raiz elegível foi selecionada. No segundo, dez candidatos foram lidos e uma transação de concessão foi contada. Testes em `9aab80e7b`. |

Esses testes medem a disputa controlada. A redução de oito para quatro sondagens não estima a taxa de transições por segundo. A tabela da primeira medição continua descrevendo o candidato anterior. Faltam as cinco repetições em ambiente controlado, carga de chegada fixa com dois e oito workers por réplica e a variação de `pg_stat_statements` por concessão. A notificação após commit continua pendente.

### Verificações da continuação

- `SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --locked -p sagat-tests --test integration_claim_transition_efficiency -- window_order work_budget` passou nos 26 casos selecionados. O teste de tempo ficou separado e passou com o [comando do guia do motor](../../../docs/runbooks/execution-engine.md#check-progress-behind-locked-runs).
- Com o mesmo papel, `integration_workflow_primitives` passou nos quatro casos de capacidade e compatibilidade. `integration_platform_foundation` passou em 29 testes de migração e nos 48 de `runtime_privileges::`. A correção `d98a94072` verifica as três colunas do registro e as três consultas completas de candidatos. O banco negou a leitura de `token_hash` e da tabela inteira. Nenhuma permissão foi adicionada.
- `integration_events_webhooks_messaging` passou nos 15 testes selecionados de conectores e Kafka. Passaram também 47 testes de `sagat-infra-connectors`, 46 de configuração do motor, nove de ordem e contadores e 22 do serviço gRPC.
- `SAGAT_SDK_SCENARIO=<cenário> cargo test --locked -p sagat-tests --test sdk_conformance -- --ignored --nocapture` passou para `schedules-operate`, `schedules-crud` e `schedules-overlap` em TypeScript, Go, Python, C#, Java e Rust. O primeiro ensaio de operação inverteu a ordem de duas ações nas seis linguagens. O serviço de teste usava a hora da máquina para a ação ignorada e a do PostgreSQL para a iniciada. A correção `34ad0eb59` usa o relógio sincronizado do servidor. Os resultados esperados permaneceram intactos. Os quatro testes de `integration_schedules_bulk_operations run_provenance::` passaram.
- Os 58 testes de `test_migration_order`, `test_offered_minor`, `test_release_notes` e `test_protocol_against_release` passaram. A conferência de ordem comparou 117 migrações com `v0.1.0`, `v0.2.0` e `origin/develop`. O protocolo oferecido continua em 1.6.
- `cargo fmt --check` e Clippy com `-D warnings` nos pacotes e alvos afetados passaram. A dependência vendorizada `rskafka` emitiu 14 avisos. A suíte completa do workspace e a publicação ficam fora desta verificação dirigida.

Para reverter o experimento, restaurar `SAGAT_POLL_BOUND=0` e `SAGAT_POLL_SPREAD=false` e reiniciar o motor. São os valores de fábrica. Não há migração associada a esses controles.
