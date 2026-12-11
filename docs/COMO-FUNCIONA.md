---
resumo: Guia completo de como o Summa funciona hoje (30/11/2026), escrito para uma IA que abre o projeto sem contexto. Cada algoritmo com fórmula, parâmetros, arquivo e limitação; dados, telas, relatório da IA e glossário. Leia antes de mexer no programa ou de analisar o desempenho do atleta.
---

# Como o Summa funciona (guia para a IA, versão 1.1.0)

> **Para quem é:** uma IA (ou pessoa) que abre o Summa sem saber nada. Leia isto inteiro uma
> vez; depois use os links. Estado medido em **30/11/2026**; tutor, Fluxo e Foco novos em **06/12/2026** (1.0); blocos de foco, Estatísticas e Retrospectiva no mesmo dia (1.1). Avaliação crítica e o que fazer
> depois: [`pesquisa/AVALIACAO.md`](pesquisa/AVALIACAO.md). Princípios que não se quebram:
> [`VISAO.md`](VISAO.md).

## 0. Em 60 segundos
- **O que é:** um programa de Windows de treino por **questões** para concurso público. O
  estudante ("atleta") resolve, revisa e simula; o Summa mede, prevê e agenda; a IA do
  estudante (Claude Code aberto na pasta do atleta) gera questões, corrige discursivas, dá aula
  e monta o plano.
- **Onde está:** código em `04 Projetos/Summa` (Rust + telas em HTML/JS puro); dados na
  **pasta do atleta** (`summa.db` SQLite + `entrada/`, `saida/`, `aulas/`, `midia/`). Público no
  GitHub (`Willianbtc/summa`, AGPL).
- **A ideia central:** cada resposta é um duelo pessoa × questão (Teoria de Resposta ao Item). O
  Summa estima a habilidade do atleta em cada nó de uma taxonomia de assuntos, com incerteza, e
  usa isso para cinco coisas: **rating** justo, **chance de aprovação** (Monte Carlo da prova),
  **onde estudar** (valor do estudo), **quando rever** (FSRS) e, juntando tudo, **o que fazer
  agora**: o **tutor** (1.0) escolhe a próxima questão pela chance de aprovação ganha por minuto,
  e o modo **Fluxo** serve uma questão de cada vez escolhida por ele.
- **Comandos:** `cargo test -p summa-motor -p summa-nucleo` (106 testes) · `summa ajuda` ·
  `summa versao` · `summa tutor --usuario 1` · `summa laboratorio` ·
  `summa servir --porta 8790 --ui app/ui --pasta <pasta de TESTE>`.

## 1. O caminho de uma resposta
```
atleta clica  →  api.rs "responder"  →  tabela respostas (y, certeza, ms, primeira, ranqueada)
                                              │
             ┌────────────────────────────────┼─────────────────────────────────┐
     visão respostas_validas            visão respostas_vistas         visão respostas_nao_alcancadas
     (entra nos modelos)                (torna a questão "já vista")   (simulado: depois da última tocada)
             │
   analise.rs: monta Evento(t, nó, y, certeza, c, b, peso) para o motor
             │
   motor: Modelo::replay (TRI + Kalman)  ──►  liga (rating) · previsao (Monte Carlo)
                                         ──►  estudo (valor, dificuldade-alvo, projeção)
   fsrs::agenda (por questão)            ──►  fila de revisão
             │
   painel (tela) e saida/desempenho-*.json (IA)
```
Tudo é **recalculado do zero** a cada painel (replay de todas as respostas válidas). Não há
estado do modelo salvo: mudar a matemática muda o passado inteiro, por isso existe
`VERSAO_MODELO` (`crates/motor/src/lib.rs`, hoje **9**).

## 2. Mapa do código (o essencial; detalhes em [`ARQUITETURA.md`](ARQUITETURA.md))
| Arquivo | Faz |
|---|---|
| `crates/motor/src/medida.rs` | TRI 3PL + filtro de Kalman em 3 camadas, esquecimento, detector de mudança de nível, auditoria prequencial |
| `crates/motor/src/liga.rs` | rating (θ − 1σ), faixas Ferro → Summa, provisório, travamento de elite, rating de desempenho da partida |
| `crates/motor/src/spec.rs` | o edital como dado, composição da prova (incidência), mapa assunto → nós |
| `crates/motor/src/regras.rs` | pontuação da banca, mínimos, eliminatórias, anuladas, redação |
| `crates/motor/src/previsao.rs` | Monte Carlo da prova |
| `crates/motor/src/estudo.rs` | valor do estudo, ganho marginal, dificuldade-alvo, horizonte, projeção |
| `crates/motor/src/fsrs.rs` | FSRS-6 por questão com dia D |
| `crates/motor/src/meta.rs` | metacognição (certeza × acerto), curva de cansaço |
| `crates/motor/src/estrategia.rs` | redação do atleta, regra de responder/deixar em branco, meta conservadora |
| `crates/motor/src/rotina.rs` | tempo de estudo por união de intervalos, trechos e episódios, efeito encolhido com intervalo de 90%, correlação com intervalo (D-054) |
| `crates/nucleo/src/esquema.rs` | tabelas e visões do SQLite (migrações só por acréscimo; hoje esquema **9**) |
| `crates/nucleo/src/banco.rs` | questões, concursos, busca, `questao_tela` (gabarito só com `revelar`) |
| `crates/nucleo/src/sessao.rs` | sessões, `responder`, `finalizar`, seleção adaptativa, `ordenar_por_valor`, descartar, devolver, excluir |
| `crates/nucleo/src/analise.rs` | modelos do usuário, painel, armadilhas, plano do dia, relatório da IA, `previsoes` (p̂ antes de cada resposta) |
| `crates/nucleo/src/fluxo.rs` | o Fluxo: escolha da próxima questão, blocos, sinais de pressa e cansaço, meta do dia, `proximo_passo` (D-050, D-063) |
| `crates/nucleo/src/pendencias.rs` | pendências: erro, branco, chute e ajuda voltam na própria questão até o acerto com certeza noutro dia (D-063) |
| `crates/nucleo/src/foco.rs` | blocos de foco: começar, pausar com motivo, retomar, distração, +min, pulso, terminar, avaliar (D-053) |
| `crates/nucleo/src/estatisticas.rs` | janelas (dia … tudo) no fuso local, relatório do período, resumo do Foco, bosque, descobertas (D-054) |
| `crates/nucleo/src/importar.rs` | pacotes JSON, specs, correções, Órbita, pasta `entrada/` |
| `crates/nucleo/src/api.rs` | **API única** das telas (`despachar(ação, args)`) |
| `crates/cli/src/main.rs` | `summa.exe` (comandos da IA) e `summa servir` |
| `app/ui/js/telas/*.js` | telas; `painel.js`, `sessao.js`, `resultado.js` são as centrais |
| `modelos/pasta-do-atleta/` | `CLAUDE.md` e as 5 habilidades da IA do estudante (atualizam sozinhas, D-025) |

