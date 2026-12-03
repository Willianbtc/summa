---
resumo: Deliberação de 29/11/2026 sobre o ponto fraco do Summa, a incidência (o que a banca cobra e com que frequência). Traz o diagnóstico com números, as opções de dados, o método estatístico, o custo e um plano em fases para implementar.
---

# Incidência: diagnóstico e plano (deliberação de 29/11/2026)

## 1. Como funciona hoje

- Cada assunto da spec tem `questoes` (o plano do edital), `historico` (quantas vezes caiu nas provas reais) e um rótulo `incidencia` (alta/média/baixa).
- O motor (`crates/motor/src/spec.rs`, `composicao`) calcula a chance de cada assunto dentro da disciplina:
  `(1 − λ)·edital + λ·histórico + ε`, com `λ = peso_historico` (0,5 na Transpetro) e ε = 0,15/nº de assuntos (assunto que nunca caiu ainda pode cair).
- A ideia é boa. **O problema é o tamanho da amostra:**
  - Na Transpetro, o `historico` das específicas vem de **uma prova só** (2018, com 37 questões dentro do edital de 2026). Português e Matemática usam a média de 2018 e 2023.
  - Com uma prova, um assunto com 0 pode perfeitamente ter 2 na próxima. Exemplos: `pal-rh` = 7 e `fin-bp-dre` = 0, `log-contratos` = 0. São números frágeis.
  - Não existe faixa de incerteza: o motor trata 7 de 37 como se fosse certeza.
- **Dado parado no banco:** já temos **1.010 questões oficiais da Cesgranrio** de outros concursos (BB, 11 provas, 770 questões; Caixa, 4 provas, 240 questões), classificadas por taxon. Elas não entram no `historico` da Transpetro. Em 29/11 elas davam, por exemplo:
  - LP (154): compreensão 37, concordância 14, referenciação 12, crase 12, pontuação 12, reescrita 11…
  - Matemática financeira (73): juros compostos 24, amortização 15, taxas 14, juros simples 9, descontos 6…
  - Informática (193): conceitos e dados 37, internet 30, segurança 26, nuvem 19, Windows 16…

## 2. A classificação das questões não é o gargalo

Auditoria barata de 29/11 nas 632 questões da `tp26-adm`:
- Todas têm disciplina, assunto e taxon. Nenhuma está fora da spec.
- O assunto e o taxon concordam em 626 de 632 (6 destoam).
- Erros reais achados:
  - `banco-log-leis-q09` (lote econômico de compra) está em `log-compras`; o certo é `log-estoques`.
  - `tp26-prova-2023-q12` (inflação e poder de compra) tem taxon `mat.algebra.funcoes`; o certo é `mat.proporcao.porcentagem`.
  - `tp26-prova-2023-q14` (inequação x ≤ x²) está com assunto `mat-conjuntos` e taxon de equações. É caso de fronteira.
- Questão de projeto, não de erro: 13 questões sobre execução de contratos pela Lei 14.133 ou 13.303 estão em `log-contratos` (edital 8), não nas leis (edital 7.3). O próprio edital se sobrepõe nesse ponto. Decida uma regra e registre aqui.
- **Granularidade:** a spec tem 45 assuntos, e os das específicas agrupam subitens (`pal-rh` = edital 1.1 a 1.5). Um subitem sem nenhuma questão fica invisível. Exemplo: "plano de cargos e carreira" pode estar com zero questões sem ninguém perceber.

## 3. De onde podem vir os dados

| Fonte | Qualidade | Custo | Veredito |
|---|---|---|---|
| A. Conhecimento da IA, sem pesquisa | não dá para verificar; tende a inventar números | quase zero | Serve só como ponto de partida, rotulado "estimativa". A regra 1 do Summa proíbe estatística inventada |
| B. Sites pagos (QConcursos, TEC) | contagem por banca e assunto, mas com a taxonomia deles; misturam cargos e níveis; exigem login | médio (navegação manual, uma página por assunto) | Complemento opcional. Só com a sua assinatura e você logado. Raspar dados viola os termos de uso |
| C. **Provas oficiais da Cesgranrio (PDF + gabarito)**, classificadas por nós | fonte primária e auditável; nossa própria estatística | alto, mas paga uma vez só | **Base do sistema.** Bônus: cada prova vira mais questões oficiais para treinar |
| D. As 1.010 oficiais que já estão no banco | fonte primária, já classificada | zero de pesquisa | **Usar já** para LP, MAT, Informática e Matemática financeira |

