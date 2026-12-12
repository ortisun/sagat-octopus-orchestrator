---
title: "Brief: the project is reorganised"
type: brief
area: project
date: 2026-12-11
summary: "The owner's request of 2026-12-11: remove configuration and gates nobody reads, set a standard for documents and specifications, compare again with Temporal and Windmill, turn repeated work into skills."
---

# Brief: the project is reorganised

## What the owner asked

> Quero fazer uma repaginação desse projeto. Percebi que gerou muito lixo de arquivos de config,
> e possivelmente muitos gates que fui aprovando sem analise. Também quero que tenham skills
> proprias de documentação e especificacao que sejam nivel profissional de projetos grandes e
> estruturados. Nas documentações e especificacoes quero que sejam claras, sem ai slop, nao tenha
> prefixos nos steps (T de Test, C de Critical e assim por diante). Quero também comparar
> novamente com o Temporal.io e WindMill tornando um competidor a altura. Quero que siga o gitflow
> e que analise e extraia skills interessantes de repetiçoes feitas.

And, while that work was under way:

> excluir egm do projeto

## What it means

1.  Remove configuration files and generated files that nobody reads.
2.  Look at every gate and keep only the ones that catch a defect.
3.  Give the project its own skills for writing documents and specifications, at the level of a
    large, structured project.
4.  Make the documents and specifications clear: no filler, and no letter standing for a word in
    the name of a step.
5.  Compare the platform again with Temporal and Windmill, and say what makes it a real competitor.
6.  Keep Gitflow.
7.  Find the work that sessions repeated, and turn it into skills.
8.  Remove the review plugin and everything that depends on it.

## What it led to

| Asked | Answer |
|---|---|
| 1, 8 | The process checkers, the pin of the plugin, the review reports and the folder pages the plugin generated were removed |
| 2 | A pull request now runs formatting, lints, the architecture rules, the document check and the tests of what it changes; the checks of document form and of approval records are gone. [The principles](../../architecture/principles.md#how-work-is-delivered) say what must pass |
| 3, 4 | [The specification standard](../../contributing/specification-standard.md) and [the documentation standard](../../contributing/documentation-standard.md), with their templates and the skills `/specification` and `/documentation` |
| 5 | [The comparison](../comparison.md) |
| 6 | Unchanged; the hook that guards `main` and `develop` now judges the branch a command acts on |
| 7 | The skills listed in [`AGENTS.md`](../../../AGENTS.md) |

The decisions are recorded as Owner decisions 2026-12-11-1 and 2026-12-11-2 in
[the owner decisions](../owner-decisions.md).