## 3. Dados
**Questão** (`questoes`): id estável, concurso, disciplina, assunto (da spec), `taxon` (nó
canônico, ex. `lp.sintaxe.crase`), tipo (`me`, `ce`, `disc`, `red`), enunciado, alternativas,
correta, comentário, origem (`oficial`, `professor`, `ia`, `adaptada`), `dificuldade`
(rótulo), `b0` (dificuldade a priori vinda do Órbita), `b`/`b_n` (colunas da calibração
empírica, **ainda nunca preenchidas**), `extra` (JSON: rubrica, espelho, `distratores`,
`edital_item`…). Questão nunca se apaga: `anulada`, `desatualizada`, `suspensa`.

**Resposta** (`respostas`): usuário, sessão, questão, `resposta` (letra/texto ou NULL = em
branco), `y` (1, 0, fração da discursiva, NULL), `certeza` (0 chute, 1 dúvida, 2 certeza), `ms`,
`ordem` na sessão, `primeira` (1ª vez que vê a questão), `ranqueada` (conta no rating), `modo`.

**Bloco de foco** (`foco_blocos`, esquema 9, D-053): usuário, tipo (`pomodoro`, `livre`,
`respiracao`, `meditacao`), `inicio`, `fim`, `visto` (último pulso do app), `planejado_ms`,
`foco_ms`, `estado` (aberto, concluido, interrompido, abandonado), concurso, disciplina,
`intencao`, `nota` (1–5), `distracoes`, `pausas` (JSON `[{ini, fim, motivo}]`), `extra`
(espécie da árvore, `estendido_min`, `anotacao`, padrão da respiração…). A tabela antiga `foco`
foi copiada para cá na migração e não é mais usada.

**Visões (a regra do que conta):**
| Visão | Regra | Usada em |
|---|---|---|
| `respostas_nao_alcancadas` | em branco, sem tempo (`ms` 0), em simulado/sob medida, **depois da última questão tocada** (D-028) | excluída das outras duas |
| `respostas_validas` | não devolvida, fora de partida descartada (D-027) e não alcançada | modelos, revisão, estatísticas |
| `respostas_vistas` | não devolvida e não alcançada; em partida descartada, só a resposta de verdade (não em branco) que **mostrou o gabarito** (simulado entregue; treino/ranqueada mostram na hora). Simulado descartado sem entrega não queima nada (D-034) | base do "já vista" |
| `questoes_vistas` | (usuario, questao) de `respostas_vistas` + `vistas_guardadas` (marca que sobra de partida excluída) | **a única pergunta "já viu?"** do programa: rating justo, inéditas, gabarito no prompt da IA |

**Spec** (`concursos/*.json`, [`FORMATOS.md`](FORMATOS.md) §2): disciplinas com nº de
questões, formato, peso, assuntos (`questoes` do edital, `historico` de provas, `taxon`),
pontuação (certa/errada/branco), blocos com mínimo, eliminatórias, classificação (corte, 1º
lugar, vagas imediatas, com desvio, e `portao` opcional), redação (pontos, mínimo, se
classifica), `peso_historico`, `ajuste_dificuldade`, `data_prova`, `regras_fonte` (o subitem do
edital de cada regra). As 4 specs foram **conferidas nos editais em 30/11/2026** (D-033); as
cópias corrigidas ficam em `concursos/` da pasta do atleta.

## 4. Os algoritmos, um por um

### 4.1 Medida: TRI 3PL + filtro de Kalman (`medida.rs`)
```
P(acerto) = c + (1 − c) · σ(θ_geral + δ_disciplina + δ_nó − b)
```
- `c` = acaso do formato (1/k na múltipla escolha; ½ no certo/errado; 0 na discursiva). `b` =
  dificuldade do item em logits: `dificuldade` facil/media/dificil → −1/0/+1, ou `b0`.
  Incerteza do item `vb` = 0,35.
- **Dificuldade pela IA (D-046, 0.7.0)**: a IA do atleta classifica a questão num nível de 1 a 5
  pela régua "ancoras-1" (candidato médio acerta 82 / 72 / 60 / 48 / 38% numa questão de 5
  alternativas), e `b = (nível − 3) × 0,6` (−1,2 a +1,2), com `vb` = 0,35. Ordem de quem manda:
  `b` empírico (5+ respostas) > nível da IA (média dos autores) > `b0` > rótulo. Fica na tabela
  `dificuldades` (esquema 8; chave questão + autor), que sobrevive à reimportação e viaja na
  semente. **Auditoria pareada**: o Summa refaz a história com × sem a classificação e compara o
  Brier nas respostas inéditas a questões classificadas (`numeros.auditoria_dificuldade`:
  `brier_com`, `brier_sem`, `diferenca`, `ep`, `veredito` = medindo / ajuda / atrapalha / empate;
  veredito só com 30+ respostas e diferença acima de 2 erros padrão).
- **Três camadas** de habilidade, cada uma com média e variância: geral (V0 = 1,0), disciplina
  (VD = 0,30), nó (VA = 0,45). A camada de cima transfere o que se aprende: errar porcentagem
  baixa um pouco toda a matemática.
- **Atualização** por resposta: Kalman estendido linearizado (equivale a um Glicko em camadas):
  ganho `k = v·dp/S` em cada camada, com `S = dp²·(Σv + vb) + r`, `r = p(1−p)/peso`. Covariância
  tratada como diagonal (aproximação padrão).
- **Pesos da observação**: acerto no chute 0,25, com dúvida 0,7, com certeza 1,0; erro 1,0;
  em branco = "não sabia" (y = 0, c = 0) com peso 0,7; questão repetida × 0,35.
- **Esquecimento**: a variância cresce por dia (QG 0,0004, QD 0,001, QA 0,003) e o desvio da
  disciplina/nó volta à média com meia-vida de 150 dias. Piso de variância 0,004.
- **Detector de mudança de nível** (D-027): média móvel (α 0,08) da surpresa padronizada das
  respostas inéditas; acima de 2 desvios, a camada geral ganha variância 0,01 × excesso² (teto
  0,5). Quem melhora de verdade é acompanhado em dias.
- **Evidência escolhida (D-059, modelo 9)**: resposta a assunto que o próprio atleta escolheu
  (`analise.rs::escolhida`: modos `materia`, `treino`, `caderno`, `aula`) chega com `foco`. Cada
  camada de baixo guarda uma **carga** `b` no geral (componente = m + b·θ_g + resíduo). Evento com
  foco não mexe no geral: atualiza disciplina e nó com `S = dp²·(v_d + v_a + vb) + r` e leva a
  carga na direção de −1 (a matéria passa a ser medida por si, sem herdar o geral). Evento normal
  atualiza o geral pela covariância `carga·v_g`, com `carga = 1 + b_d + b_a`. A carga decai com a
  meia-vida da média; o detector de surpresa ignora eventos com foco. Leituras somam a carga:
  `v = (1 + b_d + b_a)²·v_g + v_d + v_a`; no Monte Carlo, `θ_d = m_d + b_d·desvio_g + ruído`. Sem
  foco os números são os do modelo 8 (teste `sem_foco_os_numeros_nao_mudam`). Testes:
  `foco_nao_sobe_as_outras_materias`, `foco_mede_a_materia_com_precisao`,
  `foco_pesa_na_prova_so_pelo_peso_da_materia`, `geral_depois_do_foco`.
