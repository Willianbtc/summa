# Roteiro do Summa (marcar `[x]` com a data ao concluir)

Princípio de ordem: **maior ganho real para o atleta primeiro**. Decisão técnica nova vai para
`decisoes/DECISOES.md`.

## F0 — Fundação (29/11/2026) ✅
- [x] Pasta do projeto, Git, workspace Rust, marca (Σ + diamante), ícones gerados dos SVG.
- [x] Motor: TRI + Kalman por nó da taxonomia, rating justo (Ferro → Summa), FSRS-6 com dia D, Monte Carlo do edital, valor do estudo, horizonte com data fictícia conservadora, projeção, metacognição, curva de cansaço. 25 testes.
- [x] Núcleo: pasta do atleta, SQLite, importador (pacote Summa, cadernos do Órbita, specs, correções, pasta `entrada/`), sessões (simulado, sob medida, avulsa adaptativa, treino, pontos fracos, revisão, caderno), painel, prompts da IA. 6 testes de fluxo completo.
- [x] Banco do Órbita importado: 6.388 questões, 60 provas, 4 concursos, 248 nós de taxonomia, 1.412 imagens.
- [x] Linha de comando `summa` para a IA + `summa servir` (telas no navegador).
- [x] App de Windows (Tauri 2) com 11 telas: painel, jogar, sessão, resultado, ranqueado, revisão, banco/cadernos, histórico, foco (pomodoro, respiração, meditação), IA e pasta, configurações.
- [x] Pasta do atleta com CLAUDE.md, FORMATOS.md e 5 habilidades (treinador, gerar questões, corrigir, aula, novo concurso).

## F1 — Uso diário sem atrito (próximo)
- [x] (29/11) Instalador NSIS (3,6 MB) + atalho no menu Iniciar; `summa.exe` embutido e copiado para a pasta do atleta (a IA roda `./summa.exe`, sem mexer no PATH).
- [x] (29/11) **Reportar questão** (5 motivos) com opção de suspender: sai do treino e do rating (replay); `summa reportes` para a IA; reimportar o mesmo id resolve e devolve ao jogo.
- [ ] **Editor de questão** no app: criar/editar com colar imagem (Ctrl+V → `midia/coladas/`, a API `salvar_midia` já existe), discursiva com rubrica e espelho.
- [x] (29/11) Tela **Aulas**: lista os HTML de `aulas/` (feitos pela IA) e abre no navegador padrão. Falta: abrir numa janela do próprio app.
- [x] (29/11) **Biblioteca de aulas** (D-024): bloco `summa-aula` dentro da aula liga a questões, assuntos e concursos; filtros por concurso, assunto (árvore), questão, texto e estado; "Continuar com a IA"; na sessão, "Esta questão tem N aula(s)" só depois de responder; `summa aulas`, `summa prompt-aula`; `prompt-estudo` avisa quando já existe aula.
- [x] (30/11) **Fórmulas desenhadas e aulas bonitas** (D-025): escrita `\( \)`/`\[ \]` vira MathML nativo (frações empilhadas, contas alinhadas no "=") em enunciado, alternativas e comentário (`app/ui/js/lib/mat.js`, sem biblioteca); comentário em parágrafos com tipografia de leitura; modelo de aula (`summa-aula/modelo.html`) com padrão visual obrigatório; prompts pedem a forma; habilidades não editadas se atualizam sozinhas (manifesto).
- [x] (01/12) **Fórmulas de cálculo, física, química e biologia** (D-036, D-037): matrizes, `cases`, `array` (Punnett), integrais, limites, derivadas, unidades, `\ce{…}` com setas de condição e ⇌ desenhada, isótopos; galeria de conferência em `ferramentas/galeria-formulas.html`.
- [x] (01/12) **Estruturas químicas desenhadas** (D-038): `[[mol:SMILES|modos|legenda]]` nas questões e `data-smiles` nas aulas; Lewis (elétrons de cada átomo em cor, íons entre colchetes), estrutural plana, condensada (com traços e em linha), bastão com cunhas, molecular e tipos de ligação (`app/ui/js/lib/mol.js`, próprio, sem biblioteca); galeria `ferramentas/galeria-moleculas.html` (90 conferências, inclusive R/S); comparação em `docs/pesquisa/ESTRUTURAS.md`.
- [ ] Estruturas: Haworth e Fischer (modelos fixos), geometria molecular (VSEPR), baralho do Anki gerado da galeria.
- [x] (03/12) **Ritmo** (D-045): passo da prova, folga no topo do simulado, avisos (atraso, 15 min, cartão-resposta), tempo por questão somando as visitas, "Onde foi o tempo" no resultado, "Seu ritmo" no painel.
- [ ] Simulado: pausa explícita, folha de respostas (marcar no fim).
- [x] (03/12) Atalhos visíveis (A–E, 1–3, Enter, →, K) numa dica no rodapé da sessão.
- [x] (29/11) Importar os pacotes baixados do site Órbita (taxonomia + imagens embutidas no mesmo .json).
- [x] (29/11) **Atualização automática** do app (plugin updater do Tauri lendo o GitHub Releases, instalador assinado). Receita: `docs/PUBLICAR-VERSAO.md`.
- [x] (30/11) **O atleta tem volta** (D-034): "já vista" só com gabarito visto; botão Pular; pergunta "você leu?" antes do gabarito quando confirma rápido demais; "Não li" (devolver, com desfazer); excluir partida descartada para sempre; apagar usuário. Corrigido o relógio da questão, que zerava a cada clique.
- [ ] Exportar/importar os dados de um usuário (levar para outro PC).
- [ ] PIN opcional por usuário (privacidade entre quem divide o computador).

