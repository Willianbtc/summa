---
resumo: A matemática do Summa 2.0 — eventos, medida (TRI 3PL + Kalman em camadas), memória FSRS-6, Monte Carlo do edital, valor do ponto, tutor — com fórmulas, parâmetros e arquivo de cada parte.
---

# Summa 2.0 — o motor

Tudo em `app/js/motor/`, JavaScript puro, sem tela e sem armazenamento (roda no navegador, no
Worker e no Node). Cada arquivo abre com um comentário que explica a parte dele; aqui fica o mapa.

## 1. Eventos → estado (`replay.js`)

O aparelho guarda só eventos imutáveis: `alvo`, `resposta`, `simulado`, `entrega`, `redacao`,
`contestar`, `config`, `anular`. O estado é `reconstruir(conteúdo, eventos, t)`: uma função pura.

- Desfazer = evento `anular` (some do replay; nada se apaga).
- Questão contestada sai do modelo inteiro, inclusive respostas anteriores à contestação.
- Resposta nova de treino é aplicada de forma incremental (mesmo resultado do replay completo,
  conferido em teste); o resto reconstrói tudo (milissegundos com centenas de respostas).
- Sincronizar = unir eventos por id. Backup = `{formato: "summa2-backup", eventos, extra}`.

Peso da evidência de cada resposta (o que ela prova):

| Situação | Peso |
|---|---|
| 1ª vez, erro | 1 |
| 1ª vez, acerto com Sei / Acho / Chutei | 1 / 0,7 / 0,25 |
| Em branco ("Não sei") | 0,7 (como erro) |
| Repetida | 0,5 · (1 − R), R = chance de lembrar a resposta (FSRS) |
| Mais rápida que a leitura (palavras/15 por segundo, entre 1,5 e 8 s) | vira "Chutei" |
| Com ajuda (IA, colega) | × 0,3, e vira pendência |
| Foco numa matéria | não mexe na camada geral (escolha enviesada) |

## 2. Medida (`medida.js`)

Um modelo só, em camadas: θ = g + d_r + a_n

- g ~ N(0, 1): habilidade geral; d_r ~ N(0, 0,30²): disciplina-raiz da taxonomia; a_n ~ N(0, 0,45²): nó.
- Chance de acertar (TRI 3PL): P = c + (1 − c)·σ(θ − b), c = 1/k (ou ½ no certo/errado), b = dificuldade.
- Atualização por filtro de Kalman estendido, com o peso da evidência na verossimilhança.
- Sem prática a variância cresce e o nó volta à média (meia-vida de 150 dias).
- Detector de surpresa: sequência de erros ou acertos além do previsto aumenta a variância do nó
  (quem estudou ontem não espera 40 questões para subir).
- Auditoria honesta: cada resposta inédita sem ajuda guarda a chance prevista ANTES dela; o Dossiê
  mostra Brier contra a taxa-base e a curva de calibração por faixas.

## 3. Memória e pendências (`memoria.js`)

FSRS-6 por questão (estabilidade em dias, dificuldade 1–10). Nota FSRS da tentativa: 1 errou/branco/
ajuda, 2 acertou no chute, 3 na dúvida, 4 com certeza. Serve para (a) pesar repetições e (b) agendar
pendências: errou, branco, chute, ajuda ou dúvida → a mesma questão volta (a partir do dia seguinte)
até ser acertada com "Sei", sem ajuda, num dia posterior ao último tropeço. A pendência só vence no
concurso do momento se a questão for dele ou de outro da mesma banca e do mesmo formato, com assunto no
edital (`tutor.js::serveAoExame`); a de outra banca dorme até o atleta voltar ao concurso dela (D-066).

## 4. Regras e previsão (`regras.js`, `previsao.js`)

`regras.js` aplica a spec: pontuação por banca (Cebraspe desconta), mínimos por disciplina e bloco,
zerar disciplina, portão, redação (prior 65% ± 15% da nota máxima, atualizado pelas notas trazidas),
calibração do "responder ou deixar em branco" no certo/errado. Na previsão, o certo/errado segue o
modelo "sabe ou chuta" do 3PL (D-070): quem sabe cai nos níveis de certeza na proporção freq·(acerto − c),
quem chuta na proporção freq·(1 − acerto), e marca-se pela regra do nível. A nota esperada fica a do
3PL (2p − 1 por item, igual a `pontosEsperados`); a calibração só muda a variância.