- **Probabilidade integrada na incerteza**: aproximação probit de MacKay
  `σ((m − b)/√(1 + π(v + vb)/8))`.
- **Auditoria prequencial**: antes de aprender com cada resposta **inédita** binária, registra o
  erro de Brier e o log-loss da previsão e 10 faixas de calibração (`numeros.auditoria` no
  painel, a partir de 20). Desde D-028 só inéditas: repetida media memória do gabarito.
- **Domínio de um assunto** (`dominio`): chance de acertar uma questão média do banco daquele
  assunto, com a incerteza (`p`) e sem o acaso (`saber`).
- Teste-chave: `recupera_habilidade_de_alunos_sinteticos` (300 alunos com θ conhecido:
  correlação > 0,93) e `acompanha_mudanca_de_nivel_sem_ficar_nervoso`.

### 4.2 Dois modelos por usuário (`analise.rs`)
| | Conhecimento | Ranqueado |
|---|---|---|
| Entra | todas as respostas válidas (repetida pesa 0,35); treino por filtro, caderno e aula como evidência escolhida | só a 1ª resposta a cada questão, em sessão ranqueada (avulsa, por matéria, simulado, sob medida); por matéria como evidência escolhida |
| Serve | painel, chance de aprovação, pontos fracos, dificuldade-alvo | rating e faixa |

### 4.3 Rating e liga (`liga.rs`, [`RANQUEADO.md`](RANQUEADO.md))
- θ equivalente na prova: a habilidade uniforme que daria a mesma nota esperada no edital
  inteiro. **Rating = rating(θ − 1σ)**, limite inferior de ~84%.
- Faixas ancoradas em acerto real numa questão média de 5 alternativas: Ferro 400 (28%),
  Bronze 600, Prata 800, Ouro 1000 (60%), Platina, Esmeralda, Diamante 1600 (82%), Mestre 1800,
  Grão-Mestre, Desafiante 2200 (95%), **Summa** 2400 (98%). Divisões IV–I de 50 pontos até
  Diamante; PDL = rating escrito de outro jeito.
- Provisório enquanto σ > 0,42 ou < 30 respostas ranqueadas. Mestre+ exige simulado completo
  nos últimos 21 dias (senão trava em 1799).
- Rating de desempenho da partida: máxima verossimilhança só com as respostas dela.
- **Rating por disciplina** (`medida.rs::theta_disciplina`, `analise.rs::rating_da_disciplina`,
  D-059): a mesma conta, só com as vagas da disciplina; aparece no painel, no Ranqueado e, a cada
  resposta ranqueada, como delta da matéria (`responder` → `rating.disciplina`).
- Sem mecânica de vício (série de promoção, bônus de sequência, MMR escondido): é princípio.

### 4.4 Composição da prova e incidência (`spec.rs::composicao`)
Cada disciplina tem N questões fixas; a chance de cada assunto cair é
`(1 − λ)·edital + λ·histórico + ε`, com `λ = peso_historico` e `ε = 0,15 / nº de assuntos`. A
incidência por amostra de provas oficiais é estudada em
[`pesquisa/INCIDENCIA.md`](pesquisa/INCIDENCIA.md) (paliativo ativo: `historico` da spec
Transpetro reescrito pela incidência calculada da banca).
**Incidência incerta (D-047, 0.7.0)**: a média acima não é certeza. Em cada prova simulada, a
composição de cada disciplina é sorteada numa **Dirichlet** com essa média e concentração
`κ = provas no histórico × questões da disciplina` (campo `historico_provas` da spec; sem ele, 3).
Poucas provas conhecidas → mistura de assuntos mais variável → nota prevista mais larga.

### 4.5 Chance de aprovação: Monte Carlo da prova (`previsao.rs`)
4.000 provas simuladas. Em cada uma: sorteia θ geral, de disciplina e de nó dentro da
incerteza; um desvio de dificuldade da prova inteira `N(ajuste_dificuldade, 0,25²)`; para cada
questão, o assunto pela composição daquela prova (sorteada na Dirichlet, 4.4) e a dificuldade do item pelo banco daquele assunto; "sabe" com
`σ(θ − b)`, senão acerta no acaso com chance `c`. Sem desconto por errada, marca tudo. **Onde a
errada desconta** (Cebraspe), sorteia o nível de certeza dado o acerto (calibração do atleta) e
aplica a regra do nível: responder ou deixar em branco (4.14). Aplica `regras.rs` (mínimos,
eliminatórias); sorteia a **redação** do nível do atleta (elimina abaixo do mínimo; soma se
classifica); aplica o **portão** (bloco abaixo do corte do portão = não classificado); compara
com corte, vagas imediatas e 1º lugar sorteados da spec. Todos esses sorteios de classificação
acontecem no início de cada prova simulada, sempre em mesmo número (números aleatórios comuns
de verdade para o valor do estudo; a Dirichlet de cada prova usa um fluxo de sorteios próprio
pelo mesmo motivo). Saída: 4 desfechos, `p_portao`, resumo da redação (chance de
passar no mínimo), **meta conservadora**, 1º lugar, gabaritar, quantis, histograma, causa da
eliminação. "Dia da prova" = mesma conta com o ganho projetado (4.8).

### 4.6 O tutor: o que estudar AGORA (`tutor.rs`, `fluxo.rs`, D-049, 1.0)
O resto do motor mede, prevê e agenda; o tutor **decide**. Para cada assunto do edital:
```
índice(a) = melhor_k  w_a · [P(θ_a + Γ(n_a, k)) − P(θ_a)] / k    pontos por questão no lote ótimo
          × (1 − 0,6 · e^(−horas desde a última prática no assunto / 6))     espaçamento
          × 60 / minutos_por_questão(disciplina)                             o SEU ritmo
          × valor_do_ponto(disciplina)                                       Δaprovação por ponto
```
- `P(θ)`: chance de acertar uma questão média do assunto (`p_int`, com a incerteza); `w_a`:
  questões esperadas × peso da disciplina.
- **Curva de aprendizagem** `Γ(n, k) = 2,5 · [(n+k)/(n+k+30) − n/(n+30)]` (logits): quase reta no
  começo, satura depois. `n` = prática no **assunto do edital** (`pool.assunto(questão)`), 1 por
  questão inédita e menos por repetida, com meia-vida de 150 dias.
- **Lote ótimo:** num assunto muito fraco, uma questão quase não vira ponto (a curva de pontos tem
  forma de S); o índice usa a melhor média por questão entre lotes que cabem até a prova (até
  25% do estudo restante). Só muda a ordem em assuntos bem abaixo do nível.