## 1.0 — O tutor (06/12/2026) ✅
- [x] (06/12) **Tutor**: chance de aprovação por minuto com curva de aprendizagem, lote ótimo, espaçamento por assunto, ritmo do atleta e valor do ponto (D-049). `summa tutor`, API `tutor`.
- [x] (06/12) **Laboratório** de atletas sintéticos (`summa laboratorio`): o tutor empata com o oráculo e vence as outras políticas em 10 cenários.
- [x] (06/12) **Fluxo**: um botão, cada questão escolhida na hora pelo tutor, revisões intercaladas, "Por que esta questão" (D-050).
- [x] (06/12) Painel com "Próximo passo" e meta do dia; paleta de comandos Ctrl+K e atalhos "?" (D-051).
- [x] (06/12) **Foco** refeito: respiração contada (1→4 inspirando, 4→1 soltando), 5 padrões, Pomodoro com pausa longa, registro de hoje e 7 dias (D-052).
- [ ] Velocidade de aprender medida por atleta e por assunto (hoje é suposição igual para todos), quando houver 200+ respostas por assunto.
- [ ] Backtest do tutor com dados reais acumulados (o atleta que seguiu o Fluxo melhorou mais por hora?).

## 1.1 — Foco que registra tudo e estatísticas (06/12/2026) ✅
- [x] (06/12) **Blocos de foco** com começo, fim, pausas com motivo honesto, distrações, +5 min e nota do foco; Pomodoro e bloco livre; relógio na barra do topo que segue entre as telas; app fechado não vira estudo (D-053).
- [x] (06/12) **Bosque**: uma árvore nativa por bloco (espécie = disciplina, tamanho = minutos, seca = desistiu), por semana, mês, ano ou tudo.
- [x] (06/12) **Estatísticas** por dia, semana, mês, ano, últimos N dias e tudo: horas sem contar o mesmo minuto duas vezes, hora do dia, rotina (começo, fim, episódios, trecho sem parar), calendário, pausas e motivos, questões, disciplinas; o rating primeiro (D-054).
- [x] (06/12) **O que funciona para você**: acerto acima do esperado por hora do dia, cansaço e hábitos, com encolhimento e intervalo de 90%; horas na semana × rating com correlação e intervalo; sugestão de horário (D-054).
- [x] (06/12) **Retrospectiva** em cartões (dia, semana, mês, ano) e cartão "Como foi" no Painel.
- [x] (06/12) Respiração e meditação com a evidência de cada técnica (fontes) e estatística sem placar.
- [ ] Levar as descobertas para o tutor e o plano do dia (ex.: ranqueada no horário em que o atleta rende acima do esperado), quando houver 3 meses de dados reais.
- [ ] Guardar o relatório de um período como imagem ou PDF.

## 1.2 — O que você fez fica (10/12/2026) ✅
- [x] (10/12) **Descartar mostra o que sai**: partida a sério (3 respostas ou mais, mediana de 15 s ou mais) pede confirmação com questões, acerto e tempo; "Descartar todo o histórico" também (D-055).
- [x] (10/12) Trabalho a sério descartado aparece no Histórico e no Painel com **Restaurar** de uma vez (D-055).
- [x] (10/12) **Qual concurso?**: todos os concursos com a mesma medida (acerto, chance, nota provável, inéditas) e o peso em comum com o ativo, por assunto (D-056).
- [x] (10/12) Prova que já passou vira aviso no plano com "Escolher o próximo concurso" (D-056).

