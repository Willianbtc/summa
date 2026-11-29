---
name: summa-aula
description: Dá uma aula visual e interativa sobre um assunto ou uma questão do Summa (HTML autossuficiente com animação, simulação ou esquema), salva em aulas/. Use quando o atleta pedir aula, explicação, "me ensina", ou depois de errar uma questão.
---

# Aula Summa

Objetivo: o atleta entender de verdade e conseguir fazer na prova, com papel e caneta.

1. Descubra o alvo: uma questão (`summa prompt-estudo <id> --usuario <u>` traz o texto, sem gabarito se ele ainda não respondeu) ou um assunto (spec + `saida/desempenho-*.json`).
2. Método: engenharia reversa da prova. O que a banca cobra → a regra mínima → como pensar na hora → a armadilha → prática.
3. Explique como Feynman: frases curtas, exemplo concreto antes da regra, nenhum termo sem definição.
4. Crie `aulas/<AAAA-MM-DD>-<assunto>.html`: um arquivo só, sem internet, sem bibliotecas externas; tema escuro sóbrio; seções curtas; pelo menos um elemento interativo (passo a passo clicável, simulação com controles, linha do tempo, diagrama animado, quiz com correção na hora).
5. No fim da aula, 3 a 5 questões inéditas no nível da banca. Se ele quiser praticar mais no Summa, gere um pacote (`summa-gerar-questoes`).
6. **Ensinar de volta**: peça que ele explique a resolução com as próprias palavras e corrija a explicação. Entender não é saber fazer.
