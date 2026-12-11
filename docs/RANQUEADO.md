# O ranqueado do Summa: visual de liga, justiça de xadrez

## 1. O problema
Ranqueados de jogos (o caso clássico é o do League of Legends) misturam duas coisas: medir a
habilidade e **prender o jogador**. Daí vêm o MMR escondido diferente dos pontos visíveis, as
séries de promoção, a perda amortecida, o bônus por vitórias seguidas e o decaimento feito para
obrigar a jogar. O rating do xadrez (Elo, Glicko no chess.com) nasceu para outra coisa: **prever
resultados**, e por isso é honesto.

O Summa quer o desejo de subir de faixa (Ferro → Summa) com a honestidade do xadrez.

## 2. Regras
| Regra | Como | Por quê |
|---|---|---|
| Um número só | o rating exibido é o próprio modelo; PDL = rating dentro da divisão (50 pontos = 100 PDL) | sem MMR escondido |
| Modelo de medida | TRI 3PL + Kalman (`crates/motor/src/medida.rs`): cada resposta é um duelo pessoa × questão, com a dificuldade e o acaso descontados | acertar fácil ≠ acertar difícil; chute não é saber |
| θ equivalente na prova | a habilidade uniforme que daria a mesma nota esperada no edital inteiro, com o peso de cada assunto | o rating é do concurso, não de um assunto isolado |
| Conservador | rating = rating(θ − 1σ): limite inferior de ~84% de confiança | sorte de principiante não sobe ninguém (TrueSkill, Herbrich et al. 2007) |
| Régua fixa | faixas ancoradas em acerto numa questão média de 5 alternativas | não depende de quantas pessoas jogam; um Diamante vale o mesmo sempre |
| 1ª resposta | só a primeira resposta a cada questão, em modo ranqueado, entra no modelo ranqueado | rever mede memória do gabarito (como no rating de problemas do chess.com) |
| Em classificação | provisório enquanto σ > 0,42 logit ou < 30 respostas ranqueadas | incerteza honesta |
| Inatividade | σ cresce com o tempo (esquecimento): o rating conservador cai devagar | é verdade estatística, não punição |
| Evidência escolhida | resposta a assunto que o próprio atleta escolheu (por matéria, treino por filtro, caderno, aula) mede a disciplina e o nó, nunca o nível geral (D-059) | quem treina só a matéria forte não sobe nas outras por tabela |
| Elite exige prova | Mestre ou acima precisa de simulado completo nos últimos 21 dias (senão trava em 1799) | rating de elite tem de ter sido medido em condição de prova |

## 3. Faixas
| Faixa | Rating mínimo | Acerto em questão média (5 alt.) |
|---|---:|---:|
| Ferro | 400 | 28% |
| Bronze | 600 | 36% |
| Prata | 800 | 48% |
| Ouro | 1000 | 60% |
| Platina | 1200 | 68% |
| Esmeralda | 1400 | 75% |
| Diamante | 1600 | 82% |
| Mestre | 1800 | 88% |
| Grão-Mestre | 2000 | 92% |
| Desafiante | 2200 | 95% |
| **Summa** | 2400 | 98% |

Ferro a Diamante têm divisões IV, III, II, I (50 pontos cada). No certo/errado e em formatos
com outro número de alternativas, a tela mostra o acerto equivalente (o acaso muda).

## 4. Partidas
- **Questão avulsa ranqueada**: escolhida para informar ao máximo (acerto previsto ~65%), com o assunto sorteado pela composição do edital (a mistura da prova real). O "+12/−9" aparece na hora.
- **Ranqueada por matéria** (D-059): você escolhe a matéria ou o assunto; o Summa escolhe a questão (inédita, ~65% previsto, assunto sorteado pelo peso dentro da matéria). Sem fim: pare depois de 1 questão se quiser. Conta inteira no **rating da matéria**; no geral, só pelo peso dela na prova (a camada geral não é tocada, ver "Evidência escolhida"). A sessão mostra os dois deltas.
- **Rating por disciplina**: a mesma conta do rating geral (θ equivalente e θ − 1σ), só com as vagas da disciplina. Uma matéria sozinha tem mais incerteza que a prova inteira, então começa abaixo do geral.
- **Simulado e sob medida**: contam só as questões inéditas para você. Em branco **omitida** (antes da última questão que você tocou) conta como "não sabia" (peso 0,7); em branco **não alcançada** (depois dela: o tempo acabou ou você parou) conta só na nota da partida e volta a ser inédita (D-028).
- **Rating de desempenho** da partida: máxima verossimilhança só com as respostas dela (o "performance rating" de torneio de xadrez).
- **Treino, pontos fracos, revisão, caderno, aula**: não mexem no rating (mas alimentam o modelo de conhecimento). No modelo de conhecimento, treino por filtro, caderno e aula entram como evidência escolhida (D-059): medem a disciplina e o nó, não o geral.
- **Treino de aula** (questão listada em `pratica` numa aula, respondida depois de a aula estar na pasta): nunca conta, em modo nenhum, e a ranqueada e o sob medida não a sorteiam. O método acabou de ser ensinado numa questão gêmea: a resposta mede o efeito da aula, não a habilidade no dia da prova. O aprendizado chega ao rating quando você acerta, dias depois, questões novas do mesmo assunto (D-042).
- **Ajuda da IA antes de responder** (ranqueada e por matéria): o botão "Estudar com a IA" numa questão ainda sem resposta avisa e marca a questão; a resposta dela não conta no rating ("não contou (com ajuda)"), e entra no modelo de conhecimento como evidência escolhida (modo `ajuda`: mede o assunto, não o geral). Só a questão marcada sai; as próximas contam normalmente (D-060).
- **Veredito do edital** ("Habilitado"/"Eliminado"): só numa prova com pelo menos 80% das questões do edital. Treino curto (aula, mini simulado) mostra "Nota do treino", sem mínimos por bloco, e não vale como o simulado completo que a faixa Mestre exige (D-042).

## 5. Limites conhecidos (e o próximo passo)
- Dificuldade dos itens ainda vem do rótulo/prior (`b0`); com poucos usuários a calibração empírica demora. Próximo: prior hierárquico por nó da taxonomia e calibração conjunta quando houver dados (ver `ROTEIRO.md`).
- Discriminação fixa (Rasch). Próximo: 2PL quando houver centenas de respostas por item.
- Questões de IA podem ter gabarito errado: o reporte e a anulação tiram a questão do rating retroativamente (replay).
- Questão de IA conta, mas a dificuldade dela é a que a própria IA disse: fica mais incerta (`vb` 1,0 em vez de 0,35) até ser medida, e cada resposta pesa uns 10% menos (D-042).