- **Ritmo:** mediana dos seus segundos por questão em cada disciplina (+0,5 min de correção).
- **Valor do ponto:** Monte Carlo da prova (1.500 provas, números aleatórios comuns) com cada
  disciplina melhorada; razão Δaprovação/Δpontos. O resultado sai em **p.p. de aprovação por
  hora** (a tela diz "estimativa": a velocidade de aprender é suposição, igual para todos).
- **Onde aparece:** painel ("Agora rende mais" e "Onde o estudo rende mais"), `ordenar_por_valor`
  (pontos fracos, treino, caderno, banco: o valor do assunto agora é o índice do tutor, com o
  encaixe a ~75% e a novidade de antes), o Fluxo (4.15), `summa tutor` e a API `tutor`.
- **Laboratório** (`laboratorio.rs`, `summa laboratorio`): atletas sintéticos com habilidade e
  aprendizagem verdadeiras, num modelo de aprendizagem **diferente** do tutor; cada política
  estuda o mesmo tempo; mede-se a nota verdadeira no fim (60 questões). Em 10 cenários o tutor
  empata com um oráculo que sabe a verdade (diferença de 0 a 0,2 questão), ganha do sorteio pelo
  edital por +0,8 a +1,0 questão, da ordem antiga (D-026) por +0,8 a +0,9 e do "estude seus
  pontos fracos" por +12 a +13 (que perde porque gasta tudo onde a curva é mais lenta). A ordem
  não muda com γ errado (0,15 ou 0,8) nem com curva de potência.

### 4.6b Valor do estudo de antes (`estudo.rs`, D-026; continua no relatório)
- `valor_do_estudo`: refaz o Monte Carlo (800 provas) com cada assunto ½ logit melhor, com os
  mesmos números aleatórios; ordena por `Δaprovação + 0,5·Δeliminação + 0,004·Δpontos +
  0,2·Δ1º lugar`.
- `ganho_marginal`: a derivada exata da nota esperada por assunto (sem ruído).
- `ordenar_por_valor` (todas as listas de estudo: pontos fracos, treino filtrado, caderno,
  banco): valor do assunto (75% ganho marginal + 20% simulado + 5% piso) × encaixe na
  dificuldade (alvo ~75% de acerto) × novidade (inédita 1, errada 0,8, acertada 0,25), com
  retorno decrescente de 0,7 por questão do mesmo assunto.
- **Limite:** sem respostas, "valor" é só o peso do edital × domínio do candidato médio. Desde
  D-030 o painel e o relatório dizem isso.

### 4.7 Seleção adaptativa da ranqueada (`sessao.rs::proxima_avulsa`)
Sorteia o assunto pela composição do edital (mistura real da prova); entre as inéditas do
concurso nesse assunto, pega uma das 5 mais perto da dificuldade que dá ~65% de acerto previsto
(máxima informação com acaso). **Limite:** as dificuldades do banco são quase todas iguais
(ver AVALIACAO), então na prática é um sorteio dentro do assunto.

**Pool por nó (D-043, 0.6.0).** "As inéditas do concurso" incluem as de **outros concursos da
mesma banca** que caem num nó do edital, no mesmo formato da disciplina (`Banco::pool`). Banca
da questão: a dela, se oficial; a do concurso para o qual foi escrita, se de professor ou de IA
(normalizada: "Fundação CESGRANRIO" = "Cesgranrio"). O nó leva ao assunto do edital em que ele
mais aparece nas questões do próprio concurso (ou ao `taxon` da spec). Vale para a ranqueada, o
sob medida, os pontos fracos, a ordem do treino e a revisão com irmã; a questão aparece com a
disciplina e o assunto deste edital e o chip "de <concurso>". Desliga em Configurações
(`config.pool_banca`). Transpetro: 835 próprias + 582 da Cesgranrio (BB, Caixa) = 1.417.

**Reserva (D-057, 1.3).** As questões de outro concurso que caem num nó do edital mas são de
**outra banca** ou de **outro formato** ficam em `Pool.reserva`, com o assunto do edital. Só o
Fluxo as usa: quando um assunto fica sem inédita do concurso e da banca, vem uma da reserva do
mesmo assunto antes de descer para um assunto que rende menos. Não entram na ranqueada, no sob
medida, no simulado nem nos pontos fracos (o estilo da banca e o rating ficam como estão). Na
sessão: chip "outra banca · <concurso>"; no painel: "+N de outras bancas" (fora do total).

**Ranqueada por matéria (D-059, 1.4).** `proxima_ranqueada(usuario, concurso, excluir, foco)` é a
mesma seleção com o sorteio restrito ao `Foco {disciplina, assunto}` (o peso de cada assunto
dentro da matéria). Modo `materia`, sem fim (`avancar_avulsa`), ranqueado; o foco fica em
`extra.foco`. Tela Jogar → "Ranqueada por matéria" (lembra a última escolha) e Ranqueado → "Jogar
só esta" em cada disciplina.

### 4.8 Data da prova e projeção (`estudo.rs`)
- Sem data oficial: **data fictícia conservadora** = 90 dias depois de escolher o concurso, nunca
  menos de 45 dias à frente (D-009). Fases: base > 90 dias, construção 31–90, reta final 8–30,
  semana da prova 2–7, véspera ≤ 1.
- Projeção: regressão do θ semanal no tempo, encolhida para zero (prior 0,01 logit/dia),
  retorno decrescente (metade do ganho linear em ~120 dias), limitada a [−1; +1,5]. Precisa de
  3+ semanas de dados.

### 4.9 Revisão espaçada: FSRS-6 por questão (`fsrs.rs`)
`R(t) = (1 + F·t/S)^(−w20)`; estabilidade S, dificuldade D, 21 parâmetros padrão. Nota da
resposta: erro/branco 1, acerto no chute 2, com dúvida 3, com certeza 4. Retenção-alvo 90%;
**erro com certeza** 95% e topo da fila (hipercorreção); **dia D**: revisão que cairia depois de
2 dias antes da prova, com lembrança na prova abaixo de 95%, é puxada para 2 dias antes.

**Questão irmã (D-044, 0.6.0).** O FSRS decide quando; na hora de revisar, vem uma **inédita do
mesmo nó** (mesmo formato, dificuldade mais parecida; bônus para mesma banca, pool do concurso e
mesma armadilha do erro). Erro com certeza (ou sem irmã disponível) volta na própria questão. O
vínculo fica em `sessoes.extra` (`{"irmas": {irmã: original}}`) e a resposta à irmã revisa o
**cartão da original** (`analise.rs::irmas_da_revisao`); a irmã não vira cartão.

**Pendências (D-063, 1.7).** Errou, deixou em branco, chutou (mesmo acertando) ou pediu ajuda à
IA antes de responder: a questão vira **pendência** (`pendencias.rs`, derivada das respostas, sem
tabela). Ela volta **ela mesma** (não a irmã), no dia que o FSRS marcar, e só sai com acerto com
**certeza**, num **dia de calendário depois** da última falha e **sem ajuda**. Acerto com dúvida
conta como "quase" (continua pendente); falhar de novo reabre. Ordem da fila de revisão:
importante → pendência → menor R. A correção na sessão diz o efeito ("virou pendência",
"continua", "quitada"); a tela Revisão lista todas, com Estudar (prompt da IA).

