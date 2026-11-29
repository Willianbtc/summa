# Visão e princípios do Summa (Constituição v1, 29/11/2026)

> Ordem de leitura: **esta Visão** → `ARQUITETURA.md` → `RANQUEADO.md` → `pesquisa/CIENCIA.md` → `ROTEIRO.md`.
> Esta Visão só muda com o "sim" do dono do projeto.

## 1. Objetivo
Ser o melhor programa do mundo para um estudante passar em concurso público **estudando por
questões** — oficiais, de professor ou geradas por IA — e buscar a **maior nota da história** da
prova, de preferência a nota máxima.

O estudante é tratado como um **atleta de elite**: ele só executa (resolve, revisa, simula). A
logística é da comissão técnica: o Summa (medida, previsão, agenda) e a IA do estudante
(técnico, professor, analista, fábrica de questões).

## 2. Para quem, nesta ordem
1. O dono do projeto e a família (Transpetro, INSS, Banco do Brasil, Caixa).
2. Qualquer estudante, de qualquer concurso do mundo e de qualquer área: o programa é
   universal e de código aberto — um presente para a humanidade.

## 3. Princípios que não se quebram
1. **Medir a verdade.** Todo número exibido tem modelo explicado, teste automatizado e
   incerteza honesta. Estimativa é chamada de estimativa. Previsão com poucos dados é
   marcada como provisória.
2. **Ranqueado justo.** O rating mede habilidade real, como no xadrez. Nenhuma mecânica de
   vício (série de promoção, bônus de sequência, MMR escondido, perda amortecida). Visual de
   liga, régua fixa. Detalhes em `RANQUEADO.md`.
3. **O concurso é dado.** Edital, pesos, pontuação da banca, mínimos e eliminatórias moram
   num JSON (spec). O código não conhece nenhum concurso pelo nome.
4. **Um conhecimento, muitos concursos.** A habilidade é medida por nó de uma taxonomia
   canônica: o que você aprende de crase no BB vale no INSS.
5. **A IA é do estudante.** O Summa não chama IA nem precisa de chave: prepara o prompt
   exato e lê de volta um bloco estruturado. Funciona com qualquer IA, a melhor do momento.
6. **Tudo local.** Banco SQLite na pasta do atleta, legível, com backup diário. Nada vai para
   a internet sem o estudante querer.
7. **Verdade no banco.** Origem honesta (`oficial`, `professor`, `ia`, `adaptada`), gabarito
   conferido, questão nunca apagada (anulada/desatualizada/suspensa), id nunca muda.
8. **Ciência antes de opinião.** Cada recurso de estudo cita a evidência em
   `pesquisa/CIENCIA.md`; o que não tem evidência é experimento, e é chamado assim.
9. **Fácil de mudar.** Qualquer pessoa com Claude Code deve conseguir entender e alterar o
   programa: código pequeno por arquivo, comentários em português, sem build no front-end,
   motor separado das telas, uma API única (`crates/nucleo/src/api.rs`).

## 4. A sensação
Sério, científico, de empresa de tecnologia de ponta. Ao resolver questões, o atleta deve
sentir que tem um **dossiê de inteligência** que os concorrentes não têm: a chance exata de
cada desfecho, onde cada minuto de estudo rende mais ponto, a dificuldade de cada questão, a
memória de cada erro. Não é gamificação para prender; é instrumentação para vencer.

## 5. Medida de sucesso
| Indicador | Meta |
|---|---|
| Auditoria do modelo (Brier prequencial) | ≤ 0,20 e calibração visível ao usuário |
| Rating em classificação até ser confiável | sempre (desvio ≤ 0,42 e 30+ respostas) |
| Itens do edital com ≥ 10 questões no banco | 100% |
| Questões com comentário que ensina | 100% das de IA; oficiais quando o dono pedir |
| Tempo do painel completo | < 0,5 s com 10 mil respostas |
| Testes do motor e do núcleo | 100% passando antes de qualquer versão |