`previsao.js` sorteia N provas pelo edital (4.000 para o placar):
composição de cada disciplina (Dirichlet em torno da incidência histórica), assunto e nó de cada
questão, dificuldade do item e da prova, a habilidade dentro da incerteza (camada por camada), a
resposta e as regras eliminatórias. Sai: nota esperada, quantis, histograma, P(eliminado),
P(classificado), P(vagas imediatas), P(1º), causas de eliminação, redação.

"No dia da prova" (`tutor.projecao`): projeta o ganho por assunto mantendo o ritmo real das últimas
duas semanas (ou a meta, se ainda não há ritmo) até a data, com incerteza extra.

**Valor do ponto** (`valorDoPonto`): é por ele que as regras do edital (pesos, zero eliminatório,
mínimos por bloco e no total, portão, redação) chegam ao treino. Nas mesmas 8.000 provas sorteadas,
uma questão perdida na disciplina vira certa e a utilidade é medida de novo com as regras inteiras:
U = P(classificado) + P(1º) + 0,01 · pontos/máximo, com a incerteza dos cortes integrada por Φ
(não sorteada). Peso de cada prova = questões perdidas nela. Perto de zerar uma disciplina, do mínimo
do bloco ou do corte, o ponto vale mais; longe de tudo (ou já eliminado por outra coisa), vale o
mesmo. Antes (até D-069) eram 9 Monte Carlo com +0,25 logit, e o resultado era quase só ruído.
Roda no Worker (`worker.js`); cálculo inteiro abaixo de 1 s no PC.

## 5. Tutor (`tutor.js`)

Índice de um assunto do edital = pontos na prova por minuto de estudo:

- ganho = melhor_k [esperadas · peso · fator · (P(θ + Γ(n,k)) − P(θ))] / k
- Γ(n,k) = 2,5 · [(n+k)/(n+k+30) − n/(n+30)] (curva de aprendizagem: retorno decrescente)
- × valor do ponto na disciplina (Monte Carlo)
- × resfriamento 1 − 0,6·e^(−h/6) (h = horas desde a última prática no assunto: intercalar rende mais)
- × exploração 1 + 0,8·max(0, sd − 0,35) (onde o modelo sabe pouco, medir vale)
- × 60 / minutos por questão (ritmo real do estudante naquela área)

Questão dentro do assunto: inédita; do próprio concurso, depois da mesma banca, depois as demais;
entre as candidatas, uma das três com chance prevista mais perto de 70%. Pendências vencidas entram
intercaladas (até metade do bloco; 2/3 se acumularam). Tamanho do bloco ≈ 40 min no ritmo real
(8 a 30 questões). Meta diária pela fase (30 base/construção, 20 reta final, 10 na semana, 0 na
véspera). Simulado: o primeiro depois de 40 respostas; depois a cada 21/14/7/3 dias conforme a fase.

## 6. Verificação

`node --test testes/` — 53 testes, entre eles:

- replay incremental = replay completo; anular e contestar desfazem sem apagar;
- previsão: regras de cada banca, mínimos, portão, redação; estabilidade com sementes fixas;
- valor do ponto: estável entre sementes; zerar elimina → a disciplina de 5 questões em que o atleta
  é fraco vale mais por ponto (sem a regra, vale o mesmo);
- **laboratório do tutor**: estudantes simulados com habilidade verdadeira conhecida treinam 360
  questões com quatro políticas e fazem a prova. Resultado: oráculo (sabe a verdade) 40,05 ·
  tutor 39,83 · proporcional ao edital 39,71 · acaso 39,03 pontos em 60 → o tutor captura 78% do
  ganho possível. (Diferenças absolutas pequenas porque o laboratório é curto: 360 questões.)
- service worker em dia com a casca, com o SHA-256 de cada arquivo (D-068); toda importação aponta para arquivo e nome que existem.