## 1.3 — Para quem começa do zero (10/12/2026) ✅
- [x] (10/12) **Escolher o concurso** ao criar o perfil: prova com data primeiro, a que já passou por último, e para quais outros o mesmo estudo serve (D-058).
- [x] (10/12) **Painel sem número não medido** no começo: "ainda não medido", mapa cinza, tempo da prova no lugar do ritmo, primeiros passos (D-058).
- [x] (10/12) **Reserva de outras bancas**: o Fluxo usa questões de outra banca no mesmo assunto do edital quando as da banca acabam ali; ranqueada e simulado não mudam (D-057).

## 1.4 — Matéria sem inflar (10/12/2026) ✅
- [x] (10/12) **Ranqueada por matéria**: você escolhe a matéria (ou o assunto), o Summa escolhe a questão; conta no rating da matéria e no geral só pelo peso dela (D-059).
- [x] (10/12) **Evidência escolhida não infla o geral**: treino por filtro, caderno, aula e por matéria medem só a disciplina e o nó (modelo 9, D-059).
- [x] (10/12) **Rating por disciplina** com a mesma conta do geral e incerteza honesta; delta da matéria na sessão (D-059).
- [x] (10/12) **Treino aberto**: treino, caderno e pontos fracos sem quantidade fixa; resultado conta só as feitas (D-059).
- [ ] Efeito "condição de prova" medido no simulado (resíduo do simulado × fora dele) aplicado à chance de aprovação, quando houver dados.

## 1.5 — Professor do tamanho do aluno (10/12/2026) ✅
- [x] (10/12) **Prompt de estudo pelo que aconteceu**: antes de responder (dicas em escada, sem resposta), errou (a IA pergunta como você pensou, ensina o que falta, variação conferida), dúvida, certeza (curto). Metade do tamanho (D-060).
- [x] (10/12) **Leva os dados do Summa**: certeza, tempo × passo da prova, causa, armadilha e o seu nível medido no assunto (D-060).
- [x] (10/12) **Volta para as questões**: depois do erro, 2 ou 3 questões reais do assunto no Summa (D-060).
- [x] (10/12) **Claude Code sem aula a cada clique**: aula em HTML só oferecida no erro em assunto fraco ou quando pedida (D-060).
- [x] (10/12) **Dica na ranqueada não conta**: pedir ajuda antes de responder tira a questão do rating, com aviso (D-060).

## 1.6 — Texto certo para todos (11/12/2026) ✅
- [x] (11/12) **Palavra em destaque de volta**: 100 questões que falavam de "palavra em destaque" sem o negrito, recuperado dos PDFs das provas (D-061).
- [x] (11/12) **Outros defeitos de extração**: ordinais, "norma-padrão", hífen de quebra de linha, ligaduras, glifos de fonte (− ≤ ≥), 8 questões de matemática reescritas pela imagem, 12 textos de apoio do INSS religados a 31 questões (D-061).
- [x] (11/12) **Correção chega a quem já usa**: `correcoes.json` na semente; o Summa reescreve só o que ninguém editou; nunca o gabarito (D-061).
- [x] (11/12) Banco de questões: trecho da lista sem os `**`.
- [x] (11/12) **Chance de cada concurso só com as respostas dele**: 30 respostas do BB não deixam mais firme a chance do INSS; aviso com as disciplinas nunca medidas e o peso delas (D-062).
- [ ] `inss-banco-ineditas-q0204` (LOAS e BPC) está com a taxonomia `etica.publica.codigo`: conferir a taxonomia do banco do INSS (uma resposta a ela mede Ética).
- [ ] ~40 itens do banco do INSS citam um texto que nunca veio no banco de origem (`inss-banco-ineditas`, ~31: q0005, q0009 "texto 2A1-I"…; `inss-banco-provas` q0020, q0038…): achar o texto na prova original ou suspender.
- [ ] Questões de matemática mostradas como texto transcrito da imagem: conferir sinais e frações que a extração pode ter perdido (a imagem aparece quando `mostrar_imagem`).
- [ ] Linhas logo abaixo de `[[img:]]` no mesmo bloco são só texto alternativo (não aparecem na tela): conferir se algum enunciado depende delas.

