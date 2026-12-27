# Programa de evolução do Sagat até a versão 1.0

[Primeiro ciclo e fila por frente](todo.md) · [Matriz interativa](reviews/2026-12-27-competitive-parity/matriz.html) · [Roteiro de versões](../docs/project/roadmap.md) · [Decisões do proprietário](../docs/project/owner-decisions.md)

A primeira entrega protege a entrada de uma agenda quando alguém altera apenas o horário. A prova final atravessa uma atualização com execuções abertas, restaura dados, retoma o trabalho e reconcilia um pagamento cuja resposta se perdeu. Durante a recuperação, o operador precisa descobrir o que aconteceu, intervir dentro das suas permissões e demonstrar por que a cobrança não se repetiu.

A [comparação de 27 de dezembro](reviews/2026-12-27-competitive-parity/README.md) contém **175 lacunas em 15 frentes** e **50 comparações para regressão**. A fila agrupa as 225 linhas em 56 pacotes. Cada linha tem uma entrega responsável. Um mesmo teste pode servir a mais de um produto quando comprovar todos os comportamentos correspondentes. Contar linhas mede a cobertura do inventário. O esforço varia de um ajuste de contrato a um ambiente de execução inteiro.

## Sequência e critérios de saída

Manter a cadência de seis semanas do [roteiro](../docs/project/roadmap.md#the-versions) e no máximo uma nova versão menor do protocolo por versão do produto. As janelas abaixo organizam o trabalho. O corte de cada versão depende da prova na revisão que será distribuída. Uma entrega opcional que perder a janela permanece na fila. A data da 1.0 depende das lacunas restantes.

| Janela | Responsável técnico e dependências | Resultado que permite avançar |
|---|---|---|
| 0.3 | Integração, segurança e operações. Começar pelos [cinco itens do primeiro ciclo](todo.md). | Atualizar de 0.2.x com parada e protocolo 1.6. Preservar a entrada da agenda, isolar tenants, recuperar trabalho após queda e validar as versões no corte. Manter os recursos previstos como desligados fora do contrato ativo. |
| 0.4 | Motor e SDKs. Frentes 03 e 04, depois 05.1. | Entregar sinais antecipados e primeira fase de prazos juntos. Fechar 041 com leitura e exclusão de logs nos seis SDKs em 1.7. Especificar o término forçado antes de implementá-lo. |
| 0.5 | Banco e protocolo. Frentes 01 e 06 após o ensaio de migração. | Particionar o diário na última atualização com parada. Validar esquema, pesquisa e revogação de lease nos seis hosts em 1.8. Testar instalação dos SDKs publicados. |
| 0.6 | Motor e desempenho. Frentes 01, 03, 05, 06 e 07. | Atualizar de 0.5 sem parada. Completar 045 em 1.9. Provar retenção e recuperação, medir o caminho crítico e publicar os ensaios de 051. Manter a prévia de 044 desligada. |
| 0.7 | SDKs e workers. Frentes 05 e 07 após o contrato de replay. | Executar Python e Go, avançar relógio virtual, rotear filas nomeadas e distribuir versões com prioridade. Distribuir as mudanças de protocolo por quantas versões forem necessárias. |
| 0.8 | Studio e integrações. Frentes 08, 09, 11 e 12. | Publicar um script com dependências, associar recurso, expor rota protegida e reverter a publicação. Exercitar captura de alterações e aprovação quando disponíveis. |
| 0.9 | Identidade, operações e SDKs. Frentes 01, 02 e 07. | Demonstrar federação, chaves e papéis personalizados, alta disponibilidade, atualização e reversão. Incluir C#, Java e Rust na prova de execução por código. |
| Outras versões 0.x | Plataforma, dados e automação. Fechar os pacotes restantes de 01 a 15 conforme as dependências da fila. | Provar Embedded e transações de 10, aplicativos e colaboração de 11 e 12, agentes de 13, chamadas e regiões de 14 e operações de nuvem em instalação própria de 15. Repetir 00 em cada contrato afetado. |
| 1.0 | Qualidade e responsável pelo corte, com a decisão final do proprietário. | Reconciliar todo o inventário com as versões de referência aceitas. Demonstrar cobertura funcional, compatibilidade, segurança, recuperação e limites operacionais no mesmo candidato. |

## Trabalho paralelo e pontos de controle

1. **Confiabilidade.** Operações prepara restauração e migração enquanto API e Studio corrigem a edição de agendas. Capturar o estado antes da falha. Interromper depois do commit e antes da notificação. Reentregar e conferir uma única transição, timer e saída persistida. Simular indisponibilidade do broker, atraso de worker e falha de compensação. Efeitos externos exigem idempotência ou reconciliação.
2. **Execução durável.** Validar [os três modos](../docs/project/roadmap.md#execution-modes) com a mesma semântica. Em Embedded testar biblioteca no processo e sidecar local, sem serviço central. Em Server substituir o worker remoto e recusar o resultado obsoleto. Em Automation impor cotas e negar o recurso revogado. Testar rollback de escrita e admissão na mesma transação. Separar as provas quando houver bancos independentes.
3. **Experiência do desenvolvedor.** Iniciar em Python, executar atividades Go e Java, sinalizar em C#, inspecionar em TypeScript e compensar em Rust. Repetir pelo Studio com uma aprovação expirada. Alternar código e editor sem perder blocos complexos. Publicar versões imutáveis com Git opcional e recuperar conflito após perda de webhook.
4. **Operação empresarial.** Conferir revogação, limites de retenção, recuperação de chaves e isolamento dos dados restaurados. Medir indisponibilidade, perda e tempo até drenar a fila. Confrontar com os limites publicados por perfil. Cada operação automatizada por um provedor precisa de procedimento reproduzível pelo operador em instalação própria.
5. **Desempenho e escala.** Fixar taxa de entrada, conexões, durabilidade e segurança. Medir vazão sustentada, espera por trava, CPU, memória, bytes por operação, fila e recuperação. A [meta de engenharia](../docs/project/roadmap.md#performance-target) é duplicar a vazão e reduzir em 50% os recursos por operação frente a cada concorrente. Falta estender 051 ao DBOS e definir a medição de economia. Avaliar desempenho e paridade funcional separadamente.
6. **Automação operacional.** Provar primeiro escala reativa pelo núcleo Rust com e sem Kubernetes. Validar métricas internas, externas e personalizadas, políticas pelos seis SDKs e controle no Studio. Só então comparar previsão com demanda real e reconciliar custos por tenant, fluxo e grupo de workers. Alertar por padrão. Controles automáticos exigem adesão explícita e escopo limitado. Preservar trabalho aceito, recuperação e reservas dos demais tenants.

## Preparação das especificações

Das 54 pastas do [índice](../docs/specs/README.md), 19 têm somente o desenho como documento principal. Em 14 o desenho indica `approved` e em cinco indica `building`. Antes de acrescentar comportamento, recuperar a especificação e o plano nos ramos existentes ou preparar os documentos que faltam. Conferir a aprovação do recorte e reutilizar o código já escrito. A equipe pode começar pelos ensaios sobre a versão existente.

| Preparar antes de | Desenhos | Primeiro critério a documentar |
|---|---|---|
| 0.3 | 038, 043 | Reproduzir custo da transição e orçamento de validação da entrada no ambiente de referência. |
| 0.4 | 041, 045, 054 | Definir as provas dos seis SDKs para logs e o teste conjunto de prazo e sinal antecipado. |
| 0.5 | 049, 053 | Escolher uma conversão compatível com o contrato de atualização antes de particionar o diário. |
| 0.6 | 044, 051, 052 | Separar prévia de oferta pública e aprovar as cargas equivalentes por concorrente antes de medir. |
| 0.8 | 042, 046, 047, 050 | Reproduzir publicação, credencial revogada, retomada de cursor e inspeção no Studio. |
| 0.9 | 013, 015, 040, 048 | Simular revogação de identidade, rotação de chaves, evento de segurança e troca de nó. |
| Expansão das coleções | 039 | Limitar coleções aninhadas sob carga e provar que a recuperação respeita o limite. |

Preservar os [pontos de decisão do roteiro](../docs/project/roadmap.md#where-the-reviewers-disagreed). Publicar 044 por linguagem, transferir responsabilidades entre 019 e 045 ou converter 049 com parada exige resolver os respectivos contratos. A prova de um protótipo não antecipa essa decisão.

## Como executar um pacote

Escolher o próximo caso desbloqueado e abrir sua linha na matriz. Consultar [especificação, desenho e plano](../docs/specs/README.md) e verificar branches e worktrees antes de iniciar. Para um pacote grande, separar cada contrato, linguagem ou conector em entregas testáveis. Fixar o contrato comum antes de paralelizar adaptadores. Serializar mudanças de esquema e verificar novamente a ordem das migrações na integração.

Registrar primeiro o comportamento esperado e o teste que falha. Na entrega incluir caminho de sucesso, falha e recuperação, acesso negado, telemetria sem conteúdo sensível, erro tipado e guia reproduzível. Usar travas ou barreiras nas corridas. Revisar com uma segunda pessoa ou agente alterações de fronteira transacional ou de confiança. Executar os testes afetados e repetir na árvore integrada. Seguir os [princípios](../docs/architecture/principles.md) e a [lista de segurança](../docs/project/roadmap.md#security-exit-checklist-of-every-release).

Há decisões que continuam abertas.

- A data da coleta identifica o inventário inicial. O proprietário define versões de comparação, datas para serviços contínuos, tratamento de mudanças posteriores e eventuais exceções. Desdobrar catálogos, idiomas e edições antes do aceite. Incluir edições gratuitas, abertas, Enterprise e Cloud. Manter todo item sem comprovação aberto.
- A direção de produto prevê PostgreSQL como único serviço obrigatório do núcleo. As propostas de arquitetura 0159, 0160 e 0161 ainda exigem aprovação. Continua valendo o requisito atual de broker em produção. Ensaiar os três modos sem broker e com NATS JetStream ou Redis Streams. Limitar notificações pendentes e preservar saídas externas. Exigir medição para recomendar transporte e ação do operador para ativá-lo.
- Uma linha na fila não aprova uma especificação. Implementar somente com estado `approved` ou `building`. Registrar divergências e decisões de escopo com o proprietário. A falta de inventário de destino ou de relatório de restauração impede atestar aquele ambiente.

## Conferência automática

Executar da raiz. O primeiro comando compara a matriz congelada com a fila. Ele falha se faltar um caso, se houver duplicidade ou se um caso mudar para a frente errada. O segundo exercita o próprio verificador. Alterações na matriz ou na fila selecionam os testes dos scripts na integração contínua.

```sh
python3 scripts/check-parity-program.py
python3 -m unittest discover -s scripts/tests -p 'test_parity_program.py'
```

No candidato, fornecer um arquivo JSON de resultados produzido fora da árvore versionada. Usar um objeto por caso dentro de uma lista. O identificador liga o resultado à fonte na matriz. A equipe responsável reúne as execuções por edição, linguagem e conector em um relatório por caso.

| Campo | Conteúdo obrigatório |
|---|---|
| `case`, `candidate` | Código da matriz e SHA completo do commit testado |
| `edition`, `reference`, `spec` | Edições abrangidas, versões ou datas observadas e especificações correspondentes |
| `self_hosted`, `result` | Booleano `true` e texto `pass` somente para prova aprovada em instalação própria |
| `command`, `recovery`, `report` | Comando reproduzível sem credenciais, cenário de falha e recuperação ou justificativa de inaplicabilidade, localização do artefato com os resultados |

```sh
python3 scripts/check-parity-program.py --candidate "$(git rev-parse HEAD)" --evidence "$SAGAT_PARITY_EVIDENCE"
```

O código de saída 1 indica registros ausentes. O código 2 indica dados inválidos ou inconsistentes. O código 0 confirma a estrutura da fila e, quando fornecido, do inventário de resultados. O verificador não executa os comandos registrados nem autentica relatórios. A revisão de qualidade confere os artefatos, as fontes e a abrangência de cada teste antes do corte.

## Compromisso da versão estável

Verificar que uma execução iniciada na 1.0 pode terminar em qualquer 1.x. Recusar replay divergente antes do efeito. Preservar o piso de versões de workers da 1.0. Alterar API REST, erros e linha de comando por adição, com pelo menos duas versões menores para descontinuação. Publicar limites e ensaiar reversão, restauração e retenção. Nenhum desenho, recurso desligado ou teste exclusivo em serviço hospedado fecha uma lacuna.
