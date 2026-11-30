# A ciência por trás do Summa (pesquisa viva)

Cada recurso do Summa responde a uma pergunta: **o que, segundo a melhor evidência, aumenta a
nota de quem estuda por questões?** Nível de evidência: **forte** (metanálises, muitos estudos
replicados), **moderada** (vários estudos, efeito consistente), **fraca/experimento** (plausível,
pouca prova — o Summa testa com os seus próprios dados).

## 1. Aprender com questões
| Princípio | Evidência | No Summa |
|---|---|---|
| **Prática de recuperação** (testar-se vence reler) | forte — Roediger & Karpicke 2006; Karpicke & Roediger 2008 (*Science*); Rowland 2014 (metanálise); Adesope et al. 2017; Dunlosky et al. 2013 (utilidade alta) | o produto inteiro é questão; teoria só como apoio |
| **Espaçamento** | forte — Cepeda et al. 2006 (metanálise); Cepeda et al. 2008: intervalo ótimo ≈ 10–20% do tempo até a prova | FSRS-6 por questão; dia D puxa revisões para 2 dias antes |
| **Intercalação** (misturar assuntos) | moderada/forte em matemática — Rohrer & Taylor 2007; Brunmair & Richter 2019 (metanálise) | avulsa sorteia pela composição do edital; pontos fracos alterna 4 assuntos |
| **Dificuldade desejável** | moderada — Bjork 1994; Wilson et al. 2019 (*Nat. Commun.*, regra dos ~85%) | dificuldade-alvo: 75% no treino, ~65% na medida, 85–90% na revisão |
| **Feedback imediato com explicação** | forte — Hattie & Timperley 2007; Butler, Karpicke & Roediger 2008 | gabarito + comentário + base logo após responder (exceto simulado) |
| **Hipercorreção** (erro com certeza é corrigido melhor, se revisto) | moderada — Butterfield & Metcalfe 2001 | certeza em toda questão; erro com certeza vira prioridade e alvo de 95% |
| **Pré-teste** (tentar antes de aprender) | moderada — Kornell, Hays & Bjork 2009; Richland et al. 2009 | "Estudar com a IA" antes de responder não revela o gabarito |
| **Autoexplicação e ensinar** | moderada — Chi et al. 1994; Fiorella & Mayer 2013 | habilidade `summa-aula` termina com "explique de volta" |
| **Prática deliberada** (fraqueza específica + feedback) | moderada — Ericsson et al. 1993 | valor do estudo escolhe o assunto que mais mexe na aprovação |
| **Causa do erro** | experimento (didática clássica) | 7 causas tipadas; a IA treinadora lê e prescreve remédio diferente |
| **Análise de distratores** (o equívoco por trás da alternativa errada) | moderada — Gierl, Bulut, Guo & Zhang 2017 (revisão) | campo `distratores`; "a armadilha em que você caiu"; armadilhas recorrentes no painel e no relatório (D-029) |
| **Transferência** (rever com questão nova do mesmo conceito) | moderada — Butler 2010; Pan & Rickard 2018 (metanálise) | roteiro: revisão com questão irmã (AVALIACAO 4.2) |