Fato já verificado no Dossiê da Transpetro (§9): a Cesgranrio **não publica** estatística de incidência. Por isso a estatística tem de ser nossa.

## 3b. A visão do dono: o estudo da banca (feito uma vez, aplicado a cada concurso)

O objetivo é um **estudo científico da banca inteira**: todas as questões **oficiais** da Cesgranrio dos últimos 5 a 10 anos, classificadas por tópico. Com ele dá para dizer "este tópico a banca cobra muito, este quase nunca" e prever a próxima prova de cada concurso com margem de erro conhecida.

**Como um único estudo serve a todos os concursos:** cada questão oficial é classificada **uma vez**, num nó da taxonomia canônica (o `taxon`, decisão D-005), e não no edital de um concurso. Cada concurso tem a sua spec, que liga cada subitem do edital aos taxons. Na hora de prever:
1. Pega-se a frequência da banca em cada taxon (por exemplo, Cesgranrio LP: compreensão 37 de 154 = 24%; crase 12 de 154 = 8%).
2. Ficam só os taxons que o edital daquele concurso cobra, renormalizados dentro da disciplina.
3. Multiplica-se pelo nº de questões da disciplina: 10 de LP na Transpetro → cerca de 2,4 de compreensão e 0,8 de crase esperadas.
4. Ajusta-se pelo histórico do próprio órgão ou cargo, se houver (o encolhimento da §4).

Concurso novo da mesma banca = só uma spec nova; o estudo da banca já está pronto.

**Onde obter as questões oficiais (verificar na F2a antes de baixar):**
- Site da própria Cesgranrio: publica provas e gabaritos dos concursos. Fonte primária; falta confirmar até que ano o arquivo vai.
- Arquivos públicos de provas (por exemplo, PCI Concursos): PDFs de provas antigas de várias bancas, de graça. Conferir sempre o gabarito definitivo na fonte oficial.
- QConcursos ou TEC (pagos): já trazem as questões classificadas e contadas por banca, assunto e ano. É o atalho mais rápido para uma primeira foto da banca, mas usa a classificação deles, não dá para auditar e mistura cargos e níveis. Só com a assinatura do dono e ele logado; sem raspagem.

## 4. Método estatístico proposto (rigoroso, mas simples)

**Definição (pedido do dono):** incidência = **com que frequência a banca cobra cada tópico nas suas questões oficiais**. Entram **só questões `origem: oficial`**: as geradas por IA, professor ou adaptadas **nunca** entram na conta, porque medem o que nós produzimos, não o que a banca cobra. O resultado, por tópico, é uma frequência (% das questões oficiais da disciplina) e uma faixa legível:
- **muito alta** (≥ 15% da disciplina) · **alta** (8–15%) · **média** (3–8%) · **baixa** (< 3%) · **nunca cobrado** (0 nas oficiais, mas está no edital).
- Os cortes são calibrados no backtest. O rótulo `incidencia` da spec passa a ser **calculado**, não opinado.

A incidência é estimada em três níveis, cada um "puxando" o de baixo:

1. **Edital (a priori):** o que está listado e o peso de cada item (nº de subitens). Assunto fora do edital vale zero.
2. **Banca (nível amplo):** frequência do taxon em todas as provas Cesgranrio comparáveis (mesma disciplina e mesmo nível). A amostra é grande.
3. **Órgão e cargo (nível específico):** Transpetro 2018/2023 e Petrobras administrativo. A amostra é pequena, por isso ela é "encolhida" na direção da banca:
   `p = (n_cargo + k · p_banca) / (N_cargo + k)`, com k ≈ 20 a 40 questões-fantasma. É o encolhimento bayesiano (beta-binomial).
