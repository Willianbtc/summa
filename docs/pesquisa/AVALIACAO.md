---
resumo: Avaliação crítica do Summa em 30/11/2026 (código, matemática, dados reais do banco e experiência do atleta). O que está bom, os defeitos achados e corrigidos (D-028 a D-031), os problemas abertos em ordem de impacto na nota, o que NÃO vale fazer e a fila recomendada de trabalho.
---

# Avaliação crítica do Summa (30/11/2026)

> Método: li o motor e o núcleo inteiros, rodei os 45 testes, gerei o relatório do atleta com
> o `summa.exe` da pasta e com a versão nova, consultei o banco **só para leitura**
> (distribuição de dificuldade, origens, sessões) e testei as telas no navegador com uma pasta
> de teste. Critério de julgamento: **o que muda a nota do atleta na prova**, depois o que muda
> a honestidade dos números, depois o resto. Guia do funcionamento: [`../COMO-FUNCIONA.md`](../COMO-FUNCIONA.md).

## 1. Veredito
A arquitetura é boa e a ciência escolhida é a certa: TRI + Kalman em camadas, rating
conservador sem mecânica de vício, Monte Carlo pela regra real da banca, FSRS-6 com dia D,
valor do estudo com números aleatórios comuns. Os testes de recuperação de parâmetros passam com
folga. **O gargalo não é algoritmo, é dado e honestidade na borda**: (1) as dificuldades das
questões são quase todas iguais, então a TRI não consegue distinguir acerto fácil de difícil;
(2) o modelo mostrava números (53% de chance, "pontos fracos") antes de ter medido qualquer
coisa; (3) duas falhas de robustez faziam o atleta e a IA verem números errados. As três foram
atacadas hoje; a primeira só se resolve com dados (seção 4.1).

## 2. O que está muito bom (manter)
| Parte | Por quê |
|---|---|
| Motor sem E/S, um replay de tudo a cada painel | auditável, testável, sem estado escondido; mudar a matemática corrige o passado |
| Três camadas (geral → disciplina → nó) | transferência entre assuntos de graça, sem precisar de mapa de pré-requisitos |
| Dois modelos (conhecimento × ranqueado) | rating justo sem jogar fora o treino |
| θ − 1σ e régua fixa | o rating não sobe por sorte e não depende de quantas pessoas jogam |
| Monte Carlo com a função de correção da prova | o que se prevê é exatamente o que se corrige |
| `ordenar_por_valor` em qualquer filtro (D-026) | o algoritmo vale até no treino "só oficiais" |
| Descartar partida (D-027) e detector de mudança de nível | erro de uso não destrói o histórico; melhora real aparece em dias |
| Data fictícia conservadora | sem data, prepara cedo |
| A IA é do estudante (D-012) | funciona com qualquer IA, sem chave, e a IA lê um relatório estruturado |

## 3. Defeitos achados e corrigidos hoje
| # | Defeito | Evidência | Correção |
|---|---|---|---|
| D-028 | **Questão não alcançada contava como "não sabia".** Ao entregar um simulado, toda questão sem resposta virava erro de conhecimento (peso 0,7), mesmo as que o atleta nunca abriu | foi o que derrubou o rating de 817 para 314 em 29/11 (D-027 só remediou descartando) | Regra da psicometria: **omitida** (em branco antes da última questão tocada) conta; **não alcançada** (depois dela) fica só na nota da partida, fora dos modelos, da revisão e do "já vista" (volta a ser inédita). Visão `respostas_nao_alcancadas` (esquema 5), marcas refeitas na migração, aviso no resultado. Lord 1980; Ludlow & O'Leary 1999 |
| D-028 | **Auditoria do modelo inflada.** O Brier prequencial incluía questões repetidas, que o atleta acerta de memória | a auditoria é a prova de que o modelo presta; não pode medir memória do gabarito | só respostas inéditas entram na auditoria. `VERSAO_MODELO` 3 |
| D-031 | **`summa.exe` velho lendo banco novo, em silêncio.** A cópia da pasta do atleta era de 29/11 (v0.1); o banco já estava no esquema 4 | o relatório para a IA dizia 127 respostas, rating 314, chance 0% e 99,7% de eliminação; a versão nova, com o mesmo banco, vê as 4 respostas válidas e rating 817 (em classificação) | programa mais antigo que o banco **se recusa a abrir** e diz como resolver (antes de tocar em qualquer arquivo); o app copia o `summa.exe` por **conteúdo**, não por tamanho; `summa versao`; o relatório traz `versao` |
| D-030 | **Número sem medida exibido como medida.** Com 0 respostas o painel mostrava "53% de chance" e a nota provável; com 4 respostas, 36% | com quase nada medido o número é o prior do "candidato médio", não o atleta | < 10 inéditas: "—" e "medindo X de 30"; < 30: apagado com aviso. Plano do dia começa por **simulado diagnóstico** abaixo de 40 medidas; "pontos fracos" vira "onde a nota mais rende" até haver medida; o relatório da IA ganha `numeros.medidas` e avisos em `como_ler` |
| D-029 | **O erro não dizia por que.** O Summa sabia a alternativa marcada e jogava fora; o relatório da IA não trazia nem a letra | — | **Armadilhas**: campo `distratores` (equívoco de cada alternativa errada), "a armadilha em que você caiu" depois de errar, card de armadilhas recorrentes, `erros_recentes` com `marcou`/`correta`/`armadilha`. Habilidade de gerar questões passa a escrever `distratores` e dificuldade de verdade. Análise de distratores: Gierl, Bulut, Guo & Zhang 2017 |

