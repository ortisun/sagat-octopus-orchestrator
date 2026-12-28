# Fila de entregas da 1.0

[Programa e critérios de saída](plan.md) · [Casos, fontes e provas esperadas](reviews/2026-12-27-competitive-parity/matriz.html) · [Roteiro](../docs/project/roadmap.md)

## Primeiro ciclo de integração para 0.3

Executar os itens 1 e 2 antes de fechar o candidato. Em paralelo, preparar 3 e 4. Só iniciar 5 com o conjunto integrado. As caixas registram trabalho de integração. A evidência de paridade pertence ao commit que será distribuído.

1. [x] **Agendas, 018.** Integrar a correção de preservação de entrada e verificar as edições concorrentes no banco, nos seis SDKs e no navegador. O [relatório local](reviews/2026-12-27-competitive-parity/first-cycle.md) identifica o código incorporado e os testes. Repetir no candidato de release.
2. [ ] **Isolamento, 016 e 029.** Conferir as correções das solicitações 292, 304 e 312 na árvore candidata. Executar com cliente antigo, usuário sem acesso e dois tenants. Comparar a resposta e a auditoria para referências externas e ausentes. Conferir o bloqueio de exposição de dados e as restrições de destinos dos conectores. Rever os avisos de dependências e a [lista de segurança](../docs/project/roadmap.md).
3. [ ] **Migração e recuperação, 01.1.** Confrontar versão e checksum das migrações locais com o inventário autorizado de cada destino. Bloquear conflitos de versões aplicadas. Reconciliar as numerações de 022 e 041 antes de incluir esses ramos. Restaurar uma cópia isolada de cada perfil suportado e cronometrar a retomada. Uma simulação local não comprova recuperação remota.
4. [ ] **Versões e contrato.** Na branch de release, alinhar o workspace, `sdks/rust/Cargo.toml` e `contracts/events.asyncapi.yaml` à versão decidida para o corte. Executar os controles de versão, protocolo, migrações e notas abaixo. Medir o orçamento de 043 no executor da integração contínua. Revalidar chaves desligadas e compatibilidade 0.2.x.
5. [ ] **Candidato.** Executar a lista completa na árvore integrada, inclusive como `sagat_app`. Registrar cada falha pelo teste e pela causa. Reexecutar o conjunto após corrigir. Vincular os artefatos à revisão testada. Submeter a decisão de corte ao proprietário.

### Aceite da correção de agendas

1. Criar uma agenda com entrada não vazia em ambiente descartável. Alterar apenas o intervalo de um para dois minutos pelo Studio. Conferir que a requisição inclui `action.keepInput` igual a `true` e a revisão aberta em `expectedRevision`, sem `action.input`. Verificar o valor recebido pelo próximo worker sem enviá-lo ao editor.
2. Resolver o conflito no [guia](../docs/runbooks/schedules.md) mantendo a leitura comum limitada a `action.hasInput`. Ela não deve retornar a entrada nem seu resumo criptográfico. Documentar a atualização da API antes do Studio. Se uma API antiga recusar a preservação, impedir nova tentativa com objeto vazio.
3. Manter no [teste Go](../sdks/go/client/operations_test.go) a verificação de ausência do resumo e os dois testes de preservação da outra branch. Conferir que criar com `keepInput` é inválido e que a serialização de uma edição mantém a escolha explícita.
4. Limpar a entrada deliberadamente com `{}`. Recusar revisão obsoleta, preservação com destino incompatível e requisição que pede para preservar e substituir ao mesmo tempo. Uma recusa deve manter a revisão anterior intacta.

Na branch que contém a correção de agendas, com as seis ferramentas de SDK instaladas, executar da raiz do repositório.

```sh
SAGAT_TEST_AS_RUNTIME_ROLE=1 cargo test --locked -p sagat-tests --test integration_schedules_bulk_operations
SAGAT_SDK_SCENARIO=schedules-keep-input cargo test --locked -p sagat-tests --test sdk_conformance -- --ignored --nocapture
```

Conferir a preparação em cada integração. Usar diretório de compilação privado para a verificação completa do candidato.

