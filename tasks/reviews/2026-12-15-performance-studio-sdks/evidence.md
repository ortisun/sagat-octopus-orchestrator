# Resultado da integração de autoria

**Primeira medição** `032ca6a48`, na branch `feature/050-integrated-authoring`, com base em `origin/develop` no commit `e8d500190`. [Plano](plan.md) · [Lista de aceite](todo.md) · [Medição inicial](baseline.md)

[Autoria e desempenho em 19 de dezembro](#autoria-e-desempenho-em-19-de-dezembro) · `610f3deb9`

[Medições anteriores de contenção](#despacho-com-duas-réplicas) · `9744d9107`

[Capacidades, editor e despacho](#capacidades-editor-e-despacho) · `c2cb27309`

[Consolidação da base em 26 de dezembro](#consolidação-da-base-em-26-de-dezembro) · `f084bf46c`

[Corpos, scripts e versões no Studio](#corpos-scripts-e-versões-no-studio) · 26/12/2026

[Edição e operações nos SDKs](#operações-e-edição-de-etapas-nos-seis-sdks) · [Medições de transições](#medição-de-transições-no-candidato-cf7343b23) · [Sondagens por concessão](#sondagens-por-concessão)

## O que já funciona em conjunto

Uma pessoa pode criar um script no inspetor de um nó, abrir um rascunho compartilhado ou copiar uma versão pronta para outro script. O editor carrega Monaco sob demanda, salva o rascunho e usa o runner isolado para executar o teste. Escolher uma versão pronta ou usar **Use this version** troca o digest do nó. Editar o rascunho ou fechar o editor conserva o vínculo anterior. A criação de uma cópia preserva os limites e a política de rede da versão de origem. O servidor continua verificando o acesso e as cotas.

Ao aplicar uma versão pronta, o Studio salva em `metadata.labels` uma referência de autoria para aquele nó e corpo. Ela contém o número da versão e uma impressão digital, sem o código, o nome ou o identificador do script em texto aberto. O inspetor só restaura uma combinação que aparece nas listas autorizadas do namespace e confere versão, linguagem e digest. Uma versão antiga pode exigir carregar mais páginas. Sem referência válida, o autor escolhe a origem. Abrir o código e fazer uma cópia exigem nova leitura autorizada.

O Studio envia a revisão que salvou ao testar e publicar. Quando outra pessoa altera o código entre a leitura e a admissão do trabalho, o servidor devolve conflito. O teste concorrente mantém o lock até observar a espera no PostgreSQL e verifica a ausência de novos testes e versões. Clientes antigos ainda podem enviar a requisição sem revisão. Resultados anteriores à migração não comprovam qual revisão foi testada.

Os seis SDKs podem trocar localmente o artefato de um script no nível principal do documento. É preciso informar o digest anterior e o novo. Uma seleção ambígua, um digest inválido ou uma versão anterior divergente interrompem a operação. O caso compartilhado `authoring-edits` troca o artefato da etapa `score` e exige a representação canônica original, inclusive as classificações. A operação não cria uma versão no servidor. [Contrato](../../../sdks/SPEC.md#local-script-edits-od-2026-12-15-1)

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

## Autoria e desempenho em 19 de dezembro

A aplicação testada corresponde a `df87a3865`. O teste adicional de desempenho está em `610f3deb9`. A cópia de testes usa as dependências fixadas, os contêineres do projeto e diretórios de compilação privados. Os arquivos JSON mantêm a saída original. Nessa cópia sem diretório Git, o coletor informa `commit: unknown` e `dirty: true`. As medições de carga do sistema são as que o coletor registrou ao terminar cada cenário.

### Construção de workflows nos seis SDKs

Em `b70e3c8e9`, o teste de ciclo indireto em Go reproduziu estouro de pilha em um processo isolado. Outra regressão aceitou um fim adicionado depois da composição em um ramo paralelo dentro de uma saga. A validação agora distingue o caminho ativo de um ramo já percorrido e conserva o contexto da saga. Em C#, a junção de três fluxos aceitava um ciclo porque os identificadores tinham sido capturados antes da última alteração. A junção passa a verificar os fluxos alcançáveis antes de modificar o builder. O contrato exige um erro de validação e independência dos documentos retornados.

| Diretório em `sdks/` | Verificação | Resultado |
|---|---|---|
| `go` | `go test -race ./...`, `go vet ./...`, `gofmt -l` nos arquivos alterados | 11 pacotes passaram e nenhum arquivo pendente de formatação |
| `dotnet` | `dotnet test --no-restore`, `dotnet format --no-restore --verify-no-changes` | 559 testes passaram e formatação válida |
| `python` | `pytest`, `mypy`, `ruff` com Python 3.14 | 423 testes passaram, 48 arquivos verificados pelo mypy |
| `java` | `./mvnw -o -q verify` | 307 testes do SDK em 19 relatórios do Surefire, sem erro, falha ou exclusão |
| `typescript` | `npm test` | 196 testes passaram |
| `rust` | `cargo test --offline --locked`, `cargo fmt --check`, `cargo clippy --offline --all-targets --locked -- -D warnings` | 180 testes passaram, incluindo dois de documentação. Formatação e Clippy passaram |

Depois de preparar as seis linguagens com `bash sdks/<linguagem>/conformance/prepare.sh`, os dois cenários comuns passaram. Os documentos canônicos permaneceram iguais.

```sh
for scenario in builders classification
do
  SAGAT_SDK_REUSE=1 SAGAT_SDK_SCENARIO="$scenario" cargo test --offline --locked -p sagat-tests --test sdk_conformance -- --ignored --nocapture
done
```

### Seleção, cópia e execução no Studio

- Em `0871846a4`, quatro testes detectaram opções antigas após uma negativa de acesso e dados desatualizados depois da publicação. A paginação alcançou o script 201 e uma versão pronta depois de 50 falhas. Os testes cobrem a troca de namespace e a atualização das duas listas após publicar.
- Em `df87a3865`, dois scripts com o mesmo digest reproduziram a reutilização de código em cache ao reabrir a cópia. A leitura agora exige autorização atual e confere a identificação da versão. Naquela revisão, depois de reabrir o workflow, o autor ainda precisava escolher a origem explicitamente.
- Em `edf6374e4`, os testes de criação inicialmente recusaram Go e Java na simulação do Studio. A simulação passou a reconhecer as cinco linguagens. O teste `studio_starters_require_a_runner_for_their_own_language` passou contra PostgreSQL com o papel de execução. Sem runner compatível, cada teste chegou a `Unavailable` e liberou a cota. Os três testes em contêineres executaram os exemplos reais de TypeScript, Python, C#, Go e Java em ARM64. Todos devolveram 42 para a entrada 21. A execução local incluiu explicitamente os testes que exigem imagens nativas.
- No Studio, 254 testes em 18 arquivos passaram. A verificação de tipos, o lint, a comparação com OpenAPI e o build de produção passaram. A jornada `US02` passou no Chromium em 16,3 segundos, incluindo a troca do digest apenas ao aplicar a versão pronta. A formatação Rust e o Clippy dos dois alvos de integração passaram. Houve avisos preexistentes em `vendor/rskafka`.

```sh
(cd frontend/apps/studio && npm test -- WorkflowEditor.inspector WorkflowEditor.inline-script scripts/)
(cd frontend && npm run lint && npm run typecheck && npm run typecheck --workspace @sagat/e2e && npm run check:api)
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --locked --offline -p sagat-tests --test integration_inline_code_sandbox --test integration_inline_code_sandbox_containers -- studio_ --include-ignored --test-threads=1
SAGAT_STUDIO_GREP=US02 cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
```

### Mil nós no Chromium

O teste usou o build de produção em um Apple M3 Max com 16 núcleos lógicos e 48 GiB de memória, Darwin 25.6.0 ARM64, Node 26.13.1 e Chromium 153.0.8010.12 sem interface gráfica. Cada cenário abriu três contextos novos. Consulte o [grafo](studio-canvas-2026-12-19.json), a [edição](studio-inline-2026-12-19.json) e a [referência anterior](../../../tests/performance/reports/workflow-studio.md).

| Medida em milissegundos | Rodada 1 | Rodada 2 | Rodada 3 | Mediana |
|---|---:|---:|---:|---:|
| Abertura do grafo | 1.009 | 1.034 | 1.011 | 1.011 |
| Tecla Enter até abrir o inspetor | 169 | 165 | 192 | 169 |
| Criação do script até o código aparecer no Monaco | 754 | 555 | 740 | 740 |
| Digitação de um comentário curto até a confirmação visual | 231 | 221 | 230 | 230 |
| Início da mesma digitação até a resposta da gravação | 1.676 | 1.596 | 1.661 | 1.661 |

A mediana de abertura ficou 33 ms acima da referência de 978 ms. O pior tempo ficou abaixo do limite de 3 segundos. Ao mover o grafo e dar zoom, a mediana por quadro foi 16,7 ms e o maior percentil 95 foi 16,8 ms, dentro dos limites de 33,4 e 50 ms. Nenhum quadro ultrapassou 50 ms. Três rodadas em uma máquina compartilhada não demonstram ganho de desempenho.

A medição do Monaco inclui o tempo de automação e a espera pelo salvamento automático. Na primeira tentativa, recarregar a página encerrou a sessão em memória. O teste agora inicia uma nova sessão e reabre o workflow. Nas três rodadas o texto persistiu, o editor saiu da página ao fechar e o digest permaneceu igual. O cenário não mede a latência de uma tecla isolada nem comprova a liberação de todos os modelos do Monaco.

```sh
for scenario in 'PERF a workflow' 'PERF inline Monaco'
do
  STUDIO_PERF=1 STUDIO_PERF_OUT="$(mktemp)" SAGAT_STUDIO_REBUILD=0 SAGAT_STUDIO_GREP="$scenario" cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
done
```

### Conciliação com a nova estrutura do projeto

Em `099956592`, o verificador de desenhos aprovados voltou a passar. A descrição do processo de ativação de capacidade, introduzida por `91cd5f29a`, passou para as evidências da tarefa 041-5. A definição aprovada foi preservada.

A simulação `git merge-tree --write-tree --name-only 2b1fd02be 14eb17052` encontrou 20 caminhos em conflito depois de incluir as evidências. A base comum é `4311f03c4`. O trabalho local continua separado de `origin/develop`. A simulação não altera a árvore de trabalho.

- Em `crates/application/src/worker.rs`, preservar os campos `poll_bound` e `poll_spread` e a correção do comentário de `step_logs_enabled`. O valor implementado é `false`. Nenhuma otimização ou capacidade muda de padrão.
- Conciliar o protocolo do worker, as verificações de arquitetura, as decisões do proprietário e as notas de versão com os caminhos atuais de `docs/`. Preservar a autorização de 15/12 e as condições de publicação.
- Transportar os registros dos SDKs, Studio, classificação, agendamentos, logs e despacho para os nove documentos conflitantes em `docs/specs/` das features 006, 007, 016, 018, 041, 050 e 052.
- Incorporar o conteúdo que ainda se aplica dos dois guias do frontend e dos quatro registros antigos de 005, 007, 016 e 041 que o projeto reorganizou. Verificar também os links, contratos e testes que carregam arquivos por caminho.

## Consolidação da base em 26 de dezembro

O merge local `f084bf46c` reúne `5e319e119` e o novo `origin/develop` em `07b7a9cc7`. O comando
`git rev-list --left-right --count 07b7a9cc7...f084bf46c` devolveu `0 45`.
Os 21 conflitos foram resolvidos. O único arquivo Rust em conflito, `worker.rs`, mantém os dois
ajustes de sondagem e documenta que a captura de logs está desligada por padrão.
O [registro de decisões](../../../docs/project/owner-decisions.md) preserva o plano de versões
de 12/12 e a aprovação de 15/12. A integração mantém o limite de protocolo em 1.6.
O histórico das quatro correções está em [O que foi integrado](#o-que-foi-integrado).

Antes do merge, `git diff --shortstat 66d051725..HEAD` indicou 311 arquivos alterados na branch
de autoria e a mesma comparação com `origin/develop` indicou 2.886. A consulta de branches e
`git worktree list`, seguida de `git status -sb` por área, identificou 26 áreas. Havia edições locais
nas branches de revogação de acesso, controle de vazão de 022, armazenamento de 041 e captura Java
de 041. A conciliação ocorreu em uma área temporária própria, sem usar essas edições. A tabela
de migrações das notas de versão agora inclui as três migrações adicionais.

| Verificação no candidato | Resultado |
|---|---|
| `git diff --check 07b7a9cc7..f084bf46c` | Sem erros nas alterações da campanha |
| `python3 scripts/check-architecture.py` | 25 pacotes e nenhuma violação |
| `python3 scripts/check-docs.py --strict` | 505 páginas, zero erros e 45 avisos |
| `python3 scripts/check-migration-order.py --base origin/develop` | 117 migrações, última `20270221000000`, comparadas com `v0.1.0`, `v0.2.0` e a base |
| `python3 -m unittest scripts.tests.test_migration_order` | 29 testes passaram |
| `cd frontend && npm run check:api` | Tipos iguais ao contrato em `contracts/openapi.yaml` |

## Capacidades, editor e despacho

### Capacidades de publicação

Em `0e06ed531`, `GET /v1/version` passou a informar `workflow.collection-operators` e
`workflow.reset-reapply` quando a réplica aceita os respectivos campos na publicação. O primeiro
nome segue a configuração do serviço de definições. O segundo segue o valor efetivo do leitor de
documentos de workflow. A lista é comum aos tenants e não concede acesso. A resposta anterior
omitia a lista e falhou no novo teste.

Os três testes de contrato passaram, inclusive o acesso por dois tenants. Um teste de aplicação
cobriu as quatro combinações dos dois ajustes. Em `6b8b78f40`, o leitor do Studio passou pelo
cenário de acesso, falha de atualização com `503` e recuperação. O leitor considera as duas capacidades
indisponíveis durante a falha. A ligação desse leitor aos controles da paleta e do inspetor continua aberta no item 12.

```sh
cargo test --locked -p sagat-tests --test contract_rest_workflow_studio capabilities
cargo test --locked -p sagat-application --lib capabilities
cargo check --locked -p sagat-control-plane
```

### Editor compartilhado

Em `f986def35`, o teste `waits for a fresh draft, cancels a pending read on close and refuses the wrong origin`
reteve a resposta e reproduziu a abertura de uma revisão anterior. A correção exige a leitura atual
e confere o identificador e o namespace antes de iniciar o editor. O teste também confirmou o
cancelamento ao fechar, a rejeição das duas origens erradas e a nova abertura com a revisão atual.
Naquele candidato, a escolha da origem ainda era explícita. A persistência entrou em `3f861fcb4`.

No Studio, 260 testes de 20 arquivos passaram. O lint dos arquivos alterados, a comparação com o
OpenAPI e a verificação de tipos do Studio e das jornadas passaram.

```sh
cd frontend/apps/studio
npm run typecheck
npm run check:api
npm test -- --maxWorkers=2 WorkflowEditor.inspector WorkflowEditor.inline-script scripts/ src/api/capabilities.test.tsx src/api/endpoints.test.ts
```

A jornada US02 passou no Chromium em 20,2 segundos. O teste executou o código no ambiente
isolado, copiou a versão no inspetor e mudou o resultado de 42 para 63. O nó manteve o artefato
anterior até o usuário escolher a versão pronta. A leitura do workflow pela API confirmou o
novo digest após a publicação. Não houve erros no navegador.

```sh
bash sdks/typescript/conformance/prepare.sh
(cd frontend && npm run typecheck --workspace @sagat/e2e)
SAGAT_STUDIO_GREP=US02 cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
```

### Rotação entre réplicas

A primeira execução teve 24 sucessos, duas falhas e uma medição ignorada. Sob carga na máquina
compartilhada, uma réplica precisou de três sondagens em vez de uma e a outra perdeu a rotação
esperada na terceira rodada. Os testes deixavam a passagem do tempo entre chamadas ao PostgreSQL
decidir se a contenção ainda valia.

Em `a4b296427`, as barreiras continuam no banco real. Os casos de ordenação fixam o instante usado
para registrar a contenção e decidir a rotação. A produção usa o relógio monotônico do sistema.
O teste de fronteira confirma a rotação aos 999 ms e a expiração aos 1.000 ms. O prazo das
concessões, a ordem sem disputa e os padrões de configuração permanecem iguais.

Passaram os oito testes unitários e os quatro casos de integração direcionados. Na repetição dos
dois grupos com o papel `sagat_app`, 26 testes passaram e um foi ignorado. A medição de 100 ms
exige uma máquina ociosa e continua separada. Não houve nova medição de vazão.

```sh
cargo test --offline --locked -p sagat-application --lib worker::poll_order
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_claim_transition_efficiency -- work_budget window_order
cargo fmt --all -- --check
cargo clippy --offline --locked --no-deps -p sagat-application -p sagat-api-http -p sagat-control-plane --lib -- -D warnings
```

A formatação e o Clippy acima passaram. A primeira tentativa de `bash scripts/verify.sh --no-tests`
parou com 16 GiB livres. Quando o espaço superou o mínimo de 20 GiB, passaram formatação,
Clippy, arquitetura e documentos. Dos 346 testes dos scripts, houve 344 sucessos, uma falha
na comparação com os cenários da versão anterior e um teste opcional de falha do Compose
ignorado. A correção e sua verificação estão descritas abaixo. O conjunto completo de integração
e a lista de release continuam pendentes.

### Erros dentro de laços e coleções

Antes de `c2cb27309`, a expressão inválida ficava sem caminho e a falta de retorno apontava para
a lista de nós. Os dois casos falharam em `body_locations`. No Studio, três erros internos
apareceram no nó principal de mesmo nome. O caminho do corpo agora tem prioridade sobre o
identificador na seleção da tela principal. O painel conserva o caminho e o editor visual de
corpos segue aberto no item 12.

O teste `a_body_problem_is_placed_in_its_body_even_with_a_colliding_root_id` passou, junto com
os demais casos do editor e da validação. Foram 180 testes em nove arquivos, com sobreposição
com a bateria anterior. A verificação de tipos, o lint dos dois arquivos e a comparação com
o OpenAPI passaram.

```sh
cd frontend/apps/studio
npm test -- --maxWorkers=2 validationModel.test.ts WorkflowEditor ValidationPanel
npm run typecheck
npm run check:api
```

A aplicação passou nos três testes de localização, nos 50 do serviço e nos dois da resposta HTTP.
Os 347 testes do conversor passaram, com uma medição de desempenho ignorada. O Clippy detectou
o aumento do tamanho do erro. O escopo opcional agora usa um ponteiro e a nova execução passou.
A integração com o papel `sagat_app` passou em 14 testes.

```sh
cargo test --offline --locked -p sagat-application --lib definitions
cargo test --offline --locked -p sagat-application --test definition_service
cargo test --offline --locked -p sagat-api-http --test collection_operator_errors
cargo test --offline --locked -p sagat-infra-ir --no-fail-fast
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_workflow_primitives -- chain_handoff collection_operators_switch
cargo clippy --offline --locked -p sagat-application -p sagat-infra-ir -p sagat-api-http -p sagat-tests --all-targets -- -D warnings
```

### Compatibilidade dos SDKs

O verificador recusou três arquivos modificados dos cenários da versão 0.2.0. O cenário
`builders` exigia uma rejeição nova e `classification` exigia a operação de troca de digest.
Em `e7e582798`, os casos comuns voltaram aos arquivos de `07b7a9cc7`. O cenário separado `authoring-edits`
mantém as duas verificações nos clientes atuais. O documento e o texto canônico esperados
coincidem com os de `classification`. Nenhuma exceção de compatibilidade foi adicionada.

`python3 -m unittest scripts.tests.test_released_scenarios` passou nos 14 casos, inclusive
`test_the_repository_passes`. A comparação cobriu 174 arquivos de `v0.2.0`.

O primeiro teste de comparação de documentos encontrou 140 documentos com 27 coleções, em vez
de 139 com 27. Conferi a nova entrada e atualizei a contagem. O teste
`every_earlier_document_still_decodes_and_encodes_byte_for_byte` passou sem excluir documentos.

O registro de cenários passou. Na execução de 111,59 segundos, os seis SDKs passaram em
`authoring-edits`, `builders` e `classification`. O primeiro e o último validam a construção
local. Somente `builders` inclui a fase de servidor.

```sh
cargo test --offline --locked -p sagat-tests --test sdk_conformance every_scenario_declares_phases_with_reviewed_expected_documents
SAGAT_SDK_SCENARIO=authoring-edits,builders,classification cargo test --offline --locked -p sagat-tests --test sdk_conformance -- --ignored --nocapture
```

O comando abaixo extraiu os SDKs de `v0.2.0` e os executou contra o servidor atual.
Passaram os cenários `builders` e `classification` em TypeScript, Go, Python, C# e Java,
em 41,87 segundos. A versão 0.2.0 ainda não incluía o SDK Rust. Esta amostra não cobre
outros cenários da versão nem os consumidores externos de referências de histórico.

```sh
SAGAT_SDK_SCENARIO=builders,classification bash scripts/test-released-sdk-compat.sh v0.2.0
```

A bateria de scripts não foi repetida por inteiro após a correção. Foi repetido o módulo
afetado, incluindo o teste que havia falhado. Continuam pendentes a medição em máquina
ociosa, os demais cenários da versão anterior e os ensaios completos de atualização e reversão.

## Corpos, scripts e versões no Studio

A paleta cobre os 19 tipos da raiz e os 14 dos corpos, com teste de divergência contra o
schema. O editor preserva entradas ilegíveis e impede a alteração de nós legados ou sem
capacidade. A substituição de um nó legado redireciona a entrada e os links na mesma
operação de desfazer. Os corpos compartilham o histórico do workflow. Uma mudança em corpo
compartilhado exige confirmação. Os commits são `7190ef74b`, `53560ee7f`, `4acab037d` e
`3accfe7a6`. O inspetor mostra os problemas da validação atual junto aos campos.

Com `3f861fcb4` e `810f56c08`, o teste `ScriptOrigin.test.tsx` comprova a seleção entre dois
scripts e duas versões de digest igual. Antes, selecionar a segunda origem não gravava nada.
Os casos cobrem também troca de namespace, permissão ausente, mudança de linguagem ou de
digest e ausência da referência. `InlineLifecycle.test.tsx` exercita o componente real do
Monaco com a interface da biblioteca simulada. Após recusa da gravação, o descarte libera
o modelo, remove a consulta de código e devolve o foco ao botão. Abrir outro nó pelo
teclado carrega o texto correspondente, sem gravar o workflow.

Em `36158fe6c`, a perda da resposta ao iniciar teste ou publicação provoca consulta ao
histórico, sem repetição automática. A API de teste pode criar outro trabalho se o autor
reenviar o pedido. Os quatro testes novos primeiro falharam. Depois, passaram 49 casos
com `npm test -- --maxWorkers=1 scripts/Publish.test scripts/TestRun.test WorkflowEditor.inline-script ScriptOrigin`.

### Jornadas e falhas

Com PostgreSQL e contêineres descartáveis, o primeiro ensaio teve três sucessos e duas
falhas. O servidor recusou o gatilho manual em coleção. A jornada agora remove esse
gatilho explicitamente e monta uma atividade seguida de retorno. A recarga encerrou a
sessão em memória. O teste voltou a autenticar o autor e conferiu a seleção salva. As
cinco jornadas passaram no Chromium. Mais três passaram no mesmo build sem sandbox.
Publicaram um laço de cada tipo com corpo compartilhado, uma continuação limitada e
um switch com as três saídas de aprovação. O teste com Iceberg cobre o seletor com
conexões simuladas. A publicação com catálogo real permanece na tarefa 050-13.

```sh
SAGAT_STUDIO_GREP='US01|US02' cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
SAGAT_STUDIO_REBUILD=0 SAGAT_STUDIO_NO_SANDBOX=1 SAGAT_STUDIO_GREP='US01 publishes' cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
SAGAT_TEST_AS_RUNTIME_ROLE=1 RUST_TEST_THREADS=1 cargo test --offline --locked -p sagat-tests --test fault_inline_code_sandbox --test integration_inline_code_sandbox_containers --test integration_inline_code_sandbox --no-fail-fast -- --include-ignored 'loss::' 'engine::' 'races::' 'lifecycle::' 'studio_starters_require' 'a_cpu_burn_is_stopped'
```

O último comando passou nos 12 testes de falha, em um teste de indisponibilidade do
runner por linguagem e nos nove testes selecionados de contêineres. Incluem perda do
runner, cancelamento, falha na compilação, limite de tempo e exemplos das cinco linguagens.

### Mil nós no candidato 810f56c08

[Resultados brutos e ambiente](studio-2026-12-26.json). Três contextos novos no Chromium
153, Apple M3 Max, 16 núcleos, carga média de um minuto de 10,8. Os dois cenários passaram.
A mediana de abertura foi 1.048 ms, ante 1.011 ms no dia 19. A pior latência p95 por quadro
foi 16,8 ms. O pico de heap observado foi 117 MB. A criação até o Monaco mostrar o código
levou 549 ms na mediana, ante 740 ms. Digitar um comentário até a confirmação visual
levou 237 ms e até a resposta do salvamento, 1.592 ms. Esses tempos incluem automação e
espera da gravação. Três rodadas em máquina compartilhada não demonstram ganho no motor.

```sh
STUDIO_PERF=1 STUDIO_PERF_OUT="$(mktemp)" SAGAT_STUDIO_REBUILD=0 SAGAT_STUDIO_NO_SANDBOX=1 SAGAT_STUDIO_GREP='PERF a workflow|PERF inline Monaco' cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
```

### Verificações do conjunto integrado

Em `36158fe6c`, o comando abaixo passou nos 634 testes de 56 arquivos do Studio.
A comparação encontrou os mesmos tipos no OpenAPI e no cliente. O pacote das jornadas
também passou na verificação de tipos.

```sh
(cd frontend/apps/studio && npm run typecheck && npm run lint && npm run check:api && npm test -- --maxWorkers=1 src/features/workflows/ src/model/ src/features/scripts/ src/api/capabilities.test.tsx)
(cd frontend && npm run typecheck --workspace @sagat/e2e)
```

Em `9bdebb1ea`, a indisponibilidade de imagem foi reproduzida separadamente. O mesmo pedido de compilação
válido não produziu `BuildFailure::Unavailable` com a imagem disponível. Com a imagem
ausente e o registro inacessível no endereço de loopback, o erro foi o esperado.
Passou um teste com o comando abaixo.

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --locked --offline -p sagat-tests --test fault_inline_code_sandbox missing_typescript_image
```

### Dois pedidos com versões fixadas

No candidato `0792a1638`, passaram as oito jornadas em 51,2 segundos de Chromium. O alvo Rust
terminou em 57,03 segundos. O SDK TypeScript criou o documento com um switch, uma atividade
e um script. O Studio renomeou o destino do switch e publicou a primeira versão. O worker
foi parado antes de admitir o primeiro pedido. Com a atividade pronta, a segunda publicação
trocou o script e o teste comparou os nós com a saída de `repinScript`. Depois de admitir o
segundo pedido e reiniciar o worker, ambos terminaram com sucesso. Cada pedido manteve o
`versionId` esperado. O histórico de execuções do sandbox confirmou o digest e o nó
`calculate` de cada um. O teste observa duas chaves distintas de idempotência da atividade.
Não simula perda de aviso nem prova efeitos externos únicos.

O primeiro ensaio ficou em `RUNNING`. O laço do teste atendia somente builds e testes de
código. O teste passou a usar o serviço de produção do runner e aguardar sua finalização.
Em seguida corrigi duas premissas da asserção. O campo `run.version` conta eventos e não
identifica a definição. A ordem da lista de versões também não identifica o pedido.

```sh
SAGAT_STUDIO_REBUILD=0 SAGAT_STUDIO_GREP='US01|US02' cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
cargo clippy --no-deps --locked --offline -p sagat-tests --test e2e_workflow_studio --test fault_inline_code_sandbox -- -D warnings
rustfmt --check --edition 2024 tests/fault/inline-code-sandbox/engine.rs tests/e2e/workflow-studio/studio_journeys.rs
```

O build de produção usado foi recompilado após a mudança em `36158fe6c`. O Clippy dos
dois alvos e a formatação passaram. O verificador de arquitetura passou em 25 crates.
A verificação estrita dos documentos encontrou 505 páginas, zero erros e 45 notas.
A campanha mantém os limites de publicação, o protocolo 1.6 e as opções de despacho anteriores.

## Operações e edição de etapas nos seis SDKs

Em `933d3c5f7`, os clientes ganharam leitura tipada da atividade e do sucessor,
troca de atividade e reconexão de atividade ou script na lista principal.
Os métodos devolvem cópias independentes e conferem o campo esperado.
A verificação do grafo completo e a publicação continuam na plataforma.
O primeiro teste devolveu `payments.previous` onde a referência exigia
`payments.charge`. Depois da mudança, os três cenários passaram nas seis
linguagens em 58,26 s, com as saídas canônicas originais.

A jornada US02 passou de novo no Chromium em 28,9 s. O Studio salvou os mesmos
nós que o TypeScript produziu ao trocar a atividade e ao mudar e restaurar a
saída da etapa. A jornada também repetiu os dois pedidos com versões distintas.

Em `0161d7575`, os clientes passaram a enviar o caminho da iteração já
previsto na API. Rust já oferecia a opção no cliente. Seu executor de testes
também passou a usá-la. Antes da correção, o TypeScript retornava `NOT_FOUND`
mesmo com a iteração correta. Com a alteração, a revisão antiga gerou
`REVISION_CONFLICT` e as seleções sem caminho ou da iteração errada geraram
`NOT_FOUND`. O leitor recebeu 403 e o outro tenant recebeu 404. Um índice
inválido e o caminho enviado em uma pausa falharam localmente.

Na resposta perdida, cada linguagem registrou uma ocorrência de
`step.retry_requested` e uma de `saga.step_retried`. Só
`lines[0]/reserve~c` passou a `READY`. O worker ficou parado para medir
exatamente essa decisão. O teste de compensação separado recusa repetição
cega de um efeito incerto. Os sete cenários operacionais passaram em 215,35 s.
O teste de integridade dos documentos esperados passou e o verificador de
cenários publicados conferiu 174 arquivos de `v0.2.0`.

```sh
SAGAT_SDK_SCENARIO=authoring-edits,builders,classification cargo test --offline --locked -p sagat-tests --test sdk_conformance -- --ignored --nocapture
SAGAT_STUDIO_REBUILD=0 SAGAT_STUDIO_GREP=US02 cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
SAGAT_SDK_REUSE=1 SAGAT_SDK_SCENARIO=scoped-retry,compensation-safety,lost-responses,run-lifecycle,signals-and-events,state-operations,cancellation cargo test --offline --locked -p sagat-tests --test sdk_conformance -- --ignored --nocapture
cargo test --offline --locked -p sagat-tests --test sdk_conformance every_scenario_declares_phases_with_reviewed_expected_documents
python3 scripts/check-released-scenarios.py
```

O terceiro comando reutilizou a compilação dos seis executores preparada pela
execução anterior de `scoped-retry`. Em uma árvore nova, omita `SAGAT_SDK_REUSE`.
Os controles por linguagem também passaram.

| Linguagem | Verificação |
|---|---|
| TypeScript | `npm test` passou em 197 testes de edição e dependências. Após a mudança nas operações, `node --test dist/test/client*.js` passou em 39. |
| Python | `pytest tests/test_workflow.py` passou em 20, `pytest tests/test_client.py` em 38. Mypy conferiu 48 arquivos e Ruff passou. |
| Go | `go test -race ./workflow` e `go test -race ./client` passaram, assim como `go vet` nos pacotes alterados e `gofmt -l .`. |
| .NET | `dotnet test` filtrado para `WorkflowBuilderTests` passou em 85 e para clientes e execuções em 157. `dotnet format --verify-no-changes` passou. |
| Java | `./mvnw -o -q verify` passou nas duas etapas. |
| Rust | `cargo test --locked --test builders` passou em 15. No executor, o teste das opções e os dois de ocultação de texto passaram. Formatação e Clippy passaram após formatar uma asserção anterior em `faults/grpc.rs`. |

## Medição de transições no candidato cf7343b23

As duas execuções usaram um Apple M3 Max, 16 núcleos lógicos e 48 GiB, no
modo de desenvolvimento, com PostgreSQL descartável. Cada uma usou um banco
novo, um tenant e três atividades com resultado vazio por pedido. A máquina
estava compartilhada. A carga média no início era 6,76 e 12,70, respectivamente.
Os registros brutos contêm os tempos em microssegundos, o perfil, o commit,
as configurações do banco e a distribuição das chegadas e conclusões.

| Amostra | Réplicas e workers | Pedidos | Transições | Tempo até a última confirmação | Taxa observada |
|---|---|---:|---:|---:|---:|
| [Fila inicial](gate-2026-12-26.json) | 1 e 16 | 1.000 | 3.000 | 22,249 s | 134,83/s |
| [Chegada de 10 pedidos/s](open-2026-12-26.json) | 2 e 4 | 1.800 | 5.400 | 180,097 s | 29,98/s |

A verificação de integridade, incluindo diário e replay, passou nas duas.
Nenhuma sondagem precisou de retentativa por indisponibilidade. Na fila
inicial, o percentil 99 de uma sondagem completa foi 952,08 ms e o de uma
confirmação foi 143,66 ms. Na carga aberta foram 1.546,71 ms e 270,01 ms.
Esses tempos medem chamadas, não o intervalo entre a prontidão e a concessão
de uma etapa. O atraso do gerador no percentil 99 foi 14,04 ms. O banco
aceitou os 1.800 pedidos dentro de 180 s. Destes, 1.797 concluíram nesse
intervalo. Os três restantes aparecem depois do limite nos tempos brutos.

```sh
samples=$(mktemp -d)
SAGAT_PERF_TRANSITION_MODE=gate SAGAT_PERF_TRANSITION_JSON="$samples/gate.json" cargo test --offline --locked -p sagat-tests --test perf_scalability_ha -- --ignored --nocapture --exact step_transitions_per_second
SAGAT_PERF_TRANSITION_MODE=open SAGAT_PERF_START_RATE=10 SAGAT_PERF_TRANSITION_SECONDS=180 SAGAT_PERF_POLLERS_PER_REPLICA=2 SAGAT_PERF_TRANSITION_JSON="$samples/open.json" cargo test --offline --locked -p sagat-tests --test perf_scalability_ha -- --ignored --nocapture --exact step_transitions_per_second
```

Essa prova valida o instrumento em uma taxa. Não determina a capacidade
máxima, a diferença entre tenants, a latência de scripts nem o ganho de uma
otimização. A variação de carga impede comparar as duas configurações como
uma disputa de desempenho. Os dois experimentos de despacho ficaram
desligados. O piloto de CI exige compilação de produção.

Em `665103418`, o seletor informa quando uma mudança afeta o caminho medido.
O piloto é manual, sem escrita remota. A verificação de 92 testes do seletor
e do cálculo passou, seguida dos cinco testes do cálculo e do piloto. O
`actionlint` passou nos dois workflows. A mutação de 15%, a reversão e o
timeout foram simulados nos testes locais. A execução no GitHub exige que o
workflow chegue à branch padrão e seja disparado sobre `develop`. Não há
limiar calibrado nem bloqueio automático de pull requests.

## Sondagens por concessão

Em `7e425d14a`, a segunda busca da nova tentativa da mesma sessão pode
pular as execuções já sondadas sem progresso. Antes, duas passagens de
oito voltavam às mesmas 16 execuções bloqueadas. O teste
`a_retry_reaches_the_ready_run_behind_two_contended_walks` recebeu zero
tarefas e passou a obter a 17ª com todos os locks mantidos.
`a_bounded_spread_poll_refetches_in_its_own_turn` confirmou a ordem da
segunda busca. O histórico é local, limitado e descartável. Esta prova
cobre o caso reproduzido. Não garante progresso sob toda carga possível.

Passaram 11 testes unitários do motor, 28 de integração com o papel
`sagat_app` e 10 da medição, além do Clippy nos alvos alterados.
O teste de latência de 100 ms exige máquina ociosa e ficou de fora.

```sh
cargo test --locked --offline -p sagat-application --lib -- worker::poll_order worker::claim_counters
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_claim_transition_efficiency -- window_order work_budget
cargo test --locked --offline -p sagat-tests --test perf_scalability_ha -- dispatch:: transition_oracle_tests::
cargo clippy --locked --offline --no-deps -p sagat-application --lib -p sagat-tests --test integration_claim_transition_efficiency --test perf_scalability_ha -- -D warnings
```

Em `5169cc4c9`, quatro consumidores em duas réplicas pediram lotes de
até 16 tarefas. Cada execução tinha uma atividade. A carga oferecida foi
de 12 inícios por segundo por dois segundos, em um único tenant. O teste
contou os comandos do PostgreSQL, inclusive comandos aninhados, inícios,
conclusões e comunicação com o registro de réplicas. Cada linha usa um
banco descartável. As três concluíram 24 execuções e conferiram as
concessões, o histórico, a projeção e a reconstrução de cada execução.

| Resultado bruto | Aceitas nos 2 s | Concluídas nos 2 s | Sondagens por concessão | Comandos por concessão | Até a última conclusão |
|---|---:|---:|---:|---:|---:|
| [Padrão](dispatch-baseline-2026-12-26.json) | 5 | 0 | 59 / 24 | 4.707 / 24 | 8,659 s |
| [Limite de oito](dispatch-bound-2026-12-26.json) | 10 | 1 | 77 / 24 | 4.731 / 24 | 5,525 s |
| [Rotação](dispatch-spread-2026-12-26.json) | 4 | 0 | 56 / 24 | 4.689 / 24 | 8,340 s |

A rotação atuou quatro vezes. O limite não foi atingido. A máquina de 16
núcleos lógicos tinha carga média de um minuto entre 78,18 e 87,87. O
processo usou o perfil de desenvolvimento e nenhuma rodada acompanhou as
chegadas. Estes resultados validam a coleta. Não estimam ganho nem
autorizam ativação. Faltam medir a taxa sustentada de três minutos e
repetir a 80% dela com dois e oito consumidores por réplica no ambiente
definido em 052.

```sh
samples="$(mktemp -d)"
for mode in baseline bound spread
do
  SAGAT_PERF_TRANSITION_MODE=open SAGAT_PERF_DISPATCH="$mode" SAGAT_PERF_START_RATE=12 SAGAT_PERF_TRANSITION_SECONDS=2 SAGAT_PERF_POLLERS_PER_REPLICA=2 SAGAT_PERF_TRANSITION_JSON="$samples/$mode.json" cargo test --offline --locked -p sagat-tests --test perf_scalability_ha -- --ignored --nocapture --exact step_transitions_per_second
done
```

## Verificação do conjunto em f200305c1

A integração local em `feature/050-integrated-authoring` preservou os arquivos
da árvore testada. O verificador de arquitetura aceitou os 25 crates.
`python3 scripts/check-docs.py --strict` examinou 505 páginas, com zero erros
e 45 observações anteriores. `git diff --check f1cc83d55..HEAD` e o
`actionlint` dos dois workflows passaram. Os seis testes selecionados do
cálculo de vazão e do seletor também passaram.

A compilação local do SDK TypeScript, os 87 testes de cliente, operações
e workflows e os tipos das jornadas passaram. A árvore de trabalho recebeu
apenas a dependência ausente `lossless-json` 4.3.2 em `frontend/node_modules`,
copiada da instalação privada feita com o arquivo de versões fixadas.
Os arquivos de dependências do projeto permaneceram iguais.

```sh
(cd sdks/typescript && npm run build && node --test dist/test/client.test.js dist/test/workflow.test.js dist/test/operations.test.js)
(cd frontend && npm run typecheck --workspace @sagat/e2e)
python3 -m unittest scripts.tests.test_throughput_gate scripts.tests.test_select_test_targets.Scope.test_throughput_gate_follows_the_budget_and_its_measurement
actionlint .github/workflows/ci.yml .github/workflows/throughput-pilot.yml
```

### Inventário da auditoria entre tenants

A revisão do item 5 incluiu `3e08ac5e2`, `2de6d6f0c` e `0901f1618`.
A busca `rg -n CrossTenantAccessDenied -g '*.rs'` encontrou 11 ocorrências
em quatro arquivos. O único arquivo de produção é
`crates/domain/src/audit.rs`. Ele declara a ação, o nome armazenado, a
exclusão dos registros antigos e o método que identifica a tentativa
interna. Os outros três arquivos testam o domínio, scripts e eventos.

| Caminho | Verificação |
|---|---|
| `crates/application/src/tenant_boundary.rs` | As consultas passam por `deny_unresolved`, `deny_unresolved_among` ou `deny_unless_own`. O domínio prepara a mesma ação `access.denied.not_found` sem identificador para as duas ausências. |
| `crates/infra-postgres/src/operations.rs` | A consulta do tenant exclui a ação antiga por `WITHHELD_FROM_TENANT`. |
| `crates/infra-postgres/src/security_audit.rs` | O escritor interno recebe a tentativa confirmada em outro tenant. Há limites de gravação e deduplicação. O contador `cross_tenant_probes_total` é atualizado antes dos limites. |
| `scripts/check-architecture.py` | Impede criar essas ações por caminhos paralelos. |

Os 12 testes do verificador, os dois testes de aplicação e a comparação
dos registros no domínio passaram. A validação de banco usa o papel da
aplicação e confere a trilha restrita por uma conexão de observação.

```sh
python3 -m unittest scripts.tests.test_check_architecture.OneWayOfAuditingALookupAcrossTheTenantBoundary
cargo test --offline --locked -p sagat-domain --test audit -- the_tenant_record_of_a_foreign_and_a_missing_identifier_is_the_same
cargo test --offline --locked -p sagat-application --lib -- tenant_boundary::
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_security_multitenancy -- foreign_namespace a_404_that_hides_a_foreign_resource
```

Os cinco testes de integração selecionados passaram em 180,39 s. A
consulta devolveu 404 e gravou uma tentativa na trilha da plataforma.
Os testes de vínculos, saída de rede, quotas e segredos conferiram os
respectivos registros. A bateria anterior de 131 testes está na
[tabela de verificações](#evidência-executada). Resta ensaiar a atualização
conjunta do item 3 antes de fechar a integração do item 5.

### Reaplicação e reversão em banco descartável

O verificador comparou 117 migrações com `v0.2.0`, `v0.1.0` e
`origin/develop`. A última é `20270221000000`. Os 35 testes dos dois
verificadores passaram. Os três testes de banco passaram em 35,18 s.
Uma migração alterada gerou `VersionMismatch`. A instalação vazia aceitou
uma segunda aplicação sem repetir versões. Em outro banco descartável, a
reversão até zero e a reaplicação restauraram a estrutura verificada pelo
teste. Esse ensaio não mede recuperação de dados a partir de um backup.
Nenhum banco de destino foi acessado.

```sh
python3 scripts/check-migration-order.py --base origin/develop
python3 scripts/check-upgrade-boundary.py
python3 -m unittest scripts.tests.test_migration_order scripts.tests.test_upgrade_boundary
SAGAT_TEST_AS_RUNTIME_ROLE=1 RUST_TEST_THREADS=1 cargo test --offline --locked -p sagat-tests --test integration_platform_foundation -- applying_migrations_twice_is_a_no_op a_changed_migration_is_reported_before_the_order rollback_removes_everything_and_forward_restores_it
```

## Pacotes e compatibilidade em 26 de dezembro

Em `c5a3980b3`, `bash scripts/package-sdks.sh "$DESTINO_TEMPORARIO"`
gerou pacotes locais e executou com sucesso um consumidor limpo por SDK.
Os [13 hashes do ensaio](sdk-packages-2026-12-26.sha256) passaram em
`shasum -a 256 -c SHA256SUMS` no diretório gerado. Incluem os pacotes,
a procedência da biblioteca Rust e as notas. O ambiente .NET emitiu um
aviso de verificação das cargas de trabalho. Seu consumidor passou.
Não houve distribuição.

O pacote Rust saiu com 0.3.0 e os outros cinco com 0.2.0. O contrato
`contracts/events.asyncapi.yaml` também declara 0.3.0. Em `d55917439`,
`bash scripts/release-version.sh --release` recusou exatamente essas duas
diferenças, com código 1. A verificação de desenvolvimento informa as
divergências e devolve 0.2.0. A numeração conjunta cabe ao corte da versão.

No mesmo candidato de empacotamento, o comando
`bash scripts/test-payload-classification-compat.sh` passou no teste
`compat::actual_v0_1_0_processes_survive_the_additive_upgrade` em 10,74 s.
O ensaio usou o servidor, o motor e o Studio extraídos de `v0.1.0`
(`6ede1c784`), Chromium e PostgreSQL descartável. Ainda falta o aceite
dos consumidores externos das referências de histórico.

| Controle | Resultado local |
|---|---|
| `cargo audit --deny warnings` com `--file` nos quatro arquivos Cargo.lock do fluxo de entrega | Passaram o workspace, o SDK Rust, a conformidade e o consumidor com as exceções de `.cargo/audit.toml`. |
| `npm audit --omit=dev --audit-level=moderate --json` | Nenhuma ocorrência reportada nas dependências de produção do frontend e do SDK TypeScript. |
| `python3 scripts/check-protocol-against-release.py` com Buf 1.76.0 | Protocolo compatível com `v0.2.0`. |
| `python3 scripts/check-offered-minor.py` | Oito constantes conferidas. A oferta continua em 1.6. |
| `python3 scripts/check-released-scenarios.py` e `python3 scripts/check-release-notes.py` | Mudanças declaradas nos 174 arquivos verificados e notas em dia. |
| `helm lint infra/helm -f infra/helm/examples/ha.yaml` | Um chart passou. O Helm recomenda um ícone. |

Essas auditorias cobrem os arquivos indicados e as exceções do repositório.
A distribuição final continua sujeita à [lista de segurança da entrega](../../../docs/project/roadmap.md#security-exit-checklist-of-every-release).

## Recuperação e falhas em 26 de dezembro

Em `ca1905025`, os testes de falha rodaram com o papel de execução.
Passaram os seis casos de `fault_failover` e os cinco de
`fault_scalability_ha`. Incluem perda de conexões com o PostgreSQL,
falhas de workers, indisponibilidade do broker e réplicas de versões
distintas. As verificações anteriores aceitavam uma reprodução com erro
na promoção assíncrona e ignoravam alterações em campos do histórico.
O relatório agora exige evidência completa e a comparação inclui as duas
trilhas de auditoria.

Em `b1d1ba965`, passaram os três testes de recuperação em PostgreSQL.
O teste `recovery_requires_both_the_key_and_the_object` recusou outra chave
e um arquivo ausente. Com a chave e o arquivo restaurado leu a entrada
da primeira execução. O Clippy do alvo passou com avisos da dependência
vendorizada `rskafka`. Os 45 testes Python de versão, relatório, ordem de
migrações e atualização passaram. ShellCheck e actionlint passaram.

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test fault_failover --test fault_scalability_ha --no-fail-fast
cargo test --offline --locked -p sagat-tests --test perf_scalability_ha -- dr::recovery_
cargo clippy --offline --locked --no-deps -p sagat-tests --test perf_scalability_ha -- -D warnings
python3 -m unittest scripts.tests.test_release_version scripts.tests.test_migration_order scripts.tests.test_drill scripts.tests.test_upgrade_boundary
shellcheck infra/dr/drill.sh infra/dr/verify.sh
actionlint .github/workflows/release.yml
```

Com PostgreSQL 18.7 em uma máquina, `bash infra/dr/drill.sh` em
`b1d1ba965` verificou o manifesto do backup e restaurou 6.000 execuções
e 25.996 eventos em 11,8 s. As 1.500 execuções posteriores ao ponto de
restauração foram descartadas como previsto. O [relatório do ensaio](recovery-2026-12-26.md)
separa a cópia e a promoção do tempo de verificar o histórico, as projeções,
o segredo e o arquivo. As duas trilhas de auditoria coincidiram.

A promoção síncrona levou 0,4 s e preservou 2.420 de 2.420 confirmações.
A assíncrona levou 0,3 s e preservou 2.734 de 2.734 nessa rodada. Atraso de
replicação pode causar perda assíncrona. O tempo de retomada das partições
é uma parcela configurada no cálculo. O ensaio usa chave efêmera e
armazenamento de arquivos local. Faltam a restauração de chaves sob
custódia e a de objetos remotos na topologia de destino.

## Avisos após o commit e recuperação por consulta

Os commits `cbe83be88`, `f049806b1`, `5289d9129` e `13531f59c` cobrem
a coleta nos escritores de `task.ready`, o envio após o commit, as credenciais,
os rastros e a proteção contra excesso de mensagens. Um aviso pode se perder.
A concessão continua dependendo da autorização e do estado no PostgreSQL.

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_hot_path_wake --test integration_claim_transition_efficiency --no-fail-fast
cargo test --offline --locked -p sagat-infra-nats --lib
python3 scripts/check-chart-wake.py
python3 -m unittest scripts.tests.test_hot_path_campaign scripts.tests.test_throughput_gate scripts.tests.test_select_test_targets.DurationTable
```

Na primeira execução passaram 8 casos de aviso e 90 de concessão.
O caso de medição por tempo ficou ignorado. Após ampliar a cobertura,
passaram os 12 casos de aviso com PostgreSQL 18, NATS 2.15.3 e o papel
`sagat_app` em 47,60 s. Com NATS 2.14.6 em contêiner, o caso das credenciais
assinadas e do excesso de mensagens passou em 6,69 s. Antes do limite de
entrada, o receptor excedia os dez segundos do teste. A desconexão protege
o receptor e exige uma política de tráfego separada no broker.

Passaram os 8 testes do registro de esperas, 2 do lote de avisos, 10 do
adaptador NATS e 4 dos escritores de etapas. O chart passou com o aviso
desligado, NATS e Redis. O verificador de arquitetura recusa um escritor
sem coleta ou que avisa antes da confirmação. Os 17 testes da campanha,
do verificador de vazão e das durações passaram. A campanha de `5980d85e0`
exige uma taxa limitada pelo servidor acima de uma sustentada. Faltam as
medições da tarefa 052-9 e a calibração de 30 pares. Nenhum ganho ou
limite de latência foi certificado.

## Migrações e acesso do papel de execução

```sh
python3 scripts/check-migration-order.py --base origin/develop
python3 scripts/check-upgrade-boundary.py
python3 -m unittest scripts.tests.test_chart_wake scripts.tests.test_migration_order scripts.tests.test_upgrade_boundary
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_platform_foundation -p sagat-infra-postgres --test down_migrations --no-fail-fast
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_security_multitenancy --test contract_payload_classification --test integration_payload_classification --no-fail-fast
```

O verificador de `cc18a56b9` e o teste de `f6a10dc46` comparam versão,
resultado e checksum de 117 migrações com o inventário SQLx de uma instalação
descartável. Passaram os dois verificadores e os 43 testes Python.
O primeiro ensaio de reversão teve três falhas em sete testes. A proteção
das revisões retidas em `3222ef059` corrigiu o erro SQL esperado e preservou
os arquivos de instalação. Passaram os 7 testes de reversão e os 135 da
plataforma. Na mesma rodada de segurança passaram os 131 casos de isolamento,
os 18 de contrato e 48 de integração da classificação, com 4 ignorados.
Os inventários de destino e os relatórios de recuperação remota não estavam
no repositório, nos ambientes, nas implantações ou nos nomes de artefatos
disponíveis no GitHub nem na busca no Drive. O ensaio local cobre apenas
a instalação criada pela suíte.

O caso de regressão de G665 conferiu que a referência do histórico não
expõe o digest persistido de uma saída classificada. A prova complementar
abaixo passou nos 7 casos selecionados em 25,32 s. A versão que a agenda
iniciaria determina a classificação. Os testes verificaram autorização,
revelação, auditoria, isolamento e ausência de texto do cliente nos rastros,
rótulos e logs exportados. A compatibilidade com 0.1.0 e o cenário
`classification` nas duas gerações de SDKs estão descritos acima.

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_schedules_bulk_operations -- disclosure:: observability::customer_text
```

## Pacotes da revisão 13531f59c

Com `PYTHON_BIN` apontando para Python 3.13, `bash scripts/package-sdks.sh`
produziu os seis pacotes e todos os consumidores limpos passaram.
O Python 3.15 do sistema tinha falhado ao inicializar o formatador de ajuda
da ferramenta de empacotamento. Na pasta de saída, `shasum -a 256 -c SHA256SUMS`
confirmou os 13 arquivos do [manifesto local](sdk-packages-13531f59c.sha256).
As quatro auditorias dos arquivos Cargo.lock e as duas de dependências de
produção do npm passaram. A revisão inclui as mudanças das solicitações
311 e 312. A numeração conjunta continua a cargo do proprietário no corte
de versão. A conferência dos consumidores externos cabe aos responsáveis
pelas integrações que liam os hashes antigos. Não houve publicação.

Na árvore de `6b33743c6`, com `SAGAT_TEST_AS_RUNTIME_ROLE=1`, o filtro
`connectors::` passou em 13 casos em 49,12 s e o contrato do chart passou
em 31 casos em 10,45 s. Os alvos foram compilados juntos com `--no-run`
e executados separadamente. Para reproduzir os mesmos filtros, use os
comandos abaixo.

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_events_webhooks_messaging -- connectors::
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test contract_scalability_ha
```

Em `bash scripts/verify.sh --all`, passaram formatação, Clippy, arquitetura,
documentação e a suíte dos scripts com 380 casos, um ignorado. A verificação
da documentação após atualizar o plano contou 505 páginas, zero erros e
45 notas. Os comandos antigos `check-agent-config.py` e `check-design-docs.py`
já não existem nesta árvore. O checklist usa os verificadores atuais.

## Dois pedidos e reconciliação pelo Python

```sh
SAGAT_STUDIO_CROSS_SDK=1 SAGAT_STUDIO_REBUILD=0 SAGAT_STUDIO_GREP=US02 cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
npm --prefix frontend run typecheck --workspace @sagat/e2e
```

Em `346ed1374` a jornada passou em 47,50 s. Com a nova falha simulada,
o histórico tinha zero decisões quando se esperava uma. Em `860fda6cb`,
o mesmo alvo de navegador, executado pelo binário já compilado, passou
em 112,88 s. O worker TypeScript retomou os dois pedidos após a perda dos
avisos. O Python repetiu o início do segundo pedido, conferiu a versão e
encontrou uma reserva incerta. O operador recebeu HTTP 403. Após a confirmação
da reserva simulada, a administradora repetiu a decisão com a mesma chave.
O histórico paginado e a auditoria mostraram uma decisão. Foram duas chamadas
de reserva para dois pedidos. A API confirmou os artefatos distintos.
A verificação de tipos passou. No frontend instalado em pasta limpa, passaram
os 11 testes das ferramentas, a verificação de tipos, o contrato da API,
o lint e os 1.612 testes do Studio em 112 arquivos. A instalação compartilhada
tinha falhado em oito testes das ferramentas com a versão local de `minimatch`
e foi preservada.

## Recuperação conjunta em contêineres

Na etapa de compilação do Studio, o TypeScript encontrou sete importações
sem o JSON correspondente. O Dockerfile de `a99ca5233` coloca o schema e
os exemplos de construção nos caminhos que os testes usam. A imagem passou
nos 11 testes das ferramentas e o Vite terminou em 33,70 s. Os quatro alvos
abaixo foram construídos separadamente com o mesmo cache da VM privada.

```sh
for service in database-runner control-plane execution-engine dev-idp
do
  docker build --build-arg CARGO_BUILD_JOBS=1 -f infra/docker/Dockerfile --target "$service" -t "sagat-octopus-orchestrator/$service:dev" .
done
python3 tests/e2e/database-connections/compose.py
```

Use um `TMPDIR` privado já montado na VM. Com a pasta temporária fora da
montagem, o OpenBao não encontrou `server.hcl`. Com a pasta correta, o
ensaio passou nas três verificações. A conexão usou TLS e uma credencial
do OpenBao. A restauração conjunta do PostgreSQL e do snapshot Raft
preservou o resultado, o identificador do pedido repetido e a credencial
válida após o reinício. A versão destruída continuou indisponível. Quando
o provedor parou, o acesso falhou sem usar uma credencial local. O ensaio
usou chaves da própria instalação descartável. Não cobre objetos remotos
ou as chaves sob custódia da instalação de destino.

## Verificação integrada em 27 de dezembro

### Migrações do candidato

`python3 scripts/check-migration-order.py --base origin/develop` encontrou
117 migrações até `20270221000000` e passou contra `v0.1.0`, `v0.2.0`
e `origin/develop` em `07b7a9cc7`. A comparação por versão dos arquivos
`.up.sql` de `git ls-tree -r --name-only <revisão>:crates/infra-postgres/migrations`
separa as 114 da base das três do candidato e das demais propostas.

| Origem | Resultado da comparação |
|---|---|
| Auditoria `0901f1618`, scripts e 016 | No candidato, `20270219000000_platform_security_audit`, `20270220000000_script_test_revision` e `20270221000000_reveal_grants_write_grantee_membership`. |
| 045 em `bdccfc143` | `20270218000000_requirement_hold` ficou separado da alteração de 016. |
| 041 em `8a2d24417` | `20270219000000_step_log_carry` colide com a auditoria se incorporado com esse número. |
| 022 em `1fa9be4dd` e entrega em `9a04c244a` | Das 145 de 022, há 31 além da base. A primeira dessas é `20270130000000`, anterior ao fim da base. `20270216000000_flow_control_grant_failures` e `20270216000000_delivery_acknowledgement_marks` disputam a mesma versão. |

As propostas externas ficaram em suas branches. Antes de incorporá-las,
conferir o inventário aplicado em cada destino. A verificação do banco
descartável não atesta a sequência ou os checksums de produção.

Na revisão `728926e3e`, o ensaio de atualização passou nos sete perfis,
do esquema `20261220000000` ao `20270221000000`. Cada perfil passou
em uma verificação com o código de `v0.2.0` e outra com o código atual.
Os seis últimos reutilizaram o arquivo verificado e a compilação privada
do primeiro com `--prepared-run`. Para reproduzir sem reutilizar o cache:

```sh
for scenario in active-data inflight-worker applied-lookup applied-output-quota scoped-event-cutover redis-callback-cutover cron-trigger-upgrade
do
  python3 scripts/test-release-upgrade-profile.py --scenario "$scenario" || exit 1
done
```

### Suíte completa e correções

`bash scripts/verify.sh --all` começou em `13531f59c`. Passaram formatação,
Clippy, arquitetura, documentação e a suíte de scripts (380 testes, um
ignorado). O comando `RUST_TEST_THREADS=2 cargo test --workspace --locked --no-fail-fast`
somou 7.453 aprovações, seis falhas e 112 ignorados. Entre os alvos que
passaram estão `integration_platform_foundation` (135),
`integration_security_multitenancy` (131) e `integration_workflow_primitives`
(811, mais 24 ignorados). Houve mudanças durante a campanha. A execução
integral não passou de uma vez em uma única revisão.

| Falhas | Diagnóstico e correção | Nova execução do alvo |
|---|---|---:|
| 1 em `collection_operators` | O documento canônico de repetição com escopo em `0161d7575` também usa `forEach`. Em `cb6b5d260`, os totais passaram de 140 e 27 para 141 e 28. A igualdade byte a byte e os casos recusados continuam exigidos. | 14 passaram |
| 1 em `contract_iceberg_writes` | O contrato divergia de `f72bc65ae` em três das 170 operações. O texto de `GET /audit` descreve a trilha isolada, o teste de script informa 409 e a publicação aceita `expectedRevision` opcional e informa 400 e 422. A lista ficou intacta. | 69 passaram |
| 1 em `e2e_inline_code_sandbox` | A tarefa C# ficou em fila. As imagens de compilação e execução usadas pela integração contínua faltavam na máquina virtual privada. | 28 passaram |
| 3 em `integration_iceberg_writes` | O Docker não resolvia o nome do registro para buscar RustFS. Depois da recuperação do DNS, as duas imagens foram obtidas pelos digests de `tests/support/lake.rs`. | 51 passaram |

Após a primeira correção em `202148f53`, a comparação com o arquivo
original voltou a apontar exatamente as três diferenças. Em `93a55f58e`
o teste confere cada adição e a frase substituída, depois compara o restante
com as 170 assinaturas originais. O arquivo de referência coincide com
`origin/develop`. Sem regravação, passaram 69 testes de contrato do Iceberg
e os 18 de classificação. Em `c1d105c28`, a nova execução conjunta
dos quatro alvos passou com 162 aprovações, zero falhas e zero ignorados.
Em `93a55f58e` os mesmos quatro alvos passaram de novo, com a referência
original, também com 162 aprovações, zero falhas e zero ignorados.
Esses resultados se sobrepõem aos da primeira execução.

```sh
cargo test --offline --locked -p sagat-tests --test contract_iceberg_writes --test contract_payload_classification --no-fail-fast
docker build -f runners/dotnet/Dockerfile.builder -t sagat/dotnet-builder:10.0.401 .
docker build -f runners/dotnet/Dockerfile.runtime -t sagat/dotnet-runtime:10.0.12 .
docker pull rustfs/rustfs:1.0.1@sha256:1803faef57627e2d9c2e7d89d655d712ddded5389040054987163043fecb6a3c
docker pull apache/iceberg-rest-fixture:1.10.1@sha256:f7d679d30ac9c640bdeb2c015dff533cd3c8f1c7d491ebcb5d436f9a42db1d6f
cargo test --locked --offline --no-fail-fast -p sagat-infra-ir --test collection_operators -p sagat-tests --test contract_iceberg_writes --test e2e_inline_code_sandbox --test integration_iceberg_writes
```

### Clientes e Studio

Com PostgreSQL 18, NATS 2.15.3 e o papel de execução, o cenário
`serialization` do TypeScript revelou uma diferença de dois segundos
na primeira rodada. O teste contava a partir da criação no banco, 1,859 s
depois da chegada do pedido. Em `9e1a74ed4`, a suíte registra a chegada
do primeiro `POST /v1/runs` aceito por execução. O caso de regressão
passou de 3.598 para 3.600 segundos e continua recusando unidades erradas.
A mudança se limita à suíte.

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 SAGAT_SDK_REUSE=1 RUST_MIN_STACK=16777216 cargo test --offline -p sagat-tests --test sdk_conformance --locked -- --ignored --exact every_sdk_conforms_to_every_scenario --nocapture
SAGAT_TEST_AS_RUNTIME_ROLE=1 bash scripts/test-released-sdk-compat.sh v0.2.0
SAGAT_TEST_AS_RUNTIME_ROLE=1 SAGAT_SDK_SCENARIO=run-lifecycle,serialization,run-input-blobs bash scripts/test-released-sdk-compat.sh v0.2.0
```

Com os executores preparados e alvo privado para o SDK Rust, passaram os
80 cenários nas seis linguagens em 1.734,63 s. Os clientes de `v0.2.0`
passaram nos 60 cenários das cinco linguagens em 1.230,41 s. Com Python
3.13, a repetição dos três cenários afetados nesses clientes passou em 66,41 s.

```sh
samples=$(mktemp -d)
SAGAT_STUDIO_REBUILD=0 STUDIO_REPORTER=list cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
STUDIO_PERF=1 STUDIO_PERF_OUT="$samples/studio.json" SAGAT_STUDIO_GREP=PERF SAGAT_STUDIO_REBUILD=0 STUDIO_REPORTER=list cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
```

O Chromium passou em 58 jornadas em 329,07 s. As três medições opcionais
passaram separadamente em 126,39 s. Nas [três rodadas](studio-9e1a74ed4.json)
em `9e1a74ed4`, abrir mil nós levou de 1.045 a 1.083 ms. Da edição ao
salvamento foram de 1.724 a 1.755 ms. O grafo com 9.991 nós abriu em
1.275 a 1.485 ms. A máquina estava compartilhada.

### Latência e reversão do despacho

Na revisão `c1d105c28`, passaram 90 testes de eficiência e 13 de avisos,
com um teste manual ignorado em cada alvo. Os dois ensaios manuais de
latência usaram duas instâncias no mesmo processo, com PostgreSQL e NATS
descartáveis, 120 execuções por configuração e 240 etapas posteriores.
A entrada de 30 execuções por segundo foi escolhida para exercitar o teste
a três chegadas por segundo. O teto sustentado continua desconhecido.

| Avisos | Recebidos na outra instância | Primeira etapa, mediana / percentil 99 | Demais etapas, mediana / percentil 99 |
|---|---:|---:|---:|
| [Desligados](wake-off-2026-12-27.json) | 0 | 277,759 / 919,531 ms | 300,406 / 923,529 ms |
| [Ligados](wake-on-2026-12-27.json) | 120 | 9,832 / 15,606 ms | 10,772 / 35,168 ms |

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_hot_path_wake --test integration_claim_transition_efficiency --no-fail-fast
samples=$(mktemp -d)
for wake in false true
do
  SAGAT_TEST_AS_RUNTIME_ROLE=1 SAGAT_WAKE="$wake" SAGAT_PERF_WAKE_MAX_RATE=30 SAGAT_PERF_WAKE_SECONDS=40 SAGAT_PERF_WAKE_JSON="$samples/$wake.json" cargo test --offline --locked -p sagat-tests --test integration_hot_path_wake -- --ignored --exact latency::measure_wake_latency || exit 1
done
```

Ambos os arquivos indicam `short_window=true`. Para aceitar 052-006 ainda
faltam o teto medido, a janela de 600 segundos e as repetições no executor
padrão isolado. A calibração de 052-007 depende do piloto manual em
`develop`. A comparação de 051 precisa da máquina dedicada.

Em `d5797fb5f`, o controle sem segunda publicação falhou na comparação
das versões. Com a segunda revisão publicada, a instância com os três
ajustes ligados saiu após a primeira atividade. A instância com os valores
padrão concluiu a execução antiga com `act.b` e a nova com `act.changed`.
As duas mantiveram suas versões, sem repetir as atividades. Passaram
14 testes, com a medição manual ignorada. A [restauração conjunta](#recuperação-conjunta-em-contêineres)
cobre o retorno em cópia isolada. O ensaio não autoriza rebaixar um
banco em uso ou publicar uma versão.

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --offline --locked -p sagat-tests --test integration_hot_path_wake
cargo clippy --offline --locked -p sagat-tests --test integration_hot_path_wake -- -D warnings
cargo clippy --offline --locked -p sagat-tests --test contract_iceberg_writes -- -D warnings
cargo fmt --check
python3 scripts/check-architecture.py
python3 scripts/check-docs.py --strict
```

Na última revisão de código, a formatação passou, a arquitetura passou
nos 25 pacotes e a documentação somou 505 páginas, zero erros e 45 notas.
Os dois alvos passaram no Clippy. A dependência local `rskafka` emitiu
14 avisos. Os arquivos de amostras conferem com as medianas e os percentis
recalculados a partir dos 720 intervalos.