## 4. Problemas abertos, em ordem de impacto na nota

### 4.1 A dificuldade das questões é quase plana (impacto: alto · esforço: médio a alto)
- **Situação (03/12, D-046):** caminho 2 feito: a IA classifica com a régua "ancoras-1", a classificação entra no cálculo e a auditoria pareada diz se ajuda. Primeiro lote (25 de Matemática da Transpetro) num banco de cópia: veredito "medindo" (só 4 respostas nas classificadas). Falta classificar mais e esperar 30+ respostas para o veredito.
- **Medido:** 6.388 das 6.585 questões têm `b0`; média −0,01, desvio **0,17 logit**, 80%
  exatamente 0. Rótulos: 2.797 de 2.926 oficiais são "media"; todas as 3.103 de professor também.
- **Consequência:** o modelo trata quase toda questão como média. "Acertar difícil vale mais"
  quase não acontece; a seleção da ranqueada pela dificuldade-alvo de 65% é, na prática, sorteio;
  o encaixe na dificuldade de `ordenar_por_valor` quase não ordena nada.
- **Por que não se calibra com os dados do atleta:** com um usuário, cada questão é respondida
  uma vez; dificuldade e habilidade no nó não se separam.
- **Caminhos, do mais barato ao mais forte:**
  1. **Rótulo honesto nas questões novas** (feito hoje na habilidade de gerar questões).
  2. **Classificação de dificuldade pela IA com protocolo** (comparar com 3 oficiais âncora do
     mesmo nó; escala de 5 pontos → b = −1,2…+1,2), registrada como `b0` com `vb` maior. Barato
     por lote; validar contra o acerto real quando houver.
  3. **Calibração populacional**: o site Órbita tem visitantes; somar as 1ªs respostas anônimas
     por questão e calibrar por máxima verossimilhança conjunta com prior hierárquico por nó
     (o roteiro F2 já prevê). É o único caminho que dá dificuldade de verdade.
- **Decisão sugerida:** 1 já; 2 como experimento num assunto (Matemática Financeira) com
  auditoria; 3 quando o site tiver volume.

### 4.2 A revisão repete a MESMA questão (impacto: alto · esforço: médio)
- FSRS por questão é ótimo para cartão de memória; em concurso o objetivo é **transferir** para
  questões novas do mesmo conceito. Rever a mesma questão vira, com o tempo, memória do
  gabarito.
- **Evidência:** a prática de recuperação transfere, mas transfere mais quando a recuperação
  varia (Butler 2010; metanálise de Pan & Rickard 2018).
- **Proposta:** quando uma questão vence, servir uma **questão irmã inédita** do mesmo nó e da
  mesma armadilha (se houver), e a original só se não houver irmã ou se foi erro com certeza.
  O FSRS continua decidindo **quando**; a escolha de **qual** questão muda.

### 4.3 O banco de cada concurso é uma ilha (impacto: alto para Transpetro · esforço: baixo)
- A ranqueada, o treino e o sob medida só usam questões cujo `concurso` é o concurso ativo. A
  Transpetro tem 826 questões; BB e Caixa (mesma banca, Cesgranrio) têm 1.900, muitas de LP,
  Matemática e Informática nos mesmos nós da taxonomia.
- **Proposta:** pool por **nó**: questão de outro concurso entra quando o taxon está no mapa da
  spec e a banca é a mesma (ou o atleta aceita qualquer banca). O modelo já mede por nó (D-005);
  falta só a seleção. Bom ganho de inéditas para o treino, custo pequeno.