```sh
python3 scripts/check-migration-order.py --base origin/develop
python3 scripts/check-upgrade-boundary.py
python3 scripts/check-offered-minor.py
python3 scripts/check-release-notes.py
bash scripts/release-version.sh --release
bash scripts/verify.sh --all --runtime-role
```

## Pacotes por frente

O primeiro número identifica a frente. O segundo ordena as entregas dentro dela. As versões indicam quando iniciar o trabalho correspondente no [programa](plan.md). Uma entrega que atravessa versões permanece aberta até a última prova. Consultar cada código na matriz para obter o comportamento específico e a fonte. Os números de três dígitos remetem ao [índice de especificações](../docs/specs/README.md).

### 00 · Regressão contínua

Responsabilidade de qualidade com cada equipe. Executar desde 0.3, repetir a cada contrato afetado e no candidato final em instalação própria.

- **00.1** Recuperar etapas, filhos, esperas, compensações e tentativas após interrupção. Conferir identificação e deduplicação. · `T03 T09 T10 T11 T12 T20 D02 D05 D06 D07 D11 D51`
- **00.2** Repetir comandos e leituras concorrentes com suspensão e cancelamento. Conferir histórico, resultado e retomada. · `T17 T18 T19 T21 D43 D44`
- **00.3** Editar agendas, pausar, sobrepor disparos e recuperar atrasos. Reentregar webhook e mensagens dos brokers. · `T25 T26 T27 W16 W17 W18 D37`
- **00.4** Publicar e reverter fluxos visuais pela interface e linha de comando. Conferir versões, SDKs, portabilidade e objetos grandes. · `T48 W07 W09 W10 W49 W50 W52 D03 D13 D20 D52`
- **00.5** Revalidar namespaces, certificados, isolamento e integridade da exportação de auditoria. · `T55 T56 W60 D61 D62`
- **00.6** Interromper executores locais e remotos. Observar filas, métricas e alertas em PostgreSQL real e na instalação de referência. · `T52 W63 D27 D41 D42 D54 D57 D58 D65`

### 01 · Recuperação e operação contínua

Operações e banco de dados. Início em 0.3 com 048 e 053. Sustenta 06, 10, 14 e 15.

- **01.1** Restaurar dados, arquivo, chaves e configuração com trabalho pendente. Medir perda e tempo até a próxima conclusão. · `T67`
- **01.2** Perder um nó na região e retomar sem dois escritores. Exercitar o console operacional instalado pelo cliente. · `T64 W66 D70`
- **01.3** Atualizar servidor, aplicação e esquema sob carga. Reverter na janela suportada e concluir execuções antigas. · `T66 W70 D49`

### 02 · Identidade, permissões e auditoria

Segurança e API. Isolamento desde 0.3, federação em 0.9. Usar 013, 015, 029, 040 e 050.

- **02.1** Isolar aplicações, organizações e espaços. Propagar identidade e verificar auditoria de operações administrativas. · `T61 W56 D26`
- **02.2** Emitir, limitar, rotacionar e revogar chaves de serviço. Testar expiração e OIDC. · `T57 W59 D59`
- **02.3** Provisionar e remover acesso por SAML e SCIM com sessões já abertas. · `T58 T59 W58`
- **02.4** Aplicar papéis, grupos e permissões por item na API e no SDK web. Recusar acesso após revogação. · `T60 W57 D60 D63`

### 03 · Eventos de execução e prazos

Motor e protocolo. Início em 0.4 com 045 e 054. Desbloqueia replay, aprovações e chamadas remotas.

- **03.1** Entregar sinal antes da espera, mensagem por tópico e evento legível depois de reiniciar. Arbitrar a corrida com o prazo sob trava. · `T15 D34 D35`
- **03.2** Distinguir prazos de atividade, progresso, falhas recuperáveis e conclusão assíncrona. Recusar token vencido e resultado de tentativa anterior. · `T04 T05 T06 T07`
- **03.3** Cobrir término forçado, repetição do fluxo, prazos hierárquicos, cancelamento global e primeira conclusão de um conjunto. · `T22 T24 T75 D24 D33`
- **03.4** Reaplicar eventos e derivar execução de um ponto do histórico. Preservar a origem. Manter aberta a diferença de retrocesso no mesmo identificador até validar equivalência com o proprietário. · `T23 D45 D46`

