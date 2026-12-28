# Sagat, Temporal, Windmill e DBOS

[Abrir a matriz interativa](matriz.html) · [Programa até a 1.0](../../plan.md) · [Fila de entregas](../../todo.md) · [Roteiro vigente](../../../docs/project/roadmap.md) · [Integração de dezembro](../2026-12-15-performance-studio-sdks/todo.md)

Em 27 de dezembro de 2026, **175 das 225 comparações apontam alguma lacuna**.
Uma capacidade comum aos três produtos pode aparecer três vezes. As 15 frentes abaixo
agrupam essas ocorrências para que a equipe implemente cada contrato compartilhado uma vez.
A contagem não mede o percentual de conclusão do produto.

Abra `matriz.html` no navegador. Filtre por produto, área, estado ou frente.
A busca aceita o identificador da linha, um termo ou o número da especificação.
**Exportar CSV** salva a seleção. A consulta funciona sem rede. As fontes externas
exigem conexão e os links de código dependem de manter a pasta no repositório.

| Referência | Disponível | Parcial | Desligado | Planejado | Sem equivalente localizado | Total |
|---|---:|---:|---:|---:|---:|---:|
| Temporal | 17 | 16 | 1 | 28 | 12 | 74 |
| Windmill | 11 | 21 | 0 | 32 | 10 | 74 |
| DBOS | 22 | 18 | 0 | 18 | 19 | 77 |
| **Total** | **50** | **55** | **1** | **78** | **41** | **225** |

A base é a branch `feature/050-integrated-authoring` em `caf2f5e51`.
Uma função disponível no candidato pode ainda não estar publicada. Uma proposta no
[índice de especificações](../../../docs/specs/README.md) pode estar fora da próxima versão.
Trabalho em outras branches conta como pendente até a integração e a prova no candidato.

O [primeiro ciclo de integração](first-cycle.md) reúne as provas de edição de agendas,
isolamento, atualização e recuperação e distingue os ensaios locais dos de destino.

## Ordem de entrega proposta

Minha recomendação é demonstrar primeiro que uma execução antiga sobrevive a uma troca de
versão, perda de processo, indisponibilidade do broker e restauração. Depois, repetir o mesmo
caso pelo SDK e pelo Studio com uma resposta de pagamento perdida. A decisão humana deve
ficar auditada e a recuperação não pode repetir a cobrança. Essa demonstração reúne as três
necessidades que motivam a comparação.

| Frente | Linhas | Entrega verificável e dependências |
|---|---:|---|
| [01 · Recuperação](matriz.html?frente=01) | 7 | Conferir as migrações aplicadas por destino. Restaurar banco, segredos e arquivo, medir perda e indisponibilidade e reverter a atualização com execuções abertas. Usar 048 e 053. |
| [02 · Identidade e auditoria](matriz.html?frente=02) | 13 | Complementar o registro por tenant com federação, chaves de serviço, revogação e permissões por recurso. Testar ausência e recurso externo em todas as operações. Ver 013, 029 e 050. |
| [03 · Execução e prazos](matriz.html?frente=03) | 15 | Entregar sinal antes da espera, timeout por fase, progresso e encerramento seguro. Reusar 045 e 054. Distinguir cancelamento de término forçado. |
| [04 · Observabilidade](matriz.html?frente=04) | 8 | Persistir o último lote de logs, ler, seguir e excluir sem expor valores. Validar os seis SDKs de 041 antes de oferecer o protocolo 1.7. |
| [05 · Filas e escala](matriz.html?frente=05) | 22 | Medir despacho com e sem otimização. Provar limites por chave, prioridade, justiça e recuperação após redução de capacidade. Reaproveitar 019, 022, 036 e 052. |
| [06 · Pesquisa e retenção](matriz.html?frente=06) | 13 | Indexar apenas campos autorizados. Limitar crescimento do diário. Ler o arquivo restaurado antes de permitir expurgo. Ver 020, 031 e 049. |
| [07 · Código e versões](matriz.html?frente=07) | 21 | Integrar 044 aos poucos. Reexecutar históricos antigos com o novo código e rejeitar divergência antes de qualquer efeito. Exercitar implantação gradual, retorno e relógio virtual com 019 e 028. |
| [08 · Scripts e etapas](matriz.html?frente=08) | 9 | Isolar teste de rascunho da execução avulsa com quotas e deduplicação. Fixar dependências por versão. Conferir 005, 022, 023 e 046. |
| [09 · Recursos e conectores](matriz.html?frente=09) | 21 | Começar por um recurso autenticado e uma rota HTTP. Testar renovação e revogação, controle de saída, duplicatas e fila de falhas. Ver 021, 024 e 047. |
| [10 · Objetos e transações](matriz.html?frente=10) | 7 | Especificar objetos duráveis, streams com cursor e admissão transacional. Provar ordem, retenção, isolamento e retomada após desconexão. Delimitar a transação da aplicação. |
| [11 · Formulários e apps](matriz.html?frente=11) | 7 | Uma aprovação só pode ser decidida uma vez por pessoa autorizada. Separar os contratos de formulários, acesso público e hospedagem de apps. Ver 026 e 027. |
| [12 · Colaboração](matriz.html?frente=12) | 8 | Dois autores editam sem sobrescrever a revisão alheia. Git, ramificação, promoção e restauração mantêm origem e revisão. Ver 011 e 028. |
| [13 · Agentes](matriz.html?frente=13) | 10 | Começar pela inspeção autorizada por MCP. Separar ferramentas de escrita, revisão humana, avaliações e ambientes isolados. Ver 025. |
| [14 · Entre espaços e regiões](matriz.html?frente=14) | 7 | Especificar autorização dos dois lados, recuperação de chamadas e troca de região sem dois escritores ativos. Ver 030 e 032. |
| [15 · Nuvem gerenciada](matriz.html?frente=15) | 7 | Reproduzir em instalação própria as operações de conta, hospedagem, banco, segredos, medição de uso e recuperação. Uma oferta comercial do Sagat depende de decisão separada. |