- **Peso por recência:** prova recente vale mais (por exemplo, meia-vida de 5 anos). Prova feita antes de uma mudança de edital vale menos.
- **Incerteza explícita:** cada assunto ganha `p` e um intervalo. O motor passa a saber quando não sabe. A UI pode mostrar "incidência incerta".
- **Validação (o que dá rigor):** backtest. Estime com as provas até 2022 e veja quanto erra na de 2023. Ajuste k e a meia-vida pelo erro (log-loss). Sem backtest, o número é só opinião.

## 4b. Ligação com a chance de aprovação (já existe; a incidência é a entrada fraca)

O motor já calcula a chance de aprovação assim (`crates/motor/src/previsao.rs`): um Monte Carlo sorteia milhares de provas pelo edital. Em cada questão sorteada, o assunto vem da **composição** (a incidência), e a nota sai da habilidade do atleta naquele taxon. Por cima, aplica a pontuação da banca, as eliminatórias e o corte. Ou seja, **a incidência já entra direto na chance de passar**: incidência ruim gera chance ruim.

Melhorias que esta pesquisa habilita:
- **Propagar a incerteza da incidência:** em cada prova simulada, sortear a composição de uma Dirichlet (média = `p`, concentração = tamanho da amostra) em vez de usar um vetor fixo. A chance de aprovação fica honesta: mais larga quando a banca é pouco conhecida e mais estreita quando o corpus é grande.
- **Tipo de questão (dimensão extra, fase posterior):** marcar o formato do item (cálculo, conceito, letra de lei, interpretação de gráfico/tabela, caso prático) e a frequência de cada formato por tópico. Serve para o treino imitar a prova e para medir se o atleta erra mais um formato do que outro. Valor menor que a incidência por tópico: fazer só depois de F1 a F3.

## 5. O que precisa ser feito (requisitos)

1. **Spec por subitem do edital:** cada subtópico do Anexo IV vira um assunto (as específicas da Transpetro passam de cerca de 27 para cerca de 50). Cada subitem ganha o mapeamento para o(s) taxon(s).
2. **Comando `summa incidencia --concurso X`:** calcula a incidência a partir do banco (reprodutível) e grava na spec `historico`, `incidencia_p`, `incidencia_ic` e `fonte`. O motor passa a usar `p` no lugar da mistura atual. É uma mudança pequena em `composicao`.
3. **Corpus:** lista das provas Cesgranrio comparáveis, priorizando nível médio administrativo (Petrobras, Transpetro, Liquigás, BNDES, BB, Caixa…). **Antes de baixar, verificar quais existem de fato.** Cada prova passa por PDF → questões → taxon, com uma segunda passagem que audita uma amostra.
4. **Auditoria de classificação** contínua e barata: o script de 29/11 (palavras-chave + concordância entre assunto e taxon) vira um comando ou teste.

## 6. Custo e onde gastar

Ordem de grandeza (estimativa minha, não medida):
- Fase 1 (dados que já temos + motor + spec por subitem): pouco, uma ou duas sessões. **Maior ganho por token.**
- Fase 2 (corpus novo): cerca de 50 a 100 mil tokens por prova (ler o PDF, classificar, verificar). Com 10 a 20 provas, 0,5 a 2 milhões no total. Dá para espalhar por dias e classificar com um modelo mais barato (Sonnet/Haiku), deixando o Opus para auditar uma amostra.
- Fase 3 (backtest e calibração): pouco.

**Vale a pena?** O tamanho de cada disciplina é fixo pelo edital (10 LP, 10 MAT, 40 específicas), então a incidência só redistribui o estudo **dentro** de cada disciplina. Mesmo assim, é aí que se ganha nota. Para LP, MAT, Informática e Matemática financeira, a Fase 1 resolve quase tudo de graça. As específicas (RH, SGI, logística, contratos) **só melhoram com a Fase 2**, porque BB e Caixa não cobram esses assuntos.

## 6b. Levar para outros concursos (playbook, preencher com o que a Transpetro ensinar)

Objetivo do dono: repetir este trabalho em cada concurso, um por um. Para cada concurso novo:
1. Spec por subitem do edital, com o mapeamento subitem → taxon (`summa-novo-concurso`).
2. A banca já tem estudo? Se sim, reaproveite: só faltam as provas do próprio órgão ou cargo. Se não, monte o acervo da banca (como em F2a/F2b).
3. Importar as oficiais úteis ao edital; calcular a incidência; rodar o backtest.
4. Gerar questões de IA **só** para as lacunas (subitens com pouca ou nenhuma oficial).
5. Registrar aqui as lições: fontes que funcionaram, armadilhas de extração, custo real em tokens por prova.