### 04 · Logs e observabilidade

Observabilidade e Studio. Começar com 041 em 0.4 e aplicar o isolamento de 02.1.

- **04.1** Capturar o último lote dos seis SDKs. Acompanhar logs por execução e serviço, excluir e negar leitura cruzada. · `T54 W68`
- **04.2** Correlacionar traces, métricas e logs, interromper o coletor e disparar alerta sem expor conteúdo sensível. · `T53 W67 W69 D56`
- **04.3** Investigar uma falha no Studio e exportar o histórico autorizado com paginação consistente. · `T47 T49`

### 05 · Filas, controle de carga e escala

Motor e infraestrutura. Iniciar limites em 0.4 com 022. Usar 019, 036 e 052 depois de medir com 04.

- **05.1** Manter concorrência e taxa por chave, fila, worker e partição sob disputa. Deduplicar admissões simultâneas. · `T31 W13 D28 D29 D30 D32`
- **05.2** Rotear por nome e grupo. Medir justiça ponderada e atraso sob prioridades, reconfiguração e agrupamento por inatividade. · `T28 T29 T30 W14 W64 D31 D78 D79`
- **05.3** Comparar despacho imediato com a fila normal. Perder executor dedicado ou remoto e recuperar sem acesso direto do agente ao banco. · `T32 W15 W72`
- **05.4** Escalar por fila e versão com e sem Kubernetes. Reverter redução excessiva e repetir em implantação sem servidor dedicado. · `T33 T34 W65 D50 D55`

### 06 · Pesquisa, retenção e armazenamento

Persistência. Começar com 020 e 049 em 0.5. Arquivamento depende de 01.1 e criptografia de 015 e 031.

- **06.1** Atualizar atributos tipados, manter metadados privados fora do índice, filtrar, contar e repetir lote interrompido. · `T43 T44 T45 T46`
- **06.2** Arquivar, consultar e reimportar histórico. Aplicar limites por idade e quantidade. Suspender expurgo se a restauração falhar. · `T50 T51 D22 D23`
- **06.3** Rotacionar chaves com dados antigos e validar serializadores e armazenamento externo nos SDKs. · `T62 T73 D14 D21`
- **06.4** Distribuir o banco de sistema e testar falha de uma partição sem perder a fronteira transacional. · `D25`

### 07 · Código, versões e testes

SDKs e ferramentas. Começar com 044 em 0.6. Integrar 019, 028 e 039 após 03. Usar 05.2 para distribuir versões.

- **07.1** Executar funções e fluxos como código fora do plano de controle. Repetir com concorrência determinística, configuração de instância e validação da entrada. · `T01 W08 D01 D08 D09 D12`
- **07.2** Registrar efeitos locais, mudanças de valor e escopos de cancelamento. Interromper a limpeza e conferir o replay. · `T08 T13 T74`
- **07.3** Aplicar alterações compatíveis, fixar a versão, distribuir por percentual e reverter. Impedir migração incompatível de execuções antigas. · `T14 T35 T36 T37 D47 D48`
- **07.4** Rodar a mesma suíte nos seis SDKs com interceptadores, teste isolado, histórico real em integração contínua e relógio virtual. · `T38 T39 T40 T41 T42 D64`

### 08 · Etapas, scripts e dependências

Execução isolada e Studio. Começar com 046 em 0.8. Aplicar 022 e 023 com limites de 05.1.

- **08.1** Editar, testar, publicar e invocar scripts e atividades avulsas. Verificar worker ausente e quotas por linguagem. · `T71 W01 W02 W03`
- **08.2** Fixar dependências, compartilhar pacotes e invalidar cache ao mudar entrada, versão ou identidade. · `W06 W12 W71`
- **08.3** Interromper laço ou fluxo sob condição. Diferenciar compensação de tratamento geral e falhar durante o próprio tratamento. · `W73 W74`

### 09 · Dados, recursos e conectores

Integrações e dados. Começar em 0.8 com 021 e 08.1. Expandir com 024, 035, 037-04, 042 e 047.

