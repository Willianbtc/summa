# Pauta: o treino da aula deve contar no rating?

> Para: uma sessão nova, com **Opus 5.5** e **esforço extra**. Quem decide é essa sessão.
> Data da pauta: 01/12/2026. Escrita por outra sessão, que não está mais aberta: tudo o que
> importa está aqui.

## 1. A pergunta

Quando o atleta termina uma aula de engenharia reversa, a IA cria questões inéditas para ele
treinar. Hoje elas entram no Summa como uma **prova** (ex.: "Treino da aula: data focal e
desconto racional composto"), que aparece em Jogar → Simulados e roda como simulado
**ranqueado**: conta no rating.

Decidir:
1. Questões de aula (o treino que a aula pede) **devem ou não** mexer no rating?
2. Qual regra geral vale para **questões geradas por IA** no rating (hoje elas já contam)?
3. Qual é a melhor implementação para o propósito do programa, e o que muda para quem já tem
   respostas contadas?

## 2. Propósito do programa (fonte: `docs/VISAO.md`)

- O atleta quer a **maior nota** da prova real. O Summa mede a habilidade dele e prevê o
  resultado.
- Princípio 1: **número exibido = medido**, com incerteza honesta. Com pouca medida, o número
  some ou fica provisório.
- Princípio 2: **ranqueado justo**. O rating mede habilidade real, como no xadrez. Nada de
  mecânica de vício.
- Princípio 7: origem honesta das questões (`oficial`, `professor`, `ia`, `adaptada`).
- Princípio 8: cada recurso de estudo cita a evidência em `docs/pesquisa/CIENCIA.md`.

## 3. Regras atuais do rating (fonte: `docs/RANQUEADO.md`)

- Modelo: TRI 3PL + Kalman (`crates/motor/src/medida.rs`). Cada resposta é um duelo pessoa ×
  questão. **Assume respostas independentes.**
- Conta: **simulado** e **sob medida** (só inéditas, 1ª resposta); **ranqueada avulsa** (1ª
  resposta).
- Não conta: **treino, caderno, revisão, pontos fracos**. O documento diz: "alimentam o modelo
  de conhecimento", mas não mexem no rating.
- Regra 1ª resposta: "rever mede memória do gabarito", então só a primeira resposta a cada
  questão conta.
- Limite já listado: questões de IA podem ter gabarito errado; reporte e anulação corrigem o
  rating por replay.

## 4. Fatos verificados (código e dados, leitura só)

1. **Quem conta no código.** `crates/nucleo/src/sessao.rs`: `iniciar_sessao` põe
   `ranqueada = true` no modo `simulado` e na `avulsa`. Em `responder` (~linhas 483–487) e no
   recálculo de primeiras (~linhas 725–727): `ranq = sessao_ranq && primeira && conta_tipo`.
   `primeira` = a questão ainda não está em `questoes_vistas`.
2. **Views de "já vista"**: `crates/nucleo/src/esquema.rs`. `questoes_vistas` = respostas
   válidas com resposta + `vistas_guardadas`. Abrir uma aula **não grava nada** (o aviso
   "esta aula revela o gabarito" é só um confirm em `app/ui/js/lib/aulas.js`).
3. **A prova de treino é prova comum.** Aparece em Simulados (`app/ui/js/telas/jogar.js`),
   roda como simulado ranqueado e só corrige no fim (`feedback_imediato` exclui simulado).
4. **A aula ensina o método antes das questões.** `aulas/2026-11-29-desconto-racional-composto-data-focal.html`:
   antes da seção 7 há "Regra de ouro", "Erro mais comum" e o atalho. A seção 7 diz: "Sem
   gabarito aqui… responda primeiro no Summa… A correção comentada aparece depois que você
   responder."
5. **Pacote da IA.** `entrada/importados/20261129-204003-tp26-ia-matfin-datafocal-2026-11-29.json`:
   3 questões com `origem: ia`, dificuldade só como rótulo (`media`, `dificil`), **sem `b0`**,
   e a prova `tp26-ia-sim-matfin-datafocal`.
6. **Habilidade que manda gravar prova.** `.claude/skills/summa-aula/SKILL.md`, linha 24 (na
   pasta do atleta): "uma `prova` com elas facilita responder".
7. **Dificuldade inicial (`b0`).** `crates/nucleo/src/banco.rs` ~336–343: se há `b` medido com
   ≥ 5 respostas, usa `b`; senão `b0` do JSON; senão o rótulo `dificuldade`.
8. **Números do banco do atleta (só contagens):** 565 questões `ia`, 2926 `oficial`, 3103
   `professor`. Respostas ranqueadas até hoje: **11**, todas em avulsa; **4** delas em questões
   de IA. Sessões nas provas "Treino da aula" e "Simulado inédito": **0**. Ou seja, nada da
   aula contou ainda.
9. **Já existe** o modo `aula` (`sessao.rs`, "aula"): sessão não ranqueada, com feedback
   imediato, só com as questões pedidas (botão "Resolver N questões desta aula", na versão
   0.5.2 não publicada ainda). Caderno usa o mesmo tratamento.

## 5. Argumentos (para a sessão avaliar, não são conclusão)

**Contra contar a questão de aula:**
- O método foi ensinado minutos antes. A resposta mede o efeito da aula, não a habilidade no
  dia da prova. O rating existe para **prever** resultado (`RANQUEADO.md` §1). A regra da 1ª
  resposta já exclui "rever" pelo mesmo motivo.
- Os itens são "gêmeos" do exemplo (mesmo tema, mesma armadilha). O modelo supõe
  independência; respostas correlacionadas inflam a confiança e o rating sobe mais do que
  deveria.
- Dificuldade sem medida: o rótulo veio da própria IA. Vai contra o princípio 1.
- A prova de treino entrou no canal de medida **por formato** (a habilidade pede `prova`),
  não por decisão de medida.

**A favor de contar (o ponto de vista do dono):**
- O atleta aprende, e o rating deveria refletir progresso. Sem contar, o treino da aula não
  dá retorno na nota.
- A resposta é real: se ele erra mesmo com o método na frente, o modelo registra.

**Pontos que a sessão deve examinar:**
- Existe alguma forma de medir limpa para questão de aula (ex.: atraso de dias, sem reler a
  aula)? Ou a dependência do exemplo é permanente?
- Questão de IA em **geral** (565 no banco, 4 respostas ranqueadas hoje): contar ou esperar
  calibração (número mínimo de respostas medidas)? Como fica quem já tem respostas contadas?
- Indicador separado de aprendizagem ("Aula: 3 de 4 respondidas, 2 com o método") como
  alternativa ao rating.
- Custo e reversibilidade: o que muda no número exibido se a regra mudar? Precisa de replay?

## 6. Opções (não exaustivas)

- **A.** Tudo conta, como hoje (aula e IA).
- **B.** Treino da aula não conta; questões de IA em geral continuam contando.
- **C.** Treino da aula não conta; questões de IA contam só depois de calibradas (número
  mínimo de respostas medidas ou `b` medido).
- **D.** Questão de aula conta só se respondida sem a aula aberta e com prazo. Avaliar se é
  possível e se vale.
- **E.** Indicador de aprendizagem separado, sem rating.

Para cada opção, a sessão deve dizer: efeito no propósito (prever a prova real), honestidade
do número, o que muda para quem já tem respostas, custo, reversibilidade e como fica o rating
exibido.

## 7. Restrições

- **Não publicar** nem criar Release. Publicação é decisão do dono.
- **Não alterar** o `summa.db` da pasta do atleta (`Summa - pasta do atleta`). Só leitura, e
  só contagens: não ler respostas pessoais.
- Se a decisão mexer no código: `cargo test -p summa-motor -p summa-nucleo`; front sem build;
  migração só por acréscimo (`crates/nucleo/src/esquema.rs`); id de questão nunca muda;
  questão não se apaga.
- Se a decisão mudar o rating que o atleta já tem, **pergunte ao dono antes de aplicar**. A
  sessão pode decidir e registrar, mas não deve reescrever rating sem o aval dele.
- Registrar a decisão: linha nova em `docs/decisoes/DECISOES.md` (próximo número: D-042) e
  atualizar `docs/RANQUEADO.md` se a regra mudar.
- Pronto quando: recomendação escrita com justificativa, opção escolhida, e (se houver código)
  testes passando e a decisão registrada.
## 8. Decisão (D-042, 01/12/2026, sessão Opus 5.5)

**Escolhida: B, com E como complemento.** A questão de aula não mexe no rating; a questão de IA
em geral continua contando, com a incerteza da dificuldade dita com honestidade. A regra está
registrada e **aplicada por inteiro**: a parte que muda o rating já contado, com o aval do dono
(01/12/2026, "Sim, aplicar"). Numa cópia do banco: respostas no rating 14 → 13, Transpetro
566 → 574.

### 8.1 Fatos novos achados nesta sessão (leitura só, contagens e horários; nenhuma resposta lida)

1. **O vazamento já aconteceu.** O pacote da aula de desvio-padrão foi importado às 07:39 de
   01/12, junto com a aula. Às 13:32 a **avulsa ranqueada** sorteou uma das inéditas dessa aula
   e a resposta contou no rating. A escolha da avulsa não sabe que a questão pertence a uma aula,
   e a aula (com o método e a correção) já estava na pasta havia 6 horas. Das 11 respostas
   ranqueadas, esta é a única em questão de treino de aula. As outras 3 de IA são de questões que
   não estão em nenhuma aula.
2. **A calibração nunca acontece.** Nenhum trecho do código grava `b` nem `b_n` (só o esquema
   cria a coluna); hoje 0 questões têm `b_n ≥ 5`. Com um usuário só, cada questão é respondida uma
   vez e dificuldade e habilidade não se separam (`AVALIACAO.md` §4.1). Logo, "IA conta só depois
   de calibrada" (opção C) quer dizer, na prática, **IA nunca conta**.
3. **No concurso-alvo, a IA é a maior parte.** `tp26-adm` (Transpetro): 565 questões de IA e 270
   oficiais, nenhuma de professor. Sem a IA, o rating do concurso que o atleta vai fazer dependeria
   de 270 questões, e assuntos sem oficial ficariam sem avulsa ranqueada.
4. **O vínculo com a aula já existe no dado.** Em 3 das 4 aulas, o `questoes` do bloco
   `summa-aula` lista a questão explicada **e** as inéditas do treino (ex.: `tp26-prova-2023-q15`,
   `tp26-ia-estat-001…003`). A 4ª (modais) lista só a explicada.
5. **O modelo já sabe usar incerteza de dificuldade.** Cada questão tem `vb` (variância da
   dificuldade, hoje 0,35 para todas sem `b` medido), que entra na previsão (`p_int`) e no ganho do
   filtro de Kalman (`medida.rs`). Questão de dificuldade incerta já pesa menos; falta dizer que a
   da IA é mais incerta.

### 8.2 As opções, uma a uma

| Opção | Prever a prova real | Honestidade do número | Quem já tem respostas | Custo | Volta atrás? | Rating exibido |
|---|---|---|---|---|---|---|
| **A** Tudo conta | piora: a resposta da aula mede o efeito da aula de minutos antes, numa gêmea do exemplo (mesmo tema, mesma armadilha); respostas dependentes inflam a confiança | baixa: o número sobe por algo que não vai se repetir na prova | nada muda | zero | sim | sobe mais depressa que a habilidade real; cai quando a prova real chega |
| **B** Aula não conta; IA conta | melhor: tira a parte que mede memória do exemplo e mantém o grosso das inéditas do concurso-alvo | alta, desde que a dificuldade da IA seja dita incerta (`vb` maior) | 1 resposta deixa de contar (replay) | pequeno: o código já tem o modo `aula` | sim (replay) | quase igual ao de hoje; um pouco mais lento a subir com questão de IA |
| **C** Aula não conta; IA só calibrada | pior no concurso-alvo: hoje nenhuma questão é calibrada, então sobram 270 oficiais na Transpetro | alta, mas com pouca medida (o número ficaria provisório por muito mais tempo) | 1 + 3 respostas deixam de contar | pequeno no código, grande no uso (pool ranqueado encolhe 68%) | sim | some ou fica provisório por meses |
| **D** Aula conta com prazo e sem reler | duvidoso: o atraso não desfaz a dependência (a questão continua gêmea do exemplo ensinado) | baixa: o app não vê se a aula foi reaberta (ela abre no navegador, fora do app) | nenhuma | alto (prazo, regra nova, tela) | sim | depende de uma condição que ninguém confere |
| **E** Indicador de aprendizagem | não mexe no rating | alta: mostra o que foi feito sem fingir que é medida | nenhuma | pequeno | sim | sem mudança; ganha uma linha "Aula: 2 de 3 respondidas, 2 certas" |

### 8.3 A regra

1. **Questão de aula** = questão listada no `questoes` de alguma aula e respondida **depois** de a
   aula existir na pasta (data de criação do arquivo da aula; guardar no índice `aulas`, migração
   por acréscimo). Ela **nunca conta no rating**, em modo nenhum (avulsa, simulado, sob medida), e
   a avulsa e o sob medida **não a escolhem**. É respondida no modo `aula` (botão "Resolver N
   questões desta aula": sem rating, correção na hora) e **continua alimentando o modelo de
   conhecimento** (domínio, revisão, ordem de estudo). A questão que a aula explica, respondida
   antes de a aula existir, continua contando: quando ela foi respondida, a aula não estava lá.
2. **Questão de IA fora de aula conta**, como hoje, com: verificação em duas passagens antes de ir
   para `entrada/` (regra 1 da pasta), reporte e suspensão com replay (D-020) e **dificuldade mais
   incerta**: sem `b` medido, `vb` = 1,0 em vez de 0,35 (desvio de 1 logit, a distância entre
   "média" e "difícil": a IA pode errar o nível inteiro). Efeito: cada resposta de IA pesa uns 10%
   menos no rating. Quando houver dificuldade medida de verdade (calibração com as primeiras
   respostas anônimas do site, roteiro F2), a questão passa a usar o `b` medido sozinha.
3. **Medida limpa do que a aula ensinou existe, mas com outra questão**: dias depois, uma inédita
   do mesmo assunto que **não** é gêmea do exemplo (oficial, de professor ou de IA fora da aula),
   respondida na avulsa ou no simulado. É assim que o aprendizado da aula chega ao rating: quando
   se transfere. O plano do treinador pode agendar essa questão (recuperação espaçada).
4. **Indicador de aprendizagem (E)** na aula e na tela Aulas: "Aula: X de N respondidas, Y certas",
   sem rating.
5. **A habilidade `summa-aula` muda**: deixa de gravar `prova` para o treino da aula (o botão
   substitui) e passa a listar **sempre** as inéditas no `questoes` do bloco (a aula de modais não
   listou). As duas provas "Treino da aula" que já existem ficam (nada se apaga), mas as questões
   delas não contam.
6. **O que muda para quem já tem respostas**: no banco do atleta, 1 resposta ranqueada deixa de
   contar (a da avulsa às 13:32) e as 3 respostas ranqueadas de IA passam a pesar um pouco menos.
   Tudo por replay (recalcular as marcas de 1ª resposta e gravar um ponto novo no gráfico, como na
   D-027 e na D-028), `VERSAO_MODELO` 6. Reversível: voltar a regra e refazer o replay.
   **Aplicado com o aval do dono.** Como o treino é reconhecido: campo novo `pratica` no bloco;
   nas aulas antigas, as questões de origem `ia` do `questoes`.
7. **Treino curto não recebe o veredito do edital (aplicado).** O dono viu durante esta sessão:
   o "Simulado inédito 01 · modais" (3 questões, 3 acertos) aparecia como **Eliminado**, porque a
   correção aplicava os mínimos por bloco da prova inteira (Conhecimentos Específicos: 3 de 20).
   Agora a prova só recebe "Habilitado/Eliminado" se tiver pelo menos **80% das questões do
   edital** (`regras::prova_completa`); abaixo disso a tela diz "Nota do treino", sem motivos nem
   mínimos por bloco, e a nota fica em cor neutra no Histórico e em Jogar. Calculado na leitura
   (`Banco::nota_lida`), então vale também para as partidas já feitas, sem tocar no banco. O mesmo
   critério vale para o "simulado completo" que a faixa Mestre exige (antes, um treino de 3
   questões contava). Com 80%, todas as provas completas do banco seguem com veredito; ficam como
   treino as de 3 questões, os cadernos de outros cargos da Cesgranrio com 30 a 44 questões (de 60)
   e a prova do INSS de 2012 com 53 (de 120). Não muda rating nem resposta.

### 8.4 O que fica para depois
- **Gêmeas de erro**: questão de IA gerada contra um erro recente também nasce parecida com uma
  questão já corrigida. A dependência é mais fraca (sem exemplo resolvido na frente, dias depois)
  e não há como identificá-la no dado; fica como limite conhecido.
- **Desvio da origem**: com centenas de respostas, dá para estimar com os dados do próprio atleta
  se as questões de IA de uma disciplina são mais fáceis ou mais difíceis que as oficiais (um
  ajuste por origem e disciplina, não por questão). É a calibração possível com um usuário só.
