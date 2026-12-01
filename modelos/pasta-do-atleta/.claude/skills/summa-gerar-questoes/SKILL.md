---
name: summa-gerar-questoes
description: Gera questões inéditas de concurso no estilo e nível da banca e entrega como pacote Summa em entrada/. Use quando o atleta pedir questões novas, simulado inédito, mais questões de um assunto, ou quando o treinador detectar falta de questões num ponto fraco.
---

# Gerar questões inéditas para o Summa

## Antes de escrever
1. `summa spec <concurso>`: ids de disciplina e assunto, formato (me/ce, nº de alternativas), banca.
2. `summa taxonomia`: o nó canônico (`taxon`) de cada assunto.
3. Se houver `saida/desempenho-*.json`, leia `como_ler` primeiro (com poucas `numeros.medidas`, `valor_estudo` ainda é só o peso do edital). Mire nos assuntos de maior `valor_estudo`, nos `erros_recentes` (cada um traz `marcou`, `correta` e a `armadilha`) e nas `armadilhas` recorrentes: gere questões cujos distratores repitam o mesmo equívoco com roupa nova.
4. Estude o estilo da banca nas questões oficiais do banco (`summa prompt-estudo <id>` mostra uma questão) — verbos de comando, tamanho, tipo de distrator. **Não copie** questões de plataformas/cursinhos (direito autoral); questão oficial de prova pode ser usada como referência de estilo.

## Escrever (cada questão)
- Nível da banca ou acima; **nunca fácil**. Distratores plausíveis, cada um explorando um erro real.
- `distratores`: para **cada alternativa errada**, o equívoco que leva a marcá-la, num rótulo curto e reutilizável (ex.: `{"A": "Aplica juros simples onde o regime é composto", "D": "Esquece de converter a taxa anual para mensal"}`). Use o mesmo rótulo para o mesmo equívoco em questões diferentes: é assim que o Summa conta as armadilhas recorrentes do atleta. A correta nunca entra.
- `dificuldade`: `facil`, `media` ou `dificil` de verdade, comparando com as oficiais da banca no mesmo assunto (não marque tudo como `media`: o rating usa esse rótulo para pesar acerto em questão difícil).
- Resolva do zero, **sem olhar o gabarito que você pensou**; depois, numa segunda passagem independente, confira. Se divergir, corrija ou descarte.
- `comentario`: por que a certa é certa, por que o distrator mais tentador engana, e a base (artigo, regra, conta). 200–600 caracteres, em 2 ou 3 parágrafos curtos (linha em branco entre eles), nunca um bloco só. Escrito para iniciante: palavras simples e toda sigla com o significado entre parênteses ("RGPS (Regime Geral de Previdência Social)").
- Fórmulas e contas (enunciado, alternativas e comentário) na escrita LaTeX de `FORMATOS.md` (`\(…\)` na frase, `\[…\]` em destaque, frações com `\frac`): o Summa as desenha como num caderno. Nada de `a/b` ou `x^2` no texto.
- `origem: "ia"`, `banca` = banca imitada (é o estilo, não a autoria), sem `ano` de prova.
- Ids: `<concurso>-ia-<assunto>-<AAAAMMDD>-<nnn>`.

## Entregar
- Um arquivo por lote em `entrada/<concurso>-ia-<assunto>-<AAAAMMDD>.json`, formato de `FORMATOS.md` §1.
- Simulado inédito completo: inclua `provas` com a ordem e `duracao_min` da prova real; composição pelos `questoes` de cada disciplina da spec.
- Rode `summa validar <arquivo>` antes; depois confira em `entrada/importados/` (ou leia o `.erro.txt` em `com-erro/`).