## Escolhas que afetam a implementação

- **Temporal.** O [versionamento de workflows](https://docs.temporal.io/develop/typescript/workflows/versioning)
  exige testar históricos contra código novo. O grafo versionado do Sagat já preserva a
  definição anterior. A execução de funções de orquestração com replay determinístico
  continua pendente. A publicação por linguagem depende da decisão sobre 044.
- **Windmill.** O [editor de scripts](https://www.windmill.dev/docs/script_editor),
  as [rotas HTTP](https://www.windmill.dev/docs/core_concepts/http_routing/)
  e a [sincronização Git](https://www.windmill.dev/docs/advanced/git_sync) compõem uma
  jornada única. Medir do primeiro script até uma rota protegida publicada e reversível.
  Um SDK da linguagem não comprova a existência do executor de scripts correspondente.
- **DBOS.** A [biblioteca embutida](https://docs.dbos.dev/architecture) usa o PostgreSQL
  sem exigir um servidor de orquestração separado. Proponho avaliar um adaptador de
  outbox na aplicação para a admissão transacional. Isso não dá atomicidade entre bancos
  independentes. O [modo Embedded](../../../docs/project/roadmap.md#execution-modes)
  está no escopo da 1.0. As propostas de arquitetura ainda precisam de aprovação.
- **Histórico e efeitos.** Os [princípios](../../../docs/architecture/principles.md)
  exigem diário preservado, versão fixada e reconciliação dos efeitos incertos. Para
  retroceder, iniciar nova execução vinculada à origem. Para mover de versão, exigir
  compatibilidade comprovada. Manter idempotência ou reconciliação na integração externa.

## Condições para recomendar estabilidade

O último lançamento localizado foi `v0.2.0`. Antes do próximo corte, integrar por pull
request, executar a bateria completa e o checklist de segurança no commit de lançamento,
conferir os inventários SQLx dos destinos e exercitar recuperação na topologia real.
As [provas de dezembro](../2026-12-15-performance-studio-sdks/evidence.md) separam o
ensaio local dos testes de destino. Os 21 itens ali marcados pertencem a outra lista.

Para 1.0, provar compatibilidade de API, erros e CLI, execução atravessando versões,
atualização gradual com reversão e retenção limitada. Para anunciar desempenho, medir
vazão sustentada, latência de cauda, erros, custo e distribuição por tenant em recursos
comparáveis. O plano 051 cobre Temporal e Windmill. Incluir DBOS exige explicitar o custo
do processo da aplicação e de seu PostgreSQL, com e sem serviços opcionais. Não há
resultado comparativo medido nesta pesquisa.

A aprovação de dezembro preservou os limites de versão e os protocolos.
O [plano 022](../../../docs/specs/022-flow-control-step-policies/plan.md) exclui
a execução avulsa do recorte atual. Antes de integrar outras frentes, conferir as
branches já existentes e os números de migração em disputa. Separar cada alteração
de produto em especificação, desenho e plano. Só o proprietário aprova nova
especificação, mudança de arquitetura, exceção de segurança ou corte de versão.

## Entrega desta revisão

O contrato `b559f7de8` deriva os códigos de auditoria e as variantes de uma única
tabela. O Studio em `caf2f5e51` acrescenta a [consulta e a exportação](../../../docs/runbooks/studio.md#investigate-a-change-in-the-audit-log).
A ação interna não aparece nas sugestões. As 128 ações são conferidas pelo teste
de contrato. A tela exige permissão e pede o namespace antes de seguir um recurso
com escopo. A API de auditoria não registra o namespace de origem.

| Verificação | Resultado observado |
|---|---|
| `cargo test --locked --offline -p sagat-domain --test audit` | 12 passaram. |
| `cargo test --locked --offline -p sagat-tests --test contract_rest_workflow_studio audit` | Um passou, quatro fora do filtro. |
| `cargo clippy --locked --offline -p sagat-domain -p sagat-tests --test audit --test contract_rest_workflow_studio -- -D warnings` e `cargo fmt --check` | Passaram. |
| `python3 scripts/check-architecture.py` e `python3 scripts/check-docs.py --strict` | 25 pacotes. 505 páginas, zero erros e 45 notas. |
| No frontend limpo, `npm ci --prefer-offline --no-audit`, `npm run typecheck`, `npm run lint`, `npm run check:api`, `npm test` e `npm run build` | Na primeira execução, um teste de scripts detectou a exceção síncrona do caminho. Após corrigir, passaram os 11 testes de ferramentas e os 1.625 testes do Studio em 114 arquivos. A build passou. |
| Chromium com respostas simuladas em 390 e 1.430 pixels | Consulta, endereço sem filtros, JSONL, escolha de namespace e fechamento por teclado passaram. O axe não indicou violações nas telas examinadas. |
| Jornada `83b327e6b` com Chromium, API real, PostgreSQL 18 descartável e papel de execução | Um cenário passou em 780 ms. O navegador criou um namespace, consultou `namespace.created` pelo identificador e conferiu as linhas do arquivo contra a página filtrada da API. O alvo Rust passou em 26,38 s com 27 testes fora do filtro. |

Para reproduzir a jornada com o banco descartável da suíte, execute os comandos
abaixo a partir da raiz. A verificação de tipos do pacote de jornadas requer o SDK
compilado. Ela falhou na cópia limpa sem o SDK e passou depois da preparação.
O modo sem sandbox exclui a execução de scripts. A rodada cobriu somente a auditoria.

```sh
bash sdks/typescript/conformance/prepare.sh
(cd frontend && npm run typecheck --workspace @sagat/e2e)
SAGAT_TEST_AS_RUNTIME_ROLE=1 SAGAT_STUDIO_NO_SANDBOX=1 SAGAT_STUDIO_GREP='tenant audit shows' STUDIO_REPORTER=list cargo test --offline --locked -p sagat-tests --test e2e_workflow_studio -- --ignored journeys --nocapture
```

## Cobertura da pesquisa

A pesquisa estática usou documentação pública de SDKs, edições comerciais, serviços
gerenciados e recursos experimentais. Os 169 endereços distintos das linhas responderam
com HTTP 200 na verificação. Isso confirma acessibilidade. A equivalência depende de
teste funcional. Não executamos os concorrentes. Preços, contratos privados, cada
conector individual do catálogo, diferenças menores por SDK e atalhos de interface não
foram inventariados individualmente. A lista pode crescer com novas versões.

Das 218 comparações iniciais, quatro tratavam características do Sagat como se fossem
funcionalidades do concorrente. Elas foram retiradas. A revisão acrescentou outras 11
comparações. O teste da matriz verifica 225 linhas, 175 com lacunas, 15 frentes sem
sobreposição, 55 lacunas em DBOS, busca, limpeza de filtros e CSV da seleção.