## 1.7 — O Fluxo vira treinador (11/12/2026) ✅
- [x] (11/12) **Pendências**: erro, branco, chute e acerto com ajuda da IA voltam na própria questão até o acerto com certeza, noutro dia e sem ajuda; lista na Revisão com Estudar; correção diz se virou, continua ou foi quitada (D-063).
- [x] (11/12) **Fluxo em blocos**: meta do dia no perfil (ou a da fase), blocos de até 40 min no seu ritmo, fim do bloco decidido, bloco extra opcional depois da meta (D-063).
- [x] (11/12) **Próximo passo** no painel e no resultado: bloco, revisão, ranqueada ou fim; o plano do dia dá baixa (D-063).
- [x] (11/12) **Pressa e cansaço** no meio do bloco: oferece encerrar e devolver as respostas corridas (D-063).

## 2.0 — Reengenharia: um botão, uma medida, app da web (12/12/2026)
- [x] Pasta `v2/` (a 1.x intacta): PWA offline em JS puro, eventos imutáveis no aparelho, estado = replay (D-064).
- [x] Tutor decide tudo por pontos na prova por minuto; medida única (TRI 3PL + Kalman em camadas), sem rating.
- [x] Telas: Início, Hoje, Treino, Simulado, Dossiê, Assuntos, Ajustes; IA do estudante por copiar e colar.
- [x] 45 testes (`node --test testes/`), laboratório do tutor, teste no navegador (celular e offline).
- [x] Migrador da 1.x (`v2/ferramentas/migrar_v1.py`, só leitura).
- [x] (12/12) **Publicada**: https://willianbtc.github.io/summa/ — `.github/workflows/pages.yml` roda os testes e publica `v2/app` a cada envio que mexe nela; sem internet conferido num Edge isolado (rede cortada: abre, prevê e treina).
- [x] (12/12) Primeira visita: o service worker não recarrega a página (apagava o cadastro) e o app guarda índice, catálogo e questões assim que assume.
- [ ] Abrir num celular de verdade (Android e iPhone) e instalar na tela inicial.
- [x] ~~Migrar o perfil do dono da 1.x~~: dispensado (12/12, ele decidiu começar do zero na 2.0).

## 2.1 — Placar da disputa e banco corrigido (13/12/2026)
- [x] Pendência de outra banca dorme: trocar do BB (Cesgranrio) para o INSS (Cebraspe) não serve mais as pendências do BB; BB e Caixa continuam se servindo (D-066).
- [x] Camada de correções do banco (`v2/ferramentas/correcoes.json`, 103): negrito recuperado, TeX, 7 tabelas refeitas em colunas, 27 figuras do INSS conferidas uma a uma, rodapés, duplicadas e suspensas, assuntos repetidos do BB fundidos (D-065).
- [x] Telas como placar da disputa: zonas, pista até o 1º lugar, distância em pontos e em questões, relatório do fim do bloco, simulado com zona e recorde, recordes sem sequência, visual de arena (D-067).
- [x] 47 testes; navegador com perfil novo (PC e celular 375 px): troca BB → INSS com o relógio adiantado, negrito, figuras, tabelas, fim do bloco, simulado.
- [ ] Comentários próprios para as 2.367 questões cujo comentário só repete o gabarito (a tela já chama a IA): adiado pelo dono em 13/12 pelo custo de tokens.
- [x] (13/12) Publicada (`4fcce92`). Logo depois o GitHub serviu arquivos vazios no Rio por mais de 15 min (tela em branco).
- [x] 2.1.1: o service worker só guarda arquivo cujo SHA-256 confere, senão segue a versão anterior; a página só oferece "Atualizar" se a versão nova responder; 48 testes; navegador com arquivo, conteúdo e `sw.js` esvaziados de propósito (D-068). Publicada (`f076d35`) e conferida no ar: 40 de 40 arquivos pelo hash; num Edge isolado o service worker instala e o app abre sem rede (`v2/ferramentas/conferir_no_ar.mjs`).