### 4.4 Incidência sem incerteza (impacto: médio · esforço: médio)
**Situação (03/12, D-047):** Dirichlet na previsão feita (κ = provas no histórico × questões da disciplina; campo `historico_provas` na spec, padrão 3). Falta o `summa incidencia` (portar o script).
Detalhado em [`INCIDENCIA.md`](INCIDENCIA.md) §4b: sortear a composição de uma Dirichlet
(concentração = tamanho da amostra) em cada prova simulada. A chance de aprovação fica mais
larga quando a banca é pouco conhecida. Falta também portar o script de incidência para
`summa incidencia` (F1c).

### 4.5 Certo/errado (Cebraspe, INSS) (impacto: alto no INSS · esforço: médio) — **feito em D-032**
O Monte Carlo usa β = 0,6 fixo (chance de deixar em branco quando não sabe). Com errada valendo
−1, a decisão ótima é responder quando a chance de acertar passa de 50%, e o atleta só sabe a
própria chance pela certeza declarada. **Proposta:** calibrar a certeza do atleta (acerto
observado por nível) e simular a estratégia "responder se certeza ≥ k", escolhendo o k que
maximiza a nota esperada. Já está no roteiro F2; deve vir antes do INSS.

### 4.6 Tempo de resposta não entra em nada (impacto: médio · esforço: baixo a médio)
`ms` é gravado em toda resposta. Usos imediatos e baratos: **ritmo do simulado** (orçamento por
bloco, alerta quando o atleta está atrás do relógio), **custo de tempo por assunto** (pontos por
minuto) e, mais tarde, modelo conjunto de acerto e tempo (van der Linden 2007). O primeiro uso
ajuda a reduzir questões não alcançadas, que custam nota de verdade.

### 4.7 "Pontos por hora", não "pontos por meio logit" (impacto: médio · esforço: médio)
O valor do estudo supõe que meio logit custa o mesmo em todo assunto. Não custa: crase sobe
rápido, contabilidade devagar. Medir a velocidade de melhora por nó (inclinação do θ do nó por
hora de prática) e dividir o ganho pelo custo. Já está no roteiro (F2, "pontos por hora").

**Feito em parte na 1.0 (D-049, 06/12/2026): o tutor.** Pontos (e chance de aprovação) por hora
com curva de aprendizagem saturante por assunto, lote ótimo, espaçamento, o tempo do atleta por
questão em cada disciplina e o valor do ponto do Monte Carlo. Validado num laboratório de atletas
sintéticos com modelo de aprendizagem diferente: empata com o oráculo e ganha do sorteio pelo
edital (+0,8 a +1,0 questão em 60), da ordem antiga (+0,8 a +0,9) e de "pontos fracos" (+12).
**Falta:** a velocidade de aprender ainda é suposição igual para todos os assuntos. Medir por
atleta e assunto quando houver 200+ respostas por assunto (o laboratório diz que a ordem resiste
a γ errado, mas o "p.p. por hora" absoluto depende dele) e fazer o backtest com dados reais.

### 4.8 Robustez e distribuição (impacto: alto quando falha · esforço: baixo)
- O app instalado no PC do atleta ainda é a 0.1.0 (29/11); o banco já foi aberto por versões
  novas. A atualização automática existe (D-023) e precisa ser aceita na tela.
- Falta **CI** com `cargo test` a cada push (roteiro F5) e um passo de checagem pós-publicação
  ("o `summa.exe` da pasta é o da versão publicada?").

### 4.9 Regras do edital que ainda não entram na previsão (impacto: alto no BB e no INSS · esforço: médio)
Pergunta do dono (30/11/2026): "cada concurso tem as suas regras; o cálculo tem de ser específico
para cada um". A arquitetura já é essa: **um motor, regras na spec** (princípio 3); o Monte Carlo
usa a mesma função de correção da partida (`regras.rs`), com pontuação, formato, pesos, blocos,
mínimos e eliminatórias de cada concurso. Lacunas medidas no código e nas specs:
1. **[feito, D-032] Redação fora da chance de aprovação.** A spec do BB tem redação (elimina e soma), mas
   `previsao.rs` nunca chama `aplicar_redacao`: a chance do BB ignora o risco de eliminação na
   redação. Proposta: nota da redação como variável do Monte Carlo (prior pela rubrica; depois,
   as notas das redações corrigidas do atleta, com incerteza).