## 2. Medida (psicometria)
- **Teoria de Resposta ao Item** (Rasch 1960; Birnbaum 1968; Lord 1980): probabilidade de acerto como função de habilidade − dificuldade, com acaso. É o mesmo tipo de modelo do ENEM.
- **Estimação on-line bayesiana** (Kalman estendido ≈ Glicko; Glickman 1999): média + incerteza por camada; esquecimento como variância crescente.
- **Elo para sistemas adaptativos** (Klinkenberg et al. 2011; Pelánek 2016): mostrou que dá para estimar pessoas e itens ao mesmo tempo em prática adaptativa.
- **Seleção adaptativa** (CAT; van der Linden & Glas 2000): na medida, a questão mais informativa é a de acerto previsto um pouco acima de 50% (por causa do chute); no aprendizado, um pouco mais fácil (85% rule).
- **Avaliação prequencial** (Dawid 1984) e **Brier** (1950): o modelo prevê antes de ver a resposta e é auditado na tela (só com respostas inéditas, D-028).
- **Omitidas × não alcançadas** (Lord 1980; Ludlow & O'Leary 1999): em branco no meio da prova é sinal de não saber; em branco depois do ponto onde a pessoa parou não diz nada e é tratada como não aplicada (D-028).
- Alternativas estudadas para o futuro: Knowledge Tracing bayesiano (Corbett & Anderson 1994), Deep Knowledge Tracing (Piech et al. 2015) e modelos de fatores (PFA). Critério de troca: só se a auditoria prequencial melhorar nos dados reais.

## 3. Previsão e decisão
- **Monte Carlo do edital**: sorteia a prova (assuntos pela mistura plano × histórico, dificuldade dos itens e da prova) e a habilidade dentro da incerteza; aplica a regra da banca. Produz 4 desfechos, 1º lugar, gabaritar, faixa de nota.
- **Valor do estudo**: diferença de chance com o assunto ½ logit melhor, com números aleatórios comuns (variância da diferença quase zero). É uma forma de *valor da informação/decisão*.
- **Certo/errado (Cebraspe)**: com errada valendo −1, responder só compensa se a chance de acerto passar de 50%. O Summa calcula a **regra pessoal** pela calibração da certeza (acerto observado em chute, dúvida e certeza) e a simulação aplica essa regra, sorteando o nível de certeza dado o acerto: a ideia de detecção de sinal aplicada à confiança (Maniscalco & Lau 2012) (D-032).
- **Redação e portões do edital**: a nota da redação é sorteada do nível estimado do atleta (cada redação corrigida atualiza a estimativa) e portões intermediários (ex.: Transpetro, Específicos) barram na simulação como na prova (D-032).
- **Meta conservadora**: o corte é incerto até o resultado; a meta é o quantil de 90% do corte estimado.
- **Projeção para o dia da prova**: ritmo de melhora com encolhimento bayesiano para zero e retorno decrescente; sempre rotulada como projeção.

## 4. Memória (FSRS)
- Curva de esquecimento (Ebbinghaus 1885; replicação de Murre & Dros 2015) → modelos modernos de memória: **FSRS** (Ye, Su & Cao 2022; FSRS-6 do projeto open-spaced-repetition, o algoritmo de revisão espaçada mais bem avaliado em benchmarks públicos de milhões de revisões).
- Parâmetros padrão por enquanto; otimizar por usuário com 400+ revisões (roteiro).

## 5. Desempenho no dia
| Tema | Evidência | No Summa |
|---|---|---|
| **Sono** consolida memória | forte — Diekelmann & Born 2010; Walker 2017 | véspera = descanso no plano; nada de virar a noite |
| **Simular em condição de prova** (contexto, horário, duração) | moderada — Smith & Vela 2001 (metanálise de memória dependente de contexto) | simulado com relógio da prova; curva de cansaço medida |
| **Ansiedade de prova**: escrever as preocupações antes | moderada — Ramirez & Beilock 2011 (*Science*) | roteiro: rotina pré-prova guiada |
| **Reavaliar a ativação** ("o coração acelerado é energia") | moderada — Jamieson et al. 2010 | roteiro: mensagem antes do simulado |
| **Respiração lenta / suspiro cíclico** | moderada — Balban et al. 2023 (*Cell Rep. Med.*) | tela Foco |
| **Meditação de atenção** | moderada — Tang, Hölzel & Posner 2015 | tela Foco |
| **Blocos de foco com pausa** (Pomodoro, ciclos de 90 min) | fraca/experimento (Cirillo 2006; ciclo ultradiano de Kleitman é evidência fraca acordado) | tela Foco; o Summa pode medir acerto × minuto do bloco nos seus dados |

## 6. Engenharia reversa da banca (o "hack" legítimo)
1. **Dossiê da banca**: só questões oficiais; por assunto: frequência, verbos de comando, tipos de distrator (troca de palavra, exceção, prazo, sinal, inversão de sujeito), tamanho de texto. Gera a *assinatura* da banca.
2. **Questões contra os seus erros**: a IA lê `erros_recentes` + causa e gera distratores que exploram exatamente a sua armadilha.
3. **Âncoras**: em todo simulado inédito, algumas oficiais de dificuldade conhecida equalizam o nível das inéditas (roteiro).
4. **Composição real**: a prova é sorteada pela mistura plano do edital × histórico da banca (`peso_historico`).

## 7. Perguntas abertas (experimentos com os próprios dados)
- O limiar ótimo de chute no Cebraspe para *você* (a partir da sua calibração) aumenta a nota esperada? Quanto?
- Qual intervalo de revisão a véspera tolera sem perder retenção no dia?
- Revisar errada no mesmo dia (curto prazo do FSRS-6) ajuda ou só infla a sensação de domínio?
- Questões de IA no nível "acima da banca" transferem para a prova real? (Comparar desempenho em oficiais inéditas antes/depois de blocos de IA.)
- Curva de cansaço: a ordem de resolver os blocos por "acertos por minuto" melhora a nota no simulado?
- Projeto de **N-of-1**: alternar semanas com e sem um recurso e medir na auditoria do modelo.

## Referências (seleção)
Adesope, Trevisan & Sundararajan (2017) *Rev. Educ. Res.* · Balban et al. (2023) *Cell Rep. Med.* · Birnbaum (1968) · Bjork (1994) · Brier (1950) *Mon. Weather Rev.* · Butler (2010) *JEP:LMC* · Brunmair & Richter (2019) *Psychol. Bull.* · Butler, Karpicke & Roediger (2008) *JEP:LMC* · Butterfield & Metcalfe (2001) *JEP:LMC* · Cepeda et al. (2006) *Psychol. Bull.* · Cepeda et al. (2008) *Psychol. Sci.* · Chi et al. (1994) *Cogn. Sci.* · Corbett & Anderson (1994) *UMUAI* · Dawid (1984) *JRSS A* · Diekelmann & Born (2010) *Nat. Rev. Neurosci.* · Dunlosky et al. (2013) *PSPI* · Ebbinghaus (1885) · Ericsson, Krampe & Tesch-Römer (1993) *Psychol. Rev.* · Fiorella & Mayer (2013) *Contemp. Educ. Psychol.* · Gierl, Bulut, Guo & Zhang (2017) *Rev. Educ. Res.* · Glickman (1999) *Appl. Stat.* · Hattie & Timperley (2007) *Rev. Educ. Res.* · Herbrich, Minka & Graepel (2007) *NIPS* · Jamieson et al. (2010) *JESP* · Karpicke & Roediger (2008) *Science* · Klinkenberg, Straatemeier & van der Maas (2011) *Comput. Educ.* · Kornell, Hays & Bjork (2009) *JEP:LMC* · Lord (1980) · Maniscalco & Lau (2012) *Conscious. Cogn.* · Ludlow & O'Leary (1999) *Educ. Psychol. Meas.* · Murre & Dros (2015) *PLoS ONE* · Pan & Rickard (2018) *Psychol. Bull.* · Pelánek (2016) *Comput. Educ.* · Piech et al. (2015) *NeurIPS* · Ramirez & Beilock (2011) *Science* · Rasch (1960) · Richland, Kornell & Kao (2009) *JEP:Applied* · Roediger & Karpicke (2006) *Psychol. Sci.* · Rohrer & Taylor (2007) *Instr. Sci.* · Rowland (2014) *Psychol. Bull.* · Smith & Vela (2001) *Psychon. Bull. Rev.* · Tang, Hölzel & Posner (2015) *Nat. Rev. Neurosci.* · van der Linden & Glas (2000) · Walker (2017) · Wilson et al. (2019) *Nat. Commun.* · Ye, Su & Cao (2022) *KDD*.