**Lições da Transpetro (atualizar ao longo do trabalho):**
- (29/11/2026) A classificação das questões estava boa; o gargalo era a amostra de provas oficiais.
- (29/11/2026) Sem site pago: o site da banca e arquivos públicos de provas bastam, com gabarito sempre da fonte oficial.
- (29/11/2026, F2a) Fonte que falhou: o site da Cesgranrio não publica mais cadernos nem gabaritos de concursos encerrados (só datas e vagas; o portal do candidato é JavaScript sem lista pública; o `evento.aspx?id=transpetro0118` antigo hoje abre o BB 2022). O Wayback tem cópias, mas a ferramenta da IA não lê web.archive.org. Na prática, o "gabarito oficial" de prova antiga é o PDF da Cesgranrio guardado no PCI: conferir no cabeçalho se é definitivo.
- (29/11/2026, F2a) Fonte que funcionou: PCI Concursos, listagem por órgão (`/provas/<orgao>`) e por cargo (`/provas/<cargo>-abrangente`), com prova + gabarito. Cada página de download tem Cloudflare "Confirme que é humano": a IA não pode marcar; o dono marca e a IA baixa. O tamanho só aparece depois.
- (29/11/2026, F2a) Antes de montar o acervo, confirme a banca de cada ano: Petrobras nível médio 2023/2024 foi Cebraspe, não Cesgranrio. Listagens misturam bancas (ex.: Innova com órgão "CESGRANRIO").
- (29/11/2026, F2a) Custo real do levantamento: ~0,8 milhão de tokens em subagentes de leitura (listagens paginadas do PCI são caras: 55 a 99 páginas cada). No próximo concurso, vá direto às listagens por órgão e por cargo, não à listagem geral da banca.
- (29/11/2026, F2a) Regra: questão de licitação pela Lei 8.666 ou pelo Decreto 2.745/98, ou de informática presa a versão antiga, entra na incidência (taxon), mas não no treino.
- (29/11/2026, lote 1) Download: o Cloudflare do PCI falha no navegador embutido do app, mas passa sozinho no Chrome real do dono (Claude no Chrome), sem clique. Nomes de arquivo se repetem entre páginas (`gabarito_oficial.pdf`): baixe e mova um caderno por vez.
- (29/11/2026, lote 1) PDFs da Cesgranrio 2018 têm texto (nenhum escaneado). O PCI insere uma marca d'água por download (`pcimarkpci <base64>`, que embute IP e hora de quem baixou): remova antes de qualquer saída.
- (29/11/2026, lote 1) Armadilhas de extração: (a) negrito das palavras destacadas some no texto, e metade das questões de Português depende dele; recupere pela fonte do PDF (span com "Bold"), não por inferência. (b) fórmulas (frações, raízes, dízimas, expoentes) viram lixo; confira pelo recorte da página. (c) figuras vetoriais: recorte só os desenhos (`get_drawings`) e insira como bloco `[[img:…]]` próprio, com linha em branco antes e depois (é a regra do app). (d) tabelas com `|` também precisam de bloco próprio.
- (29/11/2026, lote 1) Gabarito: leia por script (cada linha traz "número - letra", mesmo com colunas embaralhadas) e compare com o que o subagente registrou; 260 de 260 bateram. Gabarito "alterado em" = definitivo; sem a marca, trate com cautela e exclua o que contradiz a teoria.
- (29/11/2026, lote 1) Provas de um mesmo PSP compartilham Português e Matemática (Petrobras: provas 16 a 25): extraia uma vez e referencie nos outros cadernos. Antes de importar, cheque duplicata pelo mesmo hash do Summa (`hash_questao`: sha256 de minúsculas alfanuméricas do enunciado + alternativas). O Summa não marca `dup_de` sozinho.
- (29/11/2026, lote 1) Custo real: ~115 mil tokens de subagente Sonnet por caderno de 40 a 60 questões (6 cadernos ≈ 0,7 milhão) + ~0,3 milhão meu na auditoria (figuras, negrito, gabaritos). Rendimento: 75% das questões extraídas viram treino (194 de 260).
- (29/11/2026, lote 1) Regra de incidência: nas específicas, só entram provas do mesmo perfil de conteúdo (Sistema Petrobras + Liquigás); BB e Caixa só em LP, MAT e Informática. Sem isso, a matemática financeira dos bancos inflava Finanças.
- (29/11/2026, lote 1) Regra de classificação: execução, fiscalização e aditivo de contrato → `log-contratos` (LOG 8), mesmo citando a lei; regra de licitação e dispensa → `log-lei13303` ou `log-lei14133` (LOG 7.3). CLT (jornada, adicional noturno, intervalos) → `pal-rh` (PAL 1.5). Cada questão importada leva `edital_item` (subitem), que o Summa guarda em `extra`.