### 4.9b Ritmo: o passo da prova (`estrategia.rs::orcamento_de_tempo`, D-045, 0.6.0)
Passo = (duração − reserva) ÷ questões; reserva = mín(5% da duração, 10 min) para o
cartão-resposta. Transpetro: (240 − 10) ÷ 60 = 3:50 por questão.
- **Simulado** (`sessao.ritmo`): chip de folga no topo = questões feitas × passo − tempo gasto
  (a questão na tela só é cobrada quando passa do passo); avisos que ficam até fechar: atraso
  maior que máx(5 min, 5% da duração), 15 min do fim com as em branco (marcar todas só se
  `pontuacao.errada >= branco`) e a hora do cartão-resposta. O `ms` de cada questão soma as
  visitas (a tela grava a parcela ao sair da questão marcada; o banco soma).
- **Treino/ranqueada**: "⏱ tempo / passo" na questão (ouro > passo, vermelho > 2× passo).
- **Resultado**: "Onde foi o tempo" por disciplina; questões acima do dobro do passo.
- **Painel / relatório / treinador** (`analise.rs::ritmo`): mediana por disciplina dos últimos
  60 dias (só respostas com 0 < ms < 30 min; 5+ para ter situação: folga ≤ 90% do passo,
  no limite ≤ 115%, lento acima) e a prova inteira no seu passo.

### 4.10 Metacognição e cansaço (`meta.rs`)
Acerto por nível de certeza; confiabilidade do "certeza" (deveria passar de 90%); excesso de
confiança; resolução (acerto com certeza − acerto no chute); erros com certeza. Curva de
cansaço: queda de acerto ao longo de uma prova longa.

### 4.11 Armadilhas (D-029, novo em 30/11/2026)
Questões podem trazer `distratores`: o equívoco que cada alternativa errada representa. Depois
de responder errado, a tela mostra "a armadilha em que você caiu"; o painel e o relatório
somam as armadilhas que se repetem (mesmo rótulo, mesmo nó), com quantas foram com certeza.
Antes de responder, os distratores nunca saem do núcleo (`questao_tela` sem `revelar`).

### 4.14 Regras do edital que dependem do atleta (`estrategia.rs`, D-032)
- **Redação**: nível = Normal–Normal; prior 65% ± 15% da nota máxima (ajustável na spec:
  `redacao.prior_media`/`prior_sd`); cada redação corrigida (questão de redação, bloco da IA com
  `"tipo": "redacao"` ou nota lançada no simulado) com ruído 10% e meia-vida de 45 dias; no dia da
  prova, ± 7%. Sem nenhuma corrigida, o plano pede uma e o painel diz "suposição".
- **Certo/errado**: por nível de certeza (chute, dúvida, certeza), acerto estimado com prior
  fraco (50%, 65%, 90%; 4 respostas-fantasma por nível) a partir das 1ªs respostas no formato
  da prova. Responder se o acerto passa do equilíbrio `(branco − errada)/(certa − errada)` (½ no
  Cebraspe). Card "Responder ou deixar em branco?" no painel e `estrategia_ce` no relatório.
- **Meta conservadora**: `(corte + 1,28·desvio) × máximo` (90% de segurança), também para as
  vagas imediatas e para o portão. É o número a perseguir, já que o corte real só sai no
  resultado.

### 4.12 Plano do dia (`analise.rs::plano_do_dia`)
Véspera: descanso. A tarefa principal de treino agora é o **Fluxo** (`tipo: "fluxo"`, com a
quantidade; o detalhe cita os 3 assuntos do topo do tutor). Com **menos de 40 respostas inéditas medidas**, a 1ª tarefa é um **simulado
diagnóstico** (prova anterior completa, no tempo da prova) e os "pontos fracos" passam a se
chamar "onde a nota mais rende" (D-030). Depois: revisões vencidas (erros com certeza primeiro),
treino dos 3 assuntos de maior valor, ranqueadas, simulado conforme a fase.
**Semana da prova (D-048, 0.7.0)**: com 5 dias ou mais, avisa quando será o ensaio geral; com
3 ou 4 dias, "Ensaio geral HOJE" (prova completa no horário e na duração reais), a menos que já
haja simulado completo nos 5 dias antes da prova; com menos de 3 dias, nada de simulado,
diagnóstico ou ranqueadas: revisão dos erros (até 40), treino curto de 10 e a tarefa
`logistica` (local, documento, caneta, regras do edital, acordar no horário da prova). A tarefa
de treino traz `quantidade`, que o botão usa.
**Baixa (D-063, 1.7)**: o painel marca as tarefas com `progresso`/`feito`: Fluxo (respostas de
estudo de hoje × meta do dia), ranqueadas (avulsa e por matéria de hoje) e simulado (completo nos
últimos 7 dias; 3 na reta final). A tarefa de revisão diz quantas pendências há.

### 4.15 Fluxo: uma questão de cada vez, escolhida na hora, em blocos (`fluxo.rs`, D-050, D-063)
Modo `fluxo` da sessão: não ranqueado, gabarito na hora, **em blocos com fim** (D-063, 1.7).
**Meta do dia**: a do atleta (`config.meta_dia`, chips do painel) ou a da fase
(`analise.rs::cotas_do_dia`: base/construção 30, reta final 20, véspera 0, menos de 3 dias 10).
**Bloco** (`tamanho_bloco`): o que falta da meta, em blocos iguais de até 40 min no ritmo dele
(`minutos_por_questao`: mediana com 20+ respostas + 0,5 min de correção; antes, o passo da prova;
sem ele, o padrão). Meta cumprida: bloco extra opcional de ~20 min (`tamanho_extra`, 5 a 15).
O tamanho vai em `extra.meta`; `extra.bloco` guarda meta, feitas antes, ritmo e tempo típico.
A cada resposta (`depois_da_resposta_fluxo`) volta `{feitas, n, fim, sinal}`: no fim do bloco a
tela oferece "Fim do bloco: ver o resumo" (e "mais uma"); **sinal** `pressa` (mediana das últimas
5 < 35% do tempo típico, teto 15 s; sem típico, 8 s) oferece encerrar e devolver as corridas;
`cansaco` (bloco com 12+ e as últimas 8 com 2,5 ou mais acertos abaixo do previsto) oferece
encerrar. **Próximo passo** (`proximo_passo`, no painel e no resultado): véspera → descanso;
falta meta → bloco do Fluxo; revisão vencida → revisão; ranqueadas do dia → avulsa; senão fim
(com bloco extra opcional). Começa com 1 item; cada `avancar` escolhe o próximo **na hora**, com
tudo o que acabou de acontecer:
1. Revisão, se for a vez (`vez_da_revisao`: 1/2 do bloco, 2/3 com a fila vencida ≥ bloco; abre
   com revisão só se a 1ª vencida for **importante** ou **pendência**). Importante e pendência
   voltam como a original; as outras, como irmã inédita (D-044). Tira da fila do FSRS do mesmo
   jeito que o modo `revisao`.
