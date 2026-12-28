# Primeiro ciclo da versão 0.3

[Programa](../../plan.md) · [Fila de entregas](../../todo.md) · [Comparação](README.md)

## Edição de agendas

O teste de uma alteração de um para dois minutos reproduziu o envio de um objeto vazio.
A correção incorporada até `5e021760a` passou a enviar `keepInput` com a revisão aberta.
O candidato de integração inclui a edição, o relógio de decisões do PostgreSQL, os seis clientes,
a saga compartilhada e a leitura da revisão escrita sob trava. Os ensaios de desempenho
posteriores daquele ramo ficaram separados.

A revisão independente identificou que a camada de persistência aceitava uma referência
de outra agenda ao preservar a entrada. O teste falhou na árvore integrada antes de
`06877b9ed`. A verificação sob trava agora rejeita tanto essa troca quanto a remoção da
referência. A revisão também mostrou que a indicação de existência da entrada era insuficiente
para provar a retenção. A partir de `3f3d858c4`, a suíte dos SDKs compara o JSON efetivamente
armazenado nas três revisões com os valores esperados na base descartável. A saída da
comparação só contém booleanos.

O teste adicional de isolamento chegou primeiro à validação de chave de idempotência
e recebeu 400. Com a chave presente, a tentativa de outra organização retornou 404 e
a agenda permaneceu inalterada. O ajuste de três respostas simuladas do Studio acrescentou
o campo obrigatório `hasInput`. A leitura comum não devolve conteúdo nem resumo criptográfico.

## Como reproduzir

Usar um diretório de compilação privado em `CARGO_TARGET_DIR` e outro em
`SAGAT_RUST_SDK_TARGET_DIR`. Preparar as ferramentas conforme [os SDKs](../../../sdks/AGENTS.md)
e [o Studio](../../../frontend/AGENTS.md). Os testes criam suas próprias bases.
A verificação de agendas no navegador usa Chromium sem o executor de scripts.

```sh
export SAGAT_TEST_AS_RUNTIME_ROLE=1 RUST_TEST_THREADS=2
cargo test --locked -p sagat-tests --test integration_schedules_bulk_operations --test fault_schedules_bulk_operations --test contract_schedules_bulk_operations --no-fail-fast -- keep_input 'changes::' 'rest::a_schedule_is_invisible' 'actions::successive_triggers' 'audit_rollback::a_schedule_updated' 'rest::every_schedule_operation'
cargo test --locked -p sagat-tests --test sdk_conformance
SAGAT_SDK_SCENARIO=schedules-keep-input,schedules-crud,schedules-operate,schedules-overlap cargo test --locked -p sagat-tests --test sdk_conformance -- --ignored --nocapture
cargo test --locked -p sagat-tests --test e2e_sdk_multilanguage -- --ignored six_languages_share_one_saga
SAGAT_STUDIO_NO_SANDBOX=1 SAGAT_STUDIO_GREP=SCHEDULES STUDIO_REPORTER=list cargo test --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
```

| Verificação local | Resultado |
|---|---|
| Agenda após a correção da persistência | 19 testes de integração, dois de falha e um de contrato passaram. A seleção inclui execução automática e manual, concorrência e reversão da auditoria. |
| Conformidade | 19 testes comuns passaram. O cenário separado executou quatro conjuntos em seis linguagens. Todas as 24 saídas coincidiram com as referências. |
| Saga com uma execução compartilhada | Python iniciou, C# sinalizou, Go e Java executaram atividades, TypeScript consultou o histórico e Rust compensou. |
| Pacotes dos SDKs | TypeScript passou em 198 testes, Python em 427, C# em 564, Java em 315 e Rust em 183. Em Go, 11 pacotes com testes passaram com detector de corridas. |
| Studio | As verificações de tipos, contrato, lint e compilação passaram. Passaram 11 testes de ferramentas, 1.631 testes da aplicação e as cinco jornadas de agendas no Chromium. |

## Isolamento e retomada

```sh
cargo test --locked -p sagat-tests --test contract_rest_security_multitenancy --test contract_payload_classification --test fault_scalability_ha --test integration_hot_path_wake --no-fail-fast
cargo test --locked -p sagat-tests --test fault_workflow_primitives 'switch::'
cargo test --locked -p sagat-infra-connectors --lib nats
cargo test --locked -p sagat-tests --test contract_scalability_ha --test e2e_durable_execution --no-fail-fast -- 'nats_chart::' 'engine::without_nats' 'engine::the_engine_preserves_a_dead_workers_step'
```

