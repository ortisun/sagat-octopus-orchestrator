# Resultado da integração de autoria

**Candidato de execução** `032ca6a48`, na branch `feature/050-integrated-authoring`, com base em `origin/develop` no commit `e8d500190`. [Plano](plan.md) · [Lista de aceite](todo.md) · [Medição inicial](baseline.md)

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