2. Senão, o assunto do topo do tutor recalculado (o espaçamento já conta a questão de agora há
   pouco) e, nele, uma inédita perto de 75% de acerto previsto (sorteio entre as 3 mais perto).
   Sem inédita do concurso e da banca no assunto, uma da **reserva** do mesmo assunto (outra
   banca ou outro formato, D-057) antes de passar ao próximo assunto.
3. Sem inédita em nenhum assunto: questões erradas há 3 dias ou mais.
Cada questão leva o **porquê** (`extra.porque`, mostrado em "Por que esta questão"), por exemplo
"Concordância: rende ~0,19 p.p. de aprovação por hora. Você acerta ~39% aqui…". Custo: ~6 ms
por escolha. Atalho no painel: **F**.

### 4.16 Foco, estatísticas e o que funciona para você (`foco.rs`, `rotina.rs`, `estatisticas.rs`, D-053/D-054, 1.1)
**Bloco de foco.** Pomodoro (tempo planejado; acaba sozinho) ou livre (o relógio sobe; descanso
= foco ÷ 5, de 3 a 20 min). Pausar abre uma pausa com o motivo declarado; "Me distraí" (D) conta
uma distração sem parar o relógio; "+5 min" estende o plano. Tempo de foco = fim − começo −
pausas. O relógio (`app/ui/js/lib/relogio.js`) segue entre as telas e manda pulso a cada 30 s;
ao abrir, um bloco sem pulso há mais de 3 min é fechado no último pulso (`fechado_sozinho`).
Cada bloco de estudo vira uma árvore (espécie pela disciplina; tamanho 1 a 5 pelos minutos de
foco: menos de 10, 25, 50, 90 e 90 ou mais, `rotina::tamanho_arvore`; abandonado = seca).

**Tempo de estudo** = união dos intervalos de foco (sem as pausas) e do tempo de cada questão
respondida (fim = instante da resposta, começo = fim − `ms`, com teto de 10 min; sem `ms`, 1 min).
Questões a até 3 min uma da outra formam um trecho só (ler o comentário também é estudo). Um mesmo
minuto conta uma vez. Trecho contínuo = um pedaço sem buraco dessa união; episódio = trechos a até
30 min um do outro; "dia com estudo" = 10 min ou mais. O dia acaba à meia-noite local; um bloco
que atravessa a meia-noite é cortado entre os dois dias.

**Relatório do período** (`relatorio_periodo`): dia, semana (seg–dom), mês, ano, últimos N dias
ou tudo. Traz estudo (total, dias, média, melhor dia, série por hora/dia/mês), partes do dia,
24 horas, dias da semana, rotina (começo e fim típicos = medianas, episódios por dia, trecho
típico, % do foco em trechos de 25 min ou mais), foco (blocos por estado, distrações por hora,
notas), pausas por motivo, questões (acerto, mediana do tempo, inéditas acima do esperado),
disciplinas, calma, bosque, rating no período (primeiro e último ponto, faixa) e o período
anterior; se o período ainda não acabou, a comparação é até o mesmo ponto.

**Descobertas** (`descobertas`): para cada resposta inédita, resíduo `r = y − p̂`, com `p̂` a
chance do modelo de conhecimento ANTES dela (`analise::previsoes`). Para cada grupo (madrugada,
manhã, tarde, noite; 0–30 min, 30–90 min, mais de 90 min de estudo seguido, mais de 3 h no dia;
com o Foco ligado, até 1 h depois de respirar/meditar, blocos com nota 4–5, respostas com menos
de 40% do tempo típico) compara a média do resíduo com a do resto. A diferença `d` vai para
`d·τ²/(τ² + se²)` (prior normal, τ = 5 p.p.; `se²` = Σ p̂(1 − p̂)/n² de cada lado), com
intervalo de 90% da posterior (desvio `√(τ²·se²/(τ² + se²))`, `rotina::efeito`); menos de 30
respostas = "medindo". Veredito "melhor"/"pior" só se o intervalo inteiro estiver de um lado do
zero; a sugestão de horário sai do melhor grupo de hora do dia. Semanas: horas de estudo × Δ
rating, Pearson com intervalo de 90% pelo z de Fisher (a partir de 6 semanas).

**Retrospectiva**: o relatório contado em cartões (tempo, melhor dia, mês mais forte, horário,
foco, o que interrompeu, questões, bosque, rating, "Para o próximo"). O Painel mostra "Como foi"
ontem / a semana (seg e ter) / o mês (dias 1–3) / o ano (1–7 de jan) uma vez, se houve estudo.

### 4.17 Qual concurso? (`analise.rs::comparar_concursos`, `spec.rs::sobreposicao`, D-056, 1.2)
A medida é por nó da taxonomia; por isso o mesmo atleta tem acerto previsto, chance e nota
provável em **todos** os concursos do banco, cada um com as regras do seu edital (Monte Carlo
de 2.000 provas, só com 10 medidas **nos assuntos daquele edital**, D-062). O **peso em comum** de duas provas é
Σ por nó de min(pa, pb), em que p é a fração dos pontos da prova naquele nó (o peso da
disciplina repartido entre os nós dela; `pontos_por_no`): 100% = mesmo conteúdo com o mesmo
peso. Por disciplina, `cobertura_por_disciplina` diz quanto dela cai em nós que o outro
concurso também cobra. Data oficial vencida há 1 dia ou mais vira `Horizonte.passou`: o plano
avisa e oferece o próximo concurso.

**Perfil novo (D-058, 1.3).** Sem concurso escolhido, a mesma tela abre sozinha como "Para qual
concurso você vai estudar?": prova com data primeiro, prova aplicada por último, e em cada cartão
`parecidos` (o peso em comum com cada um dos outros, listado a partir de 10%). Sem 10 medidas o
cartão mostra só o que já se sabe: questões para treinar, reserva de outras bancas, dias até a
prova.

### 4.13 Como uma partida termina (`sessao.rs::finalizar`)
Nota pela regra da banca com tudo o que foi entregue (em branco = em branco). Questões sem
resposta viram linhas em branco; as **omitidas** (antes da última tocada) contam como "não
sabia" se inéditas; as **não alcançadas** (depois dela) ficam só na nota (D-028). Partida pode
ser **descartada** e restaurada (D-027): sai de tudo, nada se apaga.

Descartar mostra antes o que sai (D-055). Partida **a sério** (`sessao::partida_seria`): 3
respostas ou mais e mediana de 15 s ou mais por questão. Descartar uma delas, ou o histórico
inteiro quando há alguma, abre um aviso com questões, acerto e tempo, e "Manter" é o botão
principal. O trabalho a sério que já está descartado aparece no Histórico e no Painel
(`painel.guardado`) com **Restaurar**, que traz todas de uma vez (`restaurar_sessoes`).

### 4.14 "Já vista" e o atleta tem volta (D-034)
Uma questão só fica "já vista" (deixa de contar no rating) quando o **gabarito apareceu** para
você. O que protege o perfil de ser "contaminado":
- **Pular** (sessões com gabarito na hora): passa adiante sem gravar nada; a pulada continua
  inédita e o gabarito dela não aparece nem depois de encerrar.
