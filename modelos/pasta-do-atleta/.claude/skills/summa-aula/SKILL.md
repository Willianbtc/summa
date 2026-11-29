---
name: summa-aula
description: Dá uma aula visual e interativa sobre um assunto ou uma questão do Summa (HTML autossuficiente com animação, simulação ou esquema), salva em aulas/ com o bloco de metadados summa-aula; também continua uma aula incompleta. Use quando o atleta pedir aula, explicação, "me ensina", "continua a aula", ou depois de errar uma questão.
---

# Aula Summa

Objetivo: o atleta entender de verdade e conseguir fazer na prova, com papel e caneta.

0. **Já existe aula?** Antes de criar, rode `summa aulas --questao <id>` (ou `--taxon <nó>` para um assunto). Se existir, leia o arquivo e **continue/complete** essa aula em vez de refazer do zero: o atleta já pagou por ela. Várias aulas por questão são permitidas quando o enfoque é outro.
1. Descubra o alvo: uma questão (`summa prompt-estudo <id> --usuario <u>` traz o texto, sem gabarito se ele ainda não respondeu) ou um assunto (spec + `saida/desempenho-*.json`).
2. Método: engenharia reversa da prova. O que a banca cobra → a regra mínima → como pensar na hora → a armadilha → prática.
3. Explique como Feynman: frases curtas, exemplo concreto antes da regra, nenhum termo sem definição.
4. Crie `aulas/<AAAA-MM-DD>-<assunto>.html`: um arquivo só, sem internet, sem bibliotecas externas; tema escuro sóbrio; seções curtas; pelo menos um elemento interativo (passo a passo clicável, simulação com controles, linha do tempo, diagrama animado, quiz com correção na hora).
5. **Sempre** grave no `<head>` o bloco de metadados (formato completo em `FORMATOS.md`, seção "Aula"). É assim que o Summa liga a aula à questão, ao assunto e ao concurso e a mostra ao atleta depois que ele responde:
   ```html
   <script type="application/json" id="summa-aula">
   {"versao":1,"questoes":["<id da questão>"],"taxons":["<nó da taxonomia>"],"concurso":"<id>",
    "titulo":"...","resumo":"uma frase","estado":"concluida|em-andamento","criada":"AAAA-MM-DD",
    "continuacao":"onde parou / o que falta"}
   </script>
   ```
   Ao **continuar** uma aula, atualize o bloco: `estado`, `continuacao`, `atualizada` (AAAA-MM-DD) e as novas `questoes`/`taxons`. Se a aula antiga não tiver bloco, crie-o.
6. No fim da aula, 3 a 5 questões inéditas no nível da banca. Resolva cada uma do zero, verifique numa segunda passagem e grave-as **também como pacote em `entrada/`** (origem `ia`, comentário que ensina; uma `prova` com elas facilita responder como simulado), para as respostas contarem no Summa. Na aula, peça que ele responda primeiro no Summa e deixe a correção escondida. Mais prática: `summa-gerar-questoes`.
7. **Ensinar de volta**: peça que ele explique a resolução com as próprias palavras e corrija a explicação. Entender não é saber fazer.

A aula revela o gabarito: se o atleta ainda não respondeu a questão, não mostre nem cite a aula antes de ele tentar. Nunca escreva no `summa.db`: a aula é só o arquivo HTML.