2. **[feito na previsão, D-032; a medida continua lendo o branco como "não sabia" com peso 0,7, o que é coerente com "sabe ou chuta"] Certo/errado tratado como múltipla escolha na medida.** No Cebraspe, deixar em branco é
   estratégia (errada anula certa), mas o modelo lê o branco como "não sabia" igual à Cesgranrio,
   e a previsão usa β = 0,6 fixo. Proposta: peso do branco por formato e o limiar ótimo pela
   certeza calibrada (4.5).
3. **Corte único.** A classificação real é por localidade, cota e desempate (BB por
   macro/microrregião, INSS por gerência). Proposta: `classificacao` com listas (ampla, cotas)
   e corte por localidade escolhida pelo atleta.
4. **Outras etapas** (títulos, TAF, perícia, heteroidentificação): fora do escopo da objetiva;
   só registrar na spec para a tela avisar.

## 5. O que eu NÃO recomendo agora (e por quê)
| Ideia | Por que não |
|---|---|
| Deep Knowledge Tracing / redes neurais | precisa de milhares de alunos; com um atleta, piora a auditoria |
| TRI 2PL (discriminação por item) | precisa de centenas de respostas por item |
| Thompson sampling na escolha da questão | ganho marginal sobre a regra de valor atual; mais difícil de explicar |
| Mapa manual de pré-requisitos | as camadas disciplina/geral já fazem a transferência; mapa manual envelhece |
| Gamificação (sequências, bônus, metas diárias com prêmio) | viola o princípio 2 da Visão; mede engajamento, não habilidade |
| Covariância completa no Kalman | a aproximação diagonal recupera θ com correlação > 0,93; ganho pequeno |

## 6. Fila recomendada
| Ordem | Trabalho | Esforço | Por quê agora |
|---|---|---|---|
| ~~1~~ | ~~Pool por nó entre concursos da mesma banca (4.3)~~ | feito (D-043, 0.6.0) | Transpetro: 835 → 1.417 inéditas |
| ~~2~~ | ~~Ritmo do simulado: orçamento e alerta (4.6)~~ | feito (D-045, 0.6.0) | falta: ritmo no modelo de conhecimento (acerto lento ≠ acerto rápido) |
| ~~3~~ | ~~Limiar ótimo no certo/errado (4.5)~~ | feito (D-032) | falta medir com as respostas reais do INSS |
| ~~4~~ | ~~Revisão com questão irmã (4.2)~~ | feito (D-044, 0.6.0) | falta medir: acerto na irmã × acerto na original |
| ~~5~~ | ~~Dificuldade pela IA com protocolo, experimento num assunto (4.1, caminho 2)~~ | feito (D-046) | falta o veredito da auditoria: 30+ respostas a questões classificadas |
| 6 | ~~Dirichlet na incidência~~ (feito, D-047) + `summa incidencia` (4.4) | baixo | falta portar o script de incidência para a linha de comando |
| ~~7~~ | ~~Pontos por hora (4.7)~~ | feito em parte (D-049, 1.0: tutor + Fluxo) | falta medir a velocidade de aprender por atleta e assunto; backtest |
| 8 | Calibração populacional pelo site (4.1, caminho 3) | alto | o salto de qualidade da medida |
| ~~1b~~ | ~~Redação no Monte Carlo e certo/errado como estratégia (4.9)~~ | feito (D-032, D-033) | specs conferidas nos editais; 2 de 4 tinham erro de regra |
| 1c | Corrigir as specs do site Órbita (INSS anuladas; Caixa mínimos, zero e redação) | baixo | quem baixa do site recebe a regra errada |
| — | ~~CI com testes~~ (feito na 0.6.0); checagem pós-publicação (4.8) | baixo | fazer junto da próxima versão |

## 7. Perguntas abertas para testar com os dados
- Questões de IA com `distratores` produzem armadilhas recorrentes? Quantas se repetem depois de
  uma aula sobre elas (o erro some ou só muda de roupa)?
- A dificuldade estimada pela IA prevê o acerto real melhor que "tudo média"? (Brier prequencial
  antes × depois, só inéditas.)
- Com o pool por nó, a auditoria do modelo piora (questões de outro concurso são diferentes) ou
  fica igual?

## Referências desta avaliação
Butler (2010) *JEP:LMC* 36(5) · Gierl, Bulut, Guo & Zhang (2017) *Rev. Educ. Res.* 87(6) ·
Lord (1980) *Applications of IRT to Practical Testing Problems* · Ludlow & O'Leary (1999)
*Educ. Psychol. Meas.* 59(4) · Pan & Rickard (2018) *Psychol. Bull.* 144(7) · van der Linden
(2007) *Psychometrika* 72(3).