## F2 — Ciência
- [x] (30/11) **Não alcançadas** fora do modelo (D-028), auditoria só com inéditas, **armadilhas** dos distratores (D-029), painel sem número não medido + simulado diagnóstico (D-030), trava contra `summa.exe` velho e versão no relatório (D-031). Guia `COMO-FUNCIONA.md` e avaliação `pesquisa/AVALIACAO.md`.
- [x] (03/12) **Pool por nó** entre concursos da mesma banca na ranqueada, treino e sob medida (D-043).
- [x] (03/12) **Revisão com questão irmã**: o FSRS decide quando; a questão servida é uma inédita do mesmo nó/armadilha (D-044).
- [x] (03/12) **Dificuldade pela IA com protocolo** (régua "ancoras-1", tabela própria, `prompt-dificuldade`, habilidade `summa-dificuldade`) e auditoria pareada com × sem (D-046). Experimento: 25 questões de Matemática; veredito espera 30+ respostas.
- [x] (03/12) **Incidência incerta**: composição de assuntos sorteada numa Dirichlet em cada prova simulada (D-047).
- [x] (03/12) **Semana da prova** coerente com os dias que faltam: ensaio geral marcado, reta curta sem simulado nem ranqueadas, logística da prova (D-048).
- [x] (30/11) **Limiar ótimo de resposta no Cebraspe** a partir da calibração de certeza do próprio atleta (D-032). Também: redação na chance de aprovação, portão da Transpetro, meta conservadora; specs conferidas nos editais (D-033).
- [ ] Corrigir as specs do site Órbita com as mesmas correções do D-033.
- [ ] Calibração dos itens com os dados locais (máxima verossimilhança conjunta, só 1ª resposta) + **prior hierárquico por nó** da taxonomia.
- [ ] Otimizar os 21 parâmetros do FSRS por usuário com 400+ revisões (crate `fsrs` do open-spaced-repetition).
- [ ] Curva de cansaço na tela de resultado + ordem ótima de resolver os blocos ("acertos por minuto").
- [ ] **Ensaio geral** no horário real da prova (horário na spec) com folha de respostas.
- [x] (06/12) Pontos por hora: valor do estudo × velocidade com que o atleta melhora em cada assunto → **tutor** (D-049), validado no laboratório de atletas sintéticos.
- [ ] Validação da projeção para o dia da prova (backtest com os dados acumulados).
- [ ] TRI 2PL quando houver centenas de respostas por item (provável só com o site/rede).

## F3 — Comissão técnica de IA
- [ ] **Dossiê da banca** (só oficiais): assinatura de cada banca por assunto, distratores, verbos de comando.
- [ ] Gerador por lacuna (assunto do edital com < 10 questões) com verificação em duas passagens.
- [ ] Âncoras oficiais em simulados inéditos (equalização).
- [ ] **Ensinar de volta** (o atleta explica, a IA corrige) com registro no Summa.
- [ ] Servidor **MCP** do Summa (`summa mcp`): a IA chama ferramentas tipadas em vez da linha de comando.
- [ ] Relatório semanal gerado pelo treinador em `saida/` e mostrado no painel.
- [ ] Rotina pré-prova guiada (escrita expressiva, reavaliação da ativação, respiração).

## F4 — Universal
- [ ] Editor de spec no app (concurso novo sem escrever JSON).
- [ ] Banco de discursivas e temas de redação por banca; progresso por critério.
- [ ] Taxonomias para outras áreas (saúde, jurídica, fiscal, militar) e outros países.
- [ ] Interface em inglês/espanhol.

## F4.5 — Para todo mundo (01/12)
- [x] (01/12) O instalador já vem com o banco: questões, provas, concursos, imagens e aulas do projeto, sem dado de usuário (D-039). Quem já tinha pasta traz o que falta em IA e pasta.
- [x] (01/12) Prompts para IA gratuita (ChatGPT, Gemini, Claude) e para Claude Code, escolhidos no app; didática para iniciante total em todos (D-040).
- [ ] Colar no Summa o pacote JSON que a IA gratuita gerar (questões novas sem Claude Code).

## F5 — Código aberto
- [x] (29/11) Licença **AGPL-3.0-or-later** confirmada pelo dono; texto oficial em `LICENSE`.
- [x] (29/11) Repositório público: https://github.com/Willianbtc/summa
- [x] (03/12) CI com `cargo test` no GitHub (`.github/workflows/testes.yml`: motor, núcleo, linha de comando e sintaxe das telas).
- [ ] Releases com instalador assinado pelo CI; checagem pós-publicação (o `summa.exe` da pasta do atleta é o publicado?).
- [ ] Guia de contribuição e de "faça a sua versão com Claude Code".

## Tarefas que dependem do humano
- Baixar provas oficiais e editais de sites que bloqueiam automação (a IA organiza depois).
- Trazer resultados oficiais (nota de corte, 1º lugar) para recalibrar a chance de aprovação.
- Testar com um 2º usuário da família e anotar o que atrapalha.
