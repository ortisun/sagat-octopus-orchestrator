# Checklist de integração · Sagat Octopus

[Revisão, evidências e decisões propostas](plan.md) · 15/12/2026

Esta lista registra a campanha de implementação. Os números abaixo indicam a ordem local e não reservam identificadores oficiais. Antes de implementar, reconciliar o desenho e as tarefas da feature, escrever o contrato e observar o teste falhar pelo motivo esperado. Cada item termina com comando, resultado e commit anexados à tarefa oficial. Desdobrar uma tarefa por SDK, tipo de nó ou migração quando aplicável.

## Situação do candidato 93a55f58e · 27/12/2026 · 21 de 28 itens verificados localmente

Leia o [registro de execução](evidence.md) para conferir testes, commits e limites. Os itens assinalados têm evidência local no candidato. A pendência do item 2 impede estender o aceite dos itens 3 e 5 aos destinos. Os itens 27 e 28 registram os ensaios locais. A versão ainda depende de decisão do proprietário e da verificação no commit de corte.

| Itens | Resultado e condição que falta |
|---|---|
| 1–3 | Base conciliada com `origin/develop` em `07b7a9cc7`. Passaram os [ensaios de instalação, reaplicação e reversão](evidence.md#reaplicação-e-reversão-em-banco-descartável), a comparação das 117 migrações e os [sete perfis de atualização de 0.2.0](evidence.md#migrações-do-candidato). A [restauração local](recovery-2026-12-26.md) recuperou 6.000 execuções, um segredo e uma entrada em arquivo. Faltam os inventários dos bancos de destino e a evidência de recuperação remota. |
| 4–7 | Histórico, classificação, agendas, telemetria e revogação passaram com o [papel de execução](evidence.md#migrações-e-acesso-do-papel-de-execução). O [inventário da auditoria](evidence.md#inventário-da-auditoria-entre-tenants) registra a separação das trilhas. Passaram os 131 testes de isolamento, inclusive com o papel da aplicação. Os [seis pacotes e 13 checksums](evidence.md#pacotes-da-revisão-13531f59c), os testes de conectores e o chart passaram localmente. O proprietário decide o corte da versão e os integradores confirmam a adaptação dos leitores de hashes. |
| 8–12 | Os quatro exemplos dos SDKs preservam campos desconhecidos e ordem. Os seis SDKs recusam ciclos indiretos e isolam os documentos. O Studio cobre o registro do schema, as permissões e capacidades, os corpos e as operações de estado. Switch, aprovação, coleção, dois laços e continuação foram publicados pelo Chromium. [Evidência das tarefas 050-7, 050-8, 050-15 e 050-16](../../../docs/specs/050-studio-catch-up/design.md). |
| 13–18 | A seleção respeita a paginação, o namespace, a revogação e a origem autorizada. A cópia foi editada, testada, publicada e aplicada no nó. A nova sessão recuperou a versão escolhida. O descarte após recusa liberou o modelo e a consulta. As falhas cobrem resposta perdida, timeout, ausência de imagem, queda do runner e compilação recusada. [Resultados e três rodadas com mil nós](evidence.md#corpos-scripts-e-versões-no-studio). |
| 19–22 | A troca local de digest e os cenários operacionais passaram nos seis SDKs. Construção e classificação passaram nos seis SDKs atuais e nos cinco da versão 0.2.0. O cenário separado de edição passou nos seis atuais. Os três cenários de agendamento passaram nas seis linguagens com o relógio do PostgreSQL. Os seis clientes leem e trocam uma atividade local, reconectam uma etapa e operam sobre a iteração escolhida. O teste confirmou uma única decisão auditada após perda da resposta. [Provas dos itens 19 e 20](evidence.md#operações-e-edição-de-etapas-nos-seis-sdks). Restam a execução avulsa e o replay determinístico. Sem escrita remota de definições nem ativação de protocolo. |
| 23–26 | A nova tentativa alcançou a 17ª execução com 16 bloqueadas. As [medições](evidence.md#sondagens-por-concessão) incluem 3.000 e 5.400 transições. Os [avisos após o commit](evidence.md#avisos-após-o-commit-e-recuperação-por-consulta) passaram entre instâncias. As [duas janelas de 40 segundos](evidence.md#latência-e-reversão-do-despacho) verificam a medição dos percentis. Faltam teto sustentado, distribuição por tenant, calibração e repetições controladas. As três otimizações continuam desligadas por padrão. |
| 27–28 | Passaram a [jornada de dois pedidos](evidence.md#dois-pedidos-e-reconciliação-pelo-python), os [clientes das duas gerações](evidence.md#clientes-e-studio), a [restauração conjunta](evidence.md#recuperação-conjunta-em-contêineres) e a [reversão com versões fixadas](evidence.md#latência-e-reversão-do-despacho). A [suíte completa](evidence.md#suíte-completa-e-correções) teve seis falhas. Os quatro alvos passaram depois das correções. Não houve uma rodada integral verde no commit final. |

## Etapa 1 · base comum e segurança

- [x] **1. Consolidar a base.** Conferir `git worktree list`, branches e diferenças desde `66d051725`. Conciliar a decisão de 12/12 e os caminhos de `feature/project-revamp` antes de mover documentos. Registrar o commit candidato e a origem de cada correção. Preservar mudanças locais de 016, 022 e 041. Verificar a lista com `git status --short --branch` em cada área envolvida.
- [ ] **2. Impedir migrações duplicadas.** Depois de 1, criar teste do verificador em `scripts/tests` com os três pares do plano, uma versão antiga e um par incompleto. Provar que o verificador falha com cada conflito e passa no conjunto saneado. Conferir a sequência efetivamente aplicada nos bancos de destino.
- [x] **3. Ensaiar migrações.** Depois de 2, revisar separadamente as faixas de 016, 022, 041, 045, entrega e auditoria em `crates/infra-postgres/migrations`. Validar instalação vazia, atualização de 0.2.x com execuções abertas, reaplicação e recuperação por restauração. Executar `integration_platform_foundation` e os testes de upgrade de `integration_workflow_primitives`.

**Ponto de controle** — nenhuma colisão na combinação proposta, nenhuma alteração de checksum já distribuído e plano de restauração ensaiado.

- [x] **4. Proteger a leitura do histórico.** Depois de 1, revisar #292 e a lacuna G665 contra a base atual. Rodar `contract_payload_classification` e `integration_payload_classification` com acesso permitido e negado, além da compatibilidade com o binário anterior. Confirmar a política em histórico, agendas, exportação e SDKs.
- [x] **5. Uniformizar a auditoria por tenant.** Depois de 3, revisar #304, inventariar os usos de `CrossTenantAccessDenied` e executar `integration_security_multitenancy`. Aceitar somente respostas e registros visíveis equivalentes para identificadores ausentes ou externos, com trilha interna autorizada.
- [x] **6. Provar a revogação.** Depois de 3, incorporar a correção revisada de G2500. Em `tests/integration/payload-classification/grants.rs`, controlar a ordem das sessões com locks em níveis de isolamento relevantes. A troca de função invalida o acesso ou a transação conflitante falha de forma segura. Repetir como `sagat_app`.
- [x] **7. Fechar a revisão operacional.** Depois de 1, conferir #311 e #312, executar auditoria de dependências nos artefatos distribuídos e os testes de política de conectores e do chart Helm. Registrar cada pendência e responsável. Conferir que os documentos descrevem o teto 1.6 e as capacidades desligadas.

**Ponto de controle** — revisar o candidato com as quatro correções em conjunto. Bloquear a publicação enquanto houver pendência crítica sem decisão registrada.

## Etapa 2 · ida e volta entre SDK e Studio

- [x] **8. Fixar os exemplos comuns.** Depois de 1, reutilizar `switch-builders`, `approval-builders`, `collection-builders` e `loop-builders` de `tests/contract/sdk-conformance`. Abrir e salvar sem edição deve preservar a semântica, inclusive campos desconhecidos. Conferir com o validador do servidor. Revisar manualmente qualquer diferença em arquivos canônicos.
- [x] **9. Validar a composição de sagas.** Depois de 8, acrescentar o caso tardio do plano e o controle positivo de uma atividade válida adicionada após a montagem. Exigir erro tipado para fim proibido nas seis linguagens. Preservar o momento de leitura do corpo definido na seção 7 de `sdks/SPEC.md`.
- [x] **10. Proteger os builders.** Depois de 8, testar em TypeScript composição circular, mutação da saída e identificadores inválidos. Definir no contrato a independência de cada documento retornado. Validar os mesmos casos nas outras linguagens e rejeitar ciclos sem recursão ilimitada.

**Ponto de controle** — rodar os testes próprios de cada SDK e a conformidade comum. O mesmo programa aceito gera representação canônica idêntica. Erros de domínio têm o mesmo código.

- [x] **11. Corrigir o grafo.** Depois de 8, em `model/registry.ts`, `edit.ts` e `references.ts`, representar destinos de casos e padrão. No exemplo original esperar zero órfãos. Renomear deve atualizar todas as referências e preservar a ordem. Excluir exige reparo ou bloqueio claro. Verificar desfazer, refazer e reabrir em Vitest.
- [x] **12. Cobrir os tipos do servidor.** Depois de 11, aplicar 050 sobre 007 em fatias por família de nós. Começar por switch e aprovação, depois corpos de coleção e laço, continuação e operações de estado. Comparar registro, schema, capacidades e permissões. Impedir criação de formas legadas recusadas e preservar documentos antigos.
- [x] **13. Corrigir a seleção de scripts.** Depois de 1, unificar paginação e invalidação entre `ScriptPicker` e `features/scripts/queries.ts`. Verificar o 201º script, uma versão pronta atrás de 50 builds falhos, atualização depois de publicar e troca de namespace. Distinguir ausência, página incompleta e permissão negada.
- [x] **14. Alinhar linguagens.** Depois de 1, alterar os testes de `languages.ts` e `CreateScriptDialog` conforme requisito 050-019. Testar criação nas cinco linguagens e execução com e sem o runner correspondente. Não confundir a disponibilidade do SDK Rust com suporte a scripts Rust.

**Ponto de controle** — rodar Vitest, `npm run check:api`, verificação de tipos e jornada de navegador. Abrir um workflow vindo de SDK e devolvê-lo sem perder referências.

## Etapa 3 · editar código no nó

- [x] **15. Fechar a corrida de revisão.** Depois de 1, em 005, escrever o contrato aditivo para teste e publicação. Com barreira entre leitura e POST, simular gravação por segundo autor e exigir conflito sem criar job indevido. Levar a revisão até a transação, guardar a revisão testada e validar compatibilidade. Rodar `contract_rest_inline_code_sandbox` e `integration_inline_code_sandbox`.
- [x] **16. Vincular o artefato à origem.** Depois de 13 e 15, definir como o editor resolve script e versão dentro do namespace. Testar dois scripts com o mesmo artefato, origem antiga desconhecida e ausência de acesso ao código. O runtime continua usando o digest imutável.
- [x] **17. Incorporar Monaco.** Depois de 11, 14 e 16, reutilizar o editor no inspetor. Testar edição de cópia, salvamento concorrente, troca de nó, navegação por teclado, descarte e restauração. Verificar que fechar o painel encerra consultas e descarta modelos. Comparar o carregamento e a interação do grafo com o relatório de Studio.
- [x] **18. Testar e aplicar ao nó.** Depois de 17, reaproveitar o runner, o painel de teste e o acompanhamento de build. Confirmar que somente uma versão pronta muda o vínculo. Simular timeout, falta de imagem, erro de compilação, falha ao salvar e perda da resposta. Rodar `fault_inline_code_sandbox`, `integration_inline_code_sandbox_containers` e a jornada do Studio.

**Ponto de controle** — demonstrar a edição enquanto uma execução antiga prossegue. Confirmar que o segredo de produção nunca é entregue ao teste e que apenas o nó escolhido muda.

## Etapa 4 · operações de SDK e recursos novos

- [x] **19. Cobrir operações existentes.** Depois de 9–10, usar os exemplos de `sdks/SPEC.md` para iniciar, consultar, sinalizar, atualizar com revisão, repetir uma etapa e cancelar. Repetir o mesmo pedido após perda de resposta. Validar permissão, versão desatualizada, ambiguidade entre iterações e reconciliação de efeito incerto em todos os SDKs.
- [x] **20. Editar definições por código.** Depois de 11–12 e da decisão de escopo, propor leitura e edição tipada do documento local. Provar que trocar uma etapa preserva as demais e gera a mesma diferença no Studio. Só acrescentar escrita remota com contrato aprovado, proteção de revisão, auditoria e testes de tenant. Manter aprovação e publicação no canal atual.
- [ ] **21. Executar uma etapa avulsa.** Depois de 3 e 19, se aprovada a fatia 022, revisar o trabalho existente de limites e implementar US05. Testar deduplicação, quotas, cancelamento e leitura classificada. Separar o modo de rascunho da execução real e demonstrar que dados simulados não entram em produção.
- [ ] **22. Completar observabilidade e replay por versão.** Em trilhas separadas, concluir 041 antes de negociar 1.7, conciliar 045 e 054 e planejar 044 após as dependências de protocolo. Por linguagem, testar histórico antigo, reinício, comando divergente e ausência de efeito duplicado na reexecução do orquestrador. Não habilitar um SDK que não tenha evidência de determinismo.

## Etapa 5 · desempenho em paralelo

- [ ] **23. Medir a referência.** Depois de 1 e antes das mudanças no motor, executar o cenário de transições de 038 e separar custo de script, despacho e conclusão. Guardar commit, configuração, carga da máquina, taxa de chegada, resultados brutos e distribuição por tenant.
- [ ] **24. Distribuir o trabalho.** Depois de 23, experimentar separadamente limite de sondagens e rotação entre processos, em 052. Executar `integration_claim_transition_efficiency`, inclusive `work_budget` e `window_order`. Verificar ausência de inanição sob contenção e os limites de 052-005.
- [ ] **25. Acordar após o commit.** Depois de 23, primeiro no processo, depois entre processos. Provar com barreiras o commit entre a busca e a espera, rollback sem aviso, aviso duplicado, broker parado e sessão revogada. Verificar 052-006 e repetir com o mecanismo desligado.
- [ ] **26. Calibrar e comparar.** Depois de 24–25, cumprir 052-007 e 052-008 e rodar a campanha 051 no candidato integrado. Publicar internamente inclusive perdas e limites de comparação. Manter desligadas as mudanças sem ganho comprovado.

## Aceite conjunto e reversão

- [x] **27. Ensaiar a entrega integrada.** Reunir os itens autorizados em uma árvore candidata. Rodar a demonstração do plano, a suíte completa, a compatibilidade com o cliente anterior e restauração do banco em ambiente descartável. Cobrir corrida de sinal e timeout, entrega perdida, compensação falha, reinício e mudança de versão. Exigir métricas de baixa cardinalidade, rastros OpenTelemetry, erros tipados e auditoria sem conteúdo sensível.
- [x] **28. Ensaiar a reversão.** Desligar otimizações e novas superfícies por configuração, preservar versões fixadas e concluir execuções antigas. Para migrações com dados novos, comprovar recuperação em cópia isolada antes de considerar downgrade. Entregar evidências ao proprietário para decisão de versão.

### Comandos de referência para a implementação

Executar somente os alvos afetados durante o trabalho. Para Rust, conferir disco com `df -h`, usar um `CARGO_TARGET_DIR` privado fora do repositório e limitar a duas compilações pesadas. Os exemplos assumem essa preparação. Salvar o benchmark em arquivo novo.

```sh
python3 scripts/check-architecture.py && python3 scripts/check-docs.py --strict
cargo test -p sagat-tests --locked --test integration_claim_transition_efficiency
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test -p sagat-tests --locked --test integration_payload_classification
SAGAT_SDK_SCENARIO=switch-builders cargo test -p sagat-tests --test sdk_conformance --locked -- --ignored --nocapture
(cd frontend && npm run typecheck && npm run check:api && npm test)
bash sdks/typescript/conformance/prepare.sh
cargo test -p sagat-tests --test e2e_workflow_studio --locked -- --ignored journeys
SAGAT_PERF_REPORT="$(mktemp)" SAGAT_PERF_SCENARIOS=step_transitions_per_second bash tests/performance/scalability-ha/run.sh
```

No candidato, repetir a conformidade sem o filtro de cenário, seguir `sdks/AGENTS.md`, `frontend/AGENTS.md`, `docs/test-strategy.md` e a lista completa de release no commit exato. A execução parcial está registrada nas [evidências](evidence.md).
