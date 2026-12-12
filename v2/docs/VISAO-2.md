---
resumo: Por que o Summa 2.0 existe — o gargalo da 1.x, a estratégia nova, o que ficou, o que saiu e por quê.
---

# Summa 2.0 — visão

## O objetivo (não mudou)

Transformar cada minuto de estudo no máximo de pontos na prova, para passar — e passar em 1º — no
concurso mais concorrido. Tempo de preparação é limitado; o que importa é **pontos na prova por
minuto de estudo**, medido com honestidade.

## O gargalo da 1.x

A matemática da 1.x é boa (TRI 3PL com filtro de Kalman, FSRS-6, Monte Carlo do edital). O gargalo
estava em volta dela:

1. **Mede muito e decide pouco.** Cerca de 15 modos de treino (Fluxo, ranqueada, ranqueada por
   matéria, revisão, caderno, simulado, foco…). Quem escolhia o que fazer era o estudante — e o
   estudante é justamente quem não sabe o que rende mais.
2. **Dois modelos e uma liga criaram um jogo paralelo.** Rating ranqueado + modelo de conhecimento +
   regras de proteção (descartar partida, devolver "não li", vistas guardadas, carga máxima, quatro
   visões SQL só para esconder o que foi descartado). No uso real, o efeito foi destruir dado:
   respostas descartadas em lote e perfis recomeçados do zero para limpar o número. Quando o
   número pode ser protegido, o estudante passa a proteger o número em vez de aprender.
3. **Software pesado para entregar.** Programa de Windows sem assinatura (alerta do SmartScreen),
   chave de atualização, cópia de executável para a pasta do atleta, bug de virtualização do MSIX,
   esquema de banco com travas de versão. 17 versões em 13 dias, 63 decisões, modelo na versão 10:
   cada melhoria custava um ritual de publicação.
4. **Conteúdo copiado para o banco de cada estudante.** Corrigir um gabarito exigia maquinaria de
   propagação (D-061). E só existia no PC: nada no celular, nada na viagem.

## A estratégia da 2.0

1. **Um botão.** O tutor decide tudo pelo critério único — pontos esperados na prova por minuto: o
   assunto (ganho marginal × valor do ponto naquela disciplina, que o Monte Carlo calcula: perto de
   um mínimo eliminatório ou do corte, o ponto vale mais), a questão (inédita, chance prevista perto
   de 70%), as pendências intercaladas, o tamanho do bloco, a hora do simulado e da redação. A única
   escolha do estudante é opcional: "foco numa matéria".
2. **Uma verdade.** Um modelo só. O número exibido é a nota projetada se a prova fosse hoje, com faixa
   de 80%, a nota de corte, as vagas imediatas e o 1º lugar, e a chance de cada desfecho. Não há
   rating nem liga: não há nada a proteger, então não há nada a descartar. Cada resposta entra com o
   peso da informação que carrega (1ª vez 1; acerto com "Acho" 0,7, com "Chutei" 0,25; repetida
   0,5·(1−R); rápida demais para ter lido = chute; com ajuda ×0,3).
3. **Eventos, não números.** O aparelho guarda só o que aconteceu (respostas, simulados, redações),
   em eventos imutáveis. O estado inteiro — habilidade, pendências, ritmo, evolução — é uma função
   pura de conteúdo + eventos, recalculada na abertura. Desfazer é um evento; corrigir um gabarito
   corrige o passado; sincronizar PC e celular é unir os eventos por id; backup é um arquivo JSON;
   modelo novo não precisa de migração.
4. **App da web instalável, sem servidor.** Funciona no PC e no celular, sem internet depois da
   primeira abertura, sem conta e sem coleta de dados. Atualização = recarregar a página. O conteúdo
   é estático e versionado por hash: corrigiu, chegou a todos.
5. **Leve e verificável.** JavaScript puro em módulos, sem build e sem dependências. O Monte Carlo
   roda num Worker (a tela nunca trava). Motor testado no Node, inclusive um laboratório em que o
   tutor disputa com um oráculo que conhece a verdade.

Tamanho: a 1.x tinha ~16,7 mil linhas de Rust + 6,4 mil de JavaScript + 0,8 mil de CSS. A 2.0 tem
~5,9 mil de JavaScript + 0,3 mil de CSS (e 0,8 mil de testes), com o mesmo banco de 6.594 questões.

## Princípios que ficaram (da 1.x)

- Número exibido = modelo + teste + incerteza honesta. Pouca resposta → faixa larga e aviso.
- Nenhum concurso no código: tudo vem da spec (regras, pesos, mínimos, corte, redação).
- No simulado, gabarito só depois de entregar.
- A IA é do estudante: o Summa monta o pedido certo e ele cola na IA que quiser; a resposta volta
  por colar (questões novas, nota de redação). Nada de chave de API.
- Id de questão nunca muda; questão não se apaga (questão com problema é contestada e sai do treino
  e do modelo, inclusive o que foi respondido antes).
- Pendências: errou, deixou em branco, chutou, usou ajuda ou acertou na dúvida → a mesma questão
  volta até ser acertada com certeza, sem ajuda, num outro dia.

## O que saiu, e por quê

| Saiu | Por quê | No lugar |
|---|---|---|
| Liga, rating, ranqueada, ranqueada por matéria | Segundo número para proteger; gerava descarte | A nota projetada (um modelo só) |
| ~15 modos | Decisão transferida ao estudante | Um botão + foco opcional + simulado |
| Descartar partida, "não li", vistas guardadas | Existiam para proteger o rating | Desfazer a última resposta; contestar a questão |
| Cadernos | Escolha manual do que treinar | O tutor escolhe; "pedir à IA" quando o assunto acaba |
| Foco/pomodoro, bosque, respiração | Fora do critério pontos/minuto | Cronômetro ativo dentro do treino |
| Estatísticas, Retrospectiva | Telas de olhar | Dossiê (previsão por dentro, auditoria do modelo, certeza, ritmo) |
| Biblioteca de aulas | A IA do estudante dá a aula melhor, sob medida | Prompt "Estudar com IA" com o caso exato |
| CLI e pasta do atleta para a IA | Exigia IA com acesso a arquivos | Copiar e colar (funciona em qualquer IA, inclusive no celular) |
| Instalador, chave de atualização | Ritual de publicação e alerta do Windows | App da web: publicar = copiar a pasta |

## Riscos assumidos

- Os dados vivem no navegador. O app pede armazenamento persistente e lembra do backup; trocar de
  aparelho é exportar e importar.
- A previsão depende da spec (corte, vagas, 1º lugar) estimada de editais anteriores. A spec diz a
  fonte e a margem; o Monte Carlo sorteia essa incerteza.
- Questões de outros concursos medem o assunto equivalente (pela taxonomia). É o que dá alcance ao
  banco; o aviso de incerteza conta só as respostas do edital escolhido.