## 7. Plano em fases (para implementar)

- [ ] **F1a.** Corrigir as 2 classificações erradas (reimportar com o mesmo id) e decidir a regra leis × contratos.
- [ ] **F1b.** Reescrever a spec da `tp26-adm` por subitem do edital, com o mapeamento subitem → taxon.
- [ ] **F1c.** `summa incidencia`: encolhimento banca → cargo usando as 1.086 oficiais do banco; motor lê `p` e o intervalo. **Parte de dados feita em 29/11/2026** (script `02 Concursos/Transpetro 2026/ferramentas/estudo-da-banca/scripts/incidencia.py`, relatório `Estudo da banca - incidência.md`, saída `saida/incidencia-tp26-adm.json` com `p`, `ic90`, faixa e subitens). Falta portar para o comando em Rust e o motor ler (proposta na §7 do relatório). **Paliativo já ativo (29/11/2026):** a spec `tp26-adm` foi reimportada com `historico` = questões esperadas pela incidência nova, que o motor atual já lê; backup da spec antiga em `ferramentas/estudo-da-banca/dados/`.
- [x] **F2a.** (feito em 29/11/2026: `02 Concursos/Transpetro 2026/Estudo da banca - acervo.md`) Levantar quais provas Cesgranrio comparáveis existem (lista com link oficial, sem baixar). **Decisão de 29/11/2026: o dono não tem QConcursos nem TEC; usar só o site da Cesgranrio e arquivos públicos de provas.** Começar pelas disciplinas dos concursos-alvo (Transpetro, BB, Caixa), não pela banca inteira.
- [ ] **F2b.** Importar e classificar essas provas em lotes (o dono aprova cada lote). **Lote 1 feito em 29/11/2026:** 6 cadernos de 2018 (Petrobras ×3, Transpetro Suprimento, Liquigás ×2), 260 questões classificadas, 194 importadas (`cesg-*`), banco com 1.280 oficiais Cesgranrio. Próximos: lote 2 (Petrobras 2014/2015, ANP 2016, Liquigás 2015, Liquigás 2018 Assistente de Logística) e as de nível superior da Transpetro 2023.
- [ ] **F4. Summa (app), depois do acervo:**
  - **Treinador:** o `valor_do_estudo` (`crates/motor/src/estudo.rs`) já roda a previsão de novo com cada assunto um pouco melhor e ordena pelo ganho na chance de aprovação, levando em conta a data da prova (`horizonte`). Com a incidência nova, ele passa sozinho a puxar primeiro o que mais cai **e** que o atleta ainda não domina, e depois desce para os tópicos de menor incidência. Falta só **mostrar** o porquê: "estudar X: +Y pontos percentuais na chance".
  - **Banco de questões:** filtro por faixa de incidência (muito alta … nunca cobrado) e por "só oficiais". Selo de incidência na questão e no assunto.
  - **Esclarecimento:** o rating mede habilidade (acertar inéditas difíceis), não incidência. O que o foco na incidência sobe é a **nota prevista e a chance de aprovação**. O rating sobe junto só porque o atleta melhora.
- [ ] **F3.** Backtest (prever 2023 com as anteriores), calibrar k e a meia-vida, registrar a decisão em `docs/decisoes/DECISOES.md`.