- **09.1** Versionar variáveis e recursos tipados, restaurar uma versão e renovar OAuth. Indisponibilizar o cofre sem revelar segredos. · `W26 W27 W28 W29 W30 W31`
- **09.2** Executar consultas SQL, REST e GraphQL com dados tipados. Importar OpenAPI e revogar acesso à rota. · `W04 W05 W20`
- **09.3** Recuperar ingestão de e-mail, alterações de banco, mensageria e eventos de nuvem. Validar individualmente cada origem listada. · `W19 W21 W22 W23`
- **09.4** Repetir pré-processamento, retomar cursor e redistribuir partições sob duplicação, preservando ordem por chave. · `W24 W25 D38 D39`
- **09.5** Rastrear tabelas, objetos e volumes até a execução produtora. Recuperar pipeline interrompido durante gravação. · `W32 W33 W34 W35`

### 10 · Objetos, streams e integração transacional

Persistência e SDKs. Especificar em paralelo com 03. Depende das decisões sobre Embedded e dos limites de recuperação de 01.

- **10.1** Executar a aplicação embutida. Abortar e repetir escrita, checkpoint e admissão SQL na mesma transação PostgreSQL. · `D15 D16 D77`
- **10.2** Reproduzir a prova transacional por adaptador JavaScript e JVM, inclusive perda de conexão durante o commit. · `D17 D18`
- **10.3** Recuperar estado por objeto e retomar leitura de stream pelo cursor confirmado, inclusive após desconexão. · `D10 D36`

### 11 · Formulários, aprovações e apps

Studio e produto. Começar com 026 em 0.8 após 03.1 e 08.1. Aplicações de 027 usam 02.4 e 10.3.

- **11.1** Gerar formulário e aguardar múltiplos aprovadores. Testar decisão duplicada, expirada e após revogação. · `W11 W38 D68`
- **11.2** Publicar apps visuais e em código. Restringir convidados, revogar link e retomar transmissão de resultados e logs. · `W36 W37 W39 W40`

### 12 · Colaboração e desenvolvimento local

Ferramentas e Studio. Começar com 050 em 0.8. Integrar 011 e 028 com as versões de 07.

- **12.1** Preservar rascunhos concorrentes e trechos de código em edição bidirecional. Detectar conflito com Git indisponível e reconciliar sem perder revisões. · `W48 W51`
- **12.2** Bifurcar e promover entre ambientes, mesclar, etiquetar, excluir e restaurar com autoria preservada. · `W54 W55 W61 W62`
- **12.3** Testar a extensão do editor e as instruções locais para agentes em um projeto novo sem credenciais embutidas. · `W53 D66`

### 13 · Agentes e ferramentas de IA

Automação e segurança. Especificação 025 após isolamento de 08, autorização de 02 e aprovações de 11.

- **13.1** Inspecionar por MCP e invocar modelos e ferramentas. Limitar escrita, publicação e implantação por escopo e aprovação. · `W41 W42 W43 D53 D67`
- **13.2** Revisar plano e diferenças no editor. Retomar sessão de agente, transmissão e volume em ambiente isolado. · `W44 W45 W47 D69`
- **13.3** Comparar versões no mesmo conjunto de avaliação e identificar regressões por critério. · `W46`

### 14 · Serviços entre espaços e regiões

Redes e motor. Especificações 030 e 032 após 01.2, 02.4 e 03.2.

- **14.1** Autorizar chamadas tipadas e operações avulsas entre espaços dos dois lados. Reentregar callback sem duplicar efeito. · `T68 T69 T70 T72`
- **14.2** Interligar redes privadas e aplicações entre nuvens. Perder uma região e voltar sem dois escritores ativos. · `T63 T65 D40`

### 15 · Capacidades da nuvem em instalação própria

Plataforma e operações. Após 01, 02, 05 e 09.1. Documentar o procedimento equivalente de cada provedor no ambiente do cliente.

- **15.1** Administrar conta, instalar por um comando e rotacionar segredos de ambiente com trilha de auditoria. · `T76 D75 D76`
- **15.2** Provisionar PostgreSQL ou conectar banco do cliente. Verificar recuperação nos dois perfis e reversão de configuração inválida. · `D73 D74`
- **15.3** Escalar e recuperar a hospedagem. Reconciliar consumo de CPU e custo atribuído com a medição independente. · `D71 D72`