- **"Você leu a questão?"**: confirmar mais rápido do que `leitura_minima_ms` (palavras do
  enunciado + alternativas a 15/s, entre 1,5 s e 8 s; `banco.rs`) abre a pergunta ANTES do
  gabarito: "Pular sem contar" ou "Li, ver o gabarito". O relógio da questão (`ms`) só zera
  quando a questão muda (até a 0.3.1 zerava a cada clique e gravava só o último intervalo).
- **Não li** (devolver, `respostas.devolvida`): no resultado da partida, por questão ou todas;
  a resposta sai de todas as contas, a questão volta a ser inédita, o gabarito some da tela e
  do prompt. "Desfazer" traz de volta. Só em partida encerrada. Confia no atleta (a tela avisa
  que devolver o que leu engana só o próprio rating).
- **Excluir para sempre** (só partida descartada): some partida, respostas, correções e pontos
  do gráfico; das questões com gabarito visto fica só a marca em `vistas_guardadas` (sem
  resposta, sem nota), a não ser que você diga "não li". Antes, cópia do banco em `backups/`.
- **Apagar usuário** (Configurações, digitando o nome): some tudo dele (também o
  `saida/desempenho-<id>-*.json`); questões e aulas ficam; reportes ficam sem dono (usuario 0),
  porque falam da questão e podem segurar uma suspensa. Antes, cópia do banco em `backups/`.

## 5. As telas e o que cada número quer dizer
| Tela | Número | De onde vem |
|---|---|---|
| Painel | "Próximo passo" (bloco, revisão, ranqueada ou fim), meta de hoje (Automática/15/30/45/60), "Hoje: x de N", pendências, "Agora rende mais" | 4.6, 4.15 (`proximo`); a meta fica no perfil (`config.meta_dia`, D-063) |
| Painel | Rating, faixa, ± | 4.3, modelo ranqueado |
| Painel | Chance hoje / dia da prova, 1º lugar, gabaritar, desfechos | 4.5 (modelo de conhecimento). Contam só as inéditas nos assuntos do edital (`medida_do_concurso`, D-062). Com < 10 mostra "—" e "medindo X de 30"; com < 30, ou com mais de 10% da prova em disciplinas sem nenhuma resposta, fica apagado e com aviso que nomeia essas disciplinas (D-030, D-062) |
| Painel | Meta conservadora (vagas + cadastro, imediatas, portão, mínimo da redação) | 4.14 |
| Painel | Redação: chance de passar no mínimo | 4.14 |
| Painel | "Responder ou deixar em branco?" (só onde a errada desconta) | 4.14 |
| Painel | Nota provável e histograma | quantis do Monte Carlo |
| Painel | Plano de hoje | 4.12 |
| Painel | Onde o estudo rende mais (top 8 do tutor, "+0,27 p.p./h") | 4.6 (`tutor`) |
| Painel | Mapa do edital | domínio por assunto; cinza = ainda não medido (σ > 0,9 ou menos de 10 medidas), sem medalha por disciplina (D-058) |
| Painel | "ainda não medido" nas linhas do tutor; primeiros passos; "Tempo da prova" até haver tempo medido | D-058 |
| Painel | Inéditas p/ você, "N da mesma banca", "+N de outras bancas" | 4.7 (pool e reserva, D-043/D-057) |
| Painel | Revisão, "Você sabe o que sabe?", Armadilhas, auditoria | 4.9, 4.10, 4.11, 4.1 |
| Painel | "N questões feitas a sério estão fora das contas" (Restaurar) | 4.13, D-055 (`guardado`) |
| Painel | Aviso "A prova de … já passou" no plano | 4.17 (`horizonte.passou`) |
| Histórico | "Trabalho fora das contas"; aviso antes de descartar o que foi a sério | 4.13, D-055 (`peso_das_partidas`) |
| Concursos ("Comparar") | Você acerta, chance, nota provável, inéditas, peso em comum com o ativo | 4.17 (`comparar_concursos`) |
| Concursos (perfil novo) | "Para qual concurso você vai estudar?", questões para treinar, "+N de outras bancas", "O mesmo estudo serve também para" | 4.17, D-058 (`parecidos`) |
| Sessão (Fluxo) | chip "outra banca · <concurso>" | D-057 (`de_outra_banca`) |
| Sessão | "previsto 53%" | chance do modelo antes de responder |
| Sessão (Fluxo) | "Por que esta questão", contador "5 / 8", "bloco de 8", "Fim do bloco", avisos de pressa e cansaço | 4.15 (`extra.porque`, `extra.meta`, `bloco` na resposta) |
| Sessão | chip e caixa "pendência" (virou, continua, quitada) | 4.9 (`pendencia` na resposta, D-063) |
| Revisão | Pendências: total, motivos, quando volta, Estudar | 4.9 (`pendencias`, D-063) |
| Resultado (Fluxo) | Próximo passo; "N ficaram pendentes" | 4.15 (`proximo_passo`) |
| Foco | Estudo (Pomodoro ou livre, pausas com motivo, distrações, +5 min, nota), Bosque, Respiração contada (1→N inspirando, N→1 soltando, pontos segurando), Meditação; "Hoje" com meta e 7 dias; "O que a ciência diz" com fontes | `foco.js`, `lib/relogio.js`; tabela `foco_blocos`, API `foco_*`, `resumo_foco`, `bosque` (D-052, D-053) |
| Todas | Chip do relógio no topo (foco, pausa, intervalo) | `relogio.chip` (D-053) |
| Estatísticas | Rating do período, resumo, cifras, série, hora do dia, rotina, calendário, foco, pausas, questões, disciplinas, calma sem placar, bosque | 4.16 (`relatorio`) |
| Estatísticas | "O que funciona para você": p.p. acima do esperado com intervalo de 90% e veredito; horas × rating | 4.16 (`descobertas`) |
| Painel / Estatísticas | Retrospectiva e "Como foi" | 4.16 |
| Todas | Paleta de comandos (Ctrl+K) e atalhos (?) | `app.js`, D-051 |
| Sessão | +12/−9 | rating antes/depois (avulsa e por matéria); antes dele, o delta da matéria da questão (D-059) |
| Sessão (treino, caderno, pontos fracos) | "N respondidas", sem barra | lista aberta: pare quando quiser (D-059) |
| Resultado (lista aberta) | só as feitas; "N da lista ficaram para depois" | D-059 |
| Resultado | nota, desempenho da partida, não alcançadas | 4.13 |

## 6. A IA do estudante
- **Dois jeitos (D-040)**: IA gratuita no navegador (`ModoIa::Chat`: o prompt leva a questão, o
  texto da aula ou o resumo do desempenho, e a aula acontece na conversa) ou Claude Code na pasta
  (`ModoIa::Code`). Escolha em `usuarios.config.ia`, na tela IA e pasta, ou pelo botão "IA: … · trocar" ao lado de cada prompt (troca e copia de uma vez; D-041). Prompt de continuar aula e
  de treinador leva o bloco `DIDATICA` (iniciante total, sigla sempre explicada, repetir é bom).
