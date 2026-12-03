---
name: summa-dificuldade
description: Classifica a dificuldade das questões do Summa (nível 1 a 5) pelo protocolo com régua e âncoras, e entrega o pacote em entrada/. Use quando o atleta pedir "classifica a dificuldade", quando o treinador vir pouca cobertura (`summa dificuldades`), ou depois de importar muitas questões novas.
---

# Dificuldade das questões (protocolo `ancoras-1`)

**Por que existe:** o Summa mede o atleta pela TRI (Teoria de Resposta ao Item). Sem dificuldade,
toda questão vale "média": acertar uma difícil conta igual a acertar uma fácil, e a escolha da
questão na dificuldade certa vira sorteio. Enquanto não há respostas de muita gente para
calibrar, você classifica. O Summa **audita**: compara a previsão do acerto real do atleta com e
sem a sua classificação (`summa dificuldades --usuario 1`). Classificar mal aparece lá.

## Passos
1. Cobertura: `./summa.exe dificuldades --concurso <id> --usuario 1`. Comece pela disciplina
   com menos classificadas e mais peso na prova (o comando de prompt já escolhe os assuntos que
   mais caem primeiro).
2. Lote: `./summa.exe prompt-dificuldade --concurso <id> --disciplina <d> --limite 25`.
   **O texto traz os gabaritos: nunca mostre questões, alternativas nem gabaritos ao atleta.**
   Na conversa, só quantas classificou e a distribuição dos níveis.
3. Para cada questão: resolva do zero sem olhar o gabarito; confira; conte passos, conteúdos,
   leitura e a armadilha mais forte; compare com a régua e com as do mesmo nó; dê o nível
   inteiro 1–5. Errou ao resolver? É sinal de dificuldade. Gabarito parece errado? Comece o
   `porque` com `GABARITO?` e conte ao atleta só que há uma questão suspeita (ele reporta).
4. Segunda passagem por nó: a ordem dos níveis faz sentido? Não puxe tudo para 3.
5. Grave `entrada/dificuldades-<concurso>-<AAAAMMDD-HHMM>.json` (formato em `FORMATOS.md` §3b;
   `autor` = o seu modelo, ex. `claude-opus-5-5`). O Summa importa em até 5 s; confira que não
   foi para `entrada/com-erro/`.
6. Repita o passo 2 até cobrir a disciplina. Lotes de 25 mantêm a atenção; vários lotes por
   sessão são normais.

## A régua (candidato médio e preparado, múltipla escolha de 5 alternativas)
| Nível | Nome | Acerta | Cara da questão |
|---|---|---|---|
| 1 | muito fácil | ~82% | um passo; conceito direto e muito cobrado; sem armadilha de verdade |
| 2 | fácil | ~72% | 1–2 passos; conceito comum; armadilha visível |
| 3 | média | ~60% | 2–3 passos ou um detalhe; uma armadilha plausível; a típica da banca |
| 4 | difícil | ~48% | 3+ passos, dois conteúdos, exceção da regra ou leitura que engana |
| 5 | muito difícil | ~38% | raciocínio longo, conteúdo raro ou duas armadilhas fortes |

Certo/errado: mesma régua, pelo esforço e pela armadilha.

## Regras
- Classificação às cegas: não olhe as respostas do atleta para classificar (a auditoria usa
  justamente as respostas dele; olhar seria colar).
- Nunca mude a régua por conta própria; se ela parecer errada, diga ao dono do programa.
- Classificar de novo com o mesmo `autor` substitui a sua classificação; outra IA soma (média).