Passaram 21 testes de acesso pela API, 18 de classificação de dados, cinco de falha com réplicas,
14 de notificação de trabalho e três de recuperação de decisões. A medição opcional de latência ficou
fora dessa seleção. A proteção de endereços do NATS passou nos nove testes do conector.

Também passaram as duas verificações do chart NATS e as duas verificações do motor
para interrupção de worker e falta do broker. A instalação de produção segue os
[princípios vigentes](../../../docs/architecture/principles.md).

O `npm audit --audit-level=moderate` no diretório `frontend` identificou dois avisos.
A instalação limpa com [Vite 7.3.8](https://github.com/advisories/GHSA-p4f5-76q4-ffq7)
e [parse5 8.1.1](https://github.com/advisories/GHSA-wp8c-jm64-5g84)
ficou sem avisos nessa consulta. A atualização de parse5 também atualizou a dependência
transitiva entities para 9.0.0. O comando de auditoria cobre as dependências do npm.

## Atualização da versão 0.2.0 e recuperação

`python3 scripts/check-migration-order.py --base origin/develop` conferiu 117 migrações.
`python3 scripts/check-upgrade-boundary.py` confirmou o limite `20270221000000`.
`python3 scripts/check-released-scenarios.py` verificou 174 arquivos da versão anterior.
`python3 scripts/check-offered-minor.py` confirmou o protocolo 1.6.
`python3 scripts/check-release-notes.py` conferiu as chaves de ativação.

O esquema anterior e o candidato foram exercitados com os sete perfis abaixo.
A primeira execução preparou a cópia local do código anterior e as seis seguintes
reutilizaram essa cópia com `--prepared-run`. Para repetir sem o cache, usar
`python3 scripts/test-release-upgrade-profile.py --scenario NOME` para cada linha.

| Perfil | Código anterior e atual |
|---|---|
| `cron-trigger-upgrade` | Passou |
| `active-data` | Passou |
| `inflight-worker` | Passou |
| `applied-lookup` | Passou |
| `applied-output-quota` | Passou |
| `scoped-event-cutover` | Passou |
| `redis-callback-cutover` | Passou |

## Restauração e limites da verificação

O [relatório do ensaio local](recovery-2026-12-27.md) cobre PostgreSQL 18.7 em
uma máquina. O banco foi restaurado ao ponto escolhido em 1,1 segundo, com 6.000
execuções e 25.996 eventos. As 6.000 projeções conferiram. As 1.500 execuções
posteriores ao ponto de restauração foram descartadas como previsto. O teste
verificou o manifesto, um segredo de teste e um objeto local.

Na promoção síncrona foram encontradas todas as 5.171 execuções confirmadas.
Na assíncrona foram encontradas as 2.890 confirmadas nesse ensaio. Cada promoção do
banco levou 0,2 segundo. A medição exclui transferência remota e retomada do serviço
pelos workers. Em replicação assíncrona a perda depende do atraso no momento da falha.

Reproduzir com `SAGAT_DR_REPORT=/caminho/privado/relatorio.md bash infra/dr/drill.sh`
em uma máquina com os binários do PostgreSQL. O ensaio cria clusters descartáveis.

O comando `bash scripts/verify.sh --base 91b94ffba --no-tests` passou em formatação,
Clippy, arquitetura e documentação. Os alvos de contrato `contract_developer_experience`,
`contract_rest_workflow_studio` e `contract_schedules_bulk_operations` passaram
respectivamente em oito, cinco e 11 testes. Para o aceite da versão falta executar
a bateria completa no commit de corte. Os ensaios aqui registrados são locais.

O comando `bash scripts/release-version.sh --release` recusou o corte. O SDK Rust e o
AsyncAPI declaram 0.3.0 e o workspace declara 0.2.0. O alinhamento pertence à branch
de release. Faltam inventários autorizados de cada destino, restauração remota, medição
de 043 no executor da integração contínua e a revisão de segurança do corte. Nenhum
desses resultados atesta paridade da 1.0.