- **Prompt de estudo de uma questão (D-060)**: `prompts.rs::contexto_estudo` lê a última resposta
  válida, o modelo de conhecimento no nó, o passo da prova e a armadilha, e escolhe o caminho:
  antes de responder (dicas em escada, sem gabarito), errou/branco/chute (perguntar como pensou,
  ensinar o que falta, variação conferida, explicar de volta, voltar ao Summa), dúvida, certeza
  (curto), discursiva. Nível: não medido (σ > 0,9), fraco (p < 50%), médio (< 75%), forte.
  Claude Code oferece aula em HTML só no erro em assunto fraco/não medido. Ajuda antes de
  responder numa ranqueada: `marcar_ajuda` → `sessoes.extra.ajudadas`; a resposta não conta e é gravada com modo `ajuda`
  (evidência escolhida, D-059).
- **Pacote inicial (D-039)**: o instalador traz `semente/` (banco só de conteúdo, aulas, imagens
  usadas, specs). Pasta nova nasce com ele (`Banco::abrir` → `semente::plantar`); quem já tem
  banco traz o que falta (`mesclar_semente`, só `INSERT OR IGNORE`). Gerado na publicação com
  `summa gerar-semente`, a partir da semente anterior + `importar-orbita` (nunca da pasta do atleta).
  **Correções (D-061)**: `gerar` grava `correcoes.json` (por questão/texto que mudou desde a semente
  anterior, o sha256 das versões antigas); `Banco::abrir` chama `aplicar_correcoes`, que reescreve
  enunciado, alternativas, comentário e texto de apoio só onde o conteúdo local ainda é uma versão
  antiga (o que alguém editou fica); nunca id nem gabarito; uma vez por versão (`meta.correcoes_semente`).
- **Pasta do atleta**: `CLAUDE.md` + `FORMATOS.md` + 6 habilidades em `.claude/skills/`
  (treinador, gerar questões, corrigir, aula, novo concurso, dificuldade). O Summa atualiza esses arquivos
  sozinho enquanto o estudante não os editar (manifesto de hashes).
- **`summa.exe`** na pasta do atleta, copiado pelo app ao abrir (por conteúdo, desde D-031).
  Programa mais antigo que o banco **se recusa a abrir** (D-031): antes, um `summa.exe` velho
  ignorava as partidas descartadas e o relatório dizia rating 314 e 99,7% de eliminação.
- **Relatório** `saida/desempenho-<usuario>-<concurso>.json` (`summa desempenho`): `versao`,
  `como_ler` (lista de avisos de leitura), `horizonte`, `rating`, `previsao_hoje`,
  `previsao_dia_da_prova`, `projecao`, `valor_estudo`, `disciplinas` (domínio por assunto),
  `revisao`, `numeros` (`respondidas`, `medidas` = inéditas nos assuntos deste edital, `medidas_todas`, `previsao_mostrar`, `previsao_firme`, `sem_medida`, `auditoria`, `auditoria_dificuldade`), `metacognicao`,
  `armadilhas`, `erros_recentes` (com `marcou`, `correta`, `armadilha`, certeza, causa),
  `causas_do_erro`, `plano` (com `diagnostico` e, sem redação medida, a tarefa `redacao`),
  `estrategia_ce`, `historico_rating`. Em `previsao_hoje`: `meta`, `redacao`, `p_portao`.
- **Entrada**: a IA escreve JSON em `entrada/`; o app importa em até 5 s (move para
  `importados/` ou `com-erro/` com o motivo). O Summa **não chama IA** (D-012).
- **Dificuldade (D-046)**: `summa prompt-dificuldade --concurso X [--disciplina d] [--limite 25]`
  monta o lote (nós por peso na prova, oficiais primeiro, régua do nó); a IA devolve o pacote
  `dificuldades` (FORMATOS 3b); `summa dificuldades --concurso X [--usuario 1]` mostra a
  cobertura por disciplina e a auditoria.

## 7. Números do banco em 30/11/2026 (para dimensionar)
6.585 questões (2.926 oficiais, 3.103 de professor, 556 de IA), 67 provas, 4 concursos
(Transpetro 2026 com prova em 06/12/2026, BB Escriturário, Caixa TBN, INSS Técnico), 248 nós
de taxonomia. Dificuldade a priori `b0`: média −0,01, desvio **0,17**; 80% exatamente 0.
Nenhuma questão ainda tem `distratores`.

## 8. Limitações conhecidas (resumo; análise em [`pesquisa/AVALIACAO.md`](pesquisa/AVALIACAO.md))
1. Dificuldade dos itens quase plana: a TRI vira, na prática, proporção de acerto com prior.
   Desde a 0.7.0 a IA pode classificar as questões (D-046); a auditoria diz se isso ajuda.
2. Calibração empírica dos itens (`b`, `b_n`) ainda não existe; com um usuário só, não há como.
3. Incidência com amostra pequena; desde a 0.7.0 a incerteza entra na previsão (Dirichlet, D-047).
4. ~~Revisão FSRS repete a mesma questão~~ resolvido na 0.6.0 (questão irmã, D-044).
5. ~~A ranqueada só usa questões do próprio concurso~~ resolvido na 0.6.0 (pool por nó, D-043).
6. Tempo de resposta (`ms`) vira ritmo na tela e no relatório (D-045), mas ainda não entra no
   modelo de conhecimento (acertar devagar conta igual a acertar rápido).

## 9. Glossário
| Termo | Quer dizer |
|---|---|
| logit | escala da TRI; +1 logit ≈ passar de 50% para 73% de saber |
| θ (teta) | habilidade; `b` dificuldade; `c` acaso |
| σ (sigma) | desvio (incerteza) da habilidade; também a função logística σ(x) = 1/(1+e^−x) |
| Kalman | filtro bayesiano que atualiza média e incerteza a cada observação |
| prequencial | prever antes de ver a resposta e só depois aprender; a auditoria honesta |
| Brier | erro quadrático médio da probabilidade prevista (0,25 = chutar 50%) |
| FSRS: S, D, R | estabilidade (dias até 90% de lembrança), dificuldade (1–10), chance de lembrar |
| inédita / medida | 1ª resposta do atleta àquela questão; só ela mede habilidade |
| omitida / não alcançada | em branco antes / depois da última questão tocada no simulado |
| distrator / armadilha | alternativa errada / o equívoco que leva a ela |
| régua "ancoras-1" | protocolo de dificuldade pela IA: nível 1–5 com a chance de acerto do candidato médio em cada nível (D-046) |
| auditoria pareada | refazer a mesma história duas vezes, com e sem uma informação, e comparar o erro das previsões resposta a resposta |
| Dirichlet | sorteio de proporções que somam 1 (a mistura de assuntos de uma prova) em torno de uma média; κ (capa) diz o quanto elas variam: quanto maior, menos variação |
