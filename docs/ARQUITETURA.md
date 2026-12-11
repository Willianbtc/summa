# Arquitetura do Summa

Em uma frase: **um motor de matemática pura em Rust, um núcleo que guarda tudo num SQLite na
pasta do atleta, e duas portas para o mesmo núcleo — as telas (app Tauri) e a linha de comando
(para a IA do estudante).**

```
                ┌──────────────────────────── pasta do atleta ─────────────────────────────┐
                │ summa.db · entrada/ · saida/ · concursos/ · aulas/ · midia/ · CLAUDE.md   │
                └───────────────▲───────────────────────────────▲──────────────────────────┘
                                │ SQLite (WAL)                   │ arquivos .json
┌──────────────┐   invoke   ┌───┴──────────────────────────┐   ┌─┴─────────────────────────┐
│ app/ui (HTML │──────────▶│ crates/nucleo                 │◀──│ IA do estudante            │
│ CSS JS puro) │  "summa"   │ api.rs · banco.rs · sessao.rs │   │ (Claude Code na pasta)     │
└──────────────┘  {acao}    │ analise.rs · importar.rs      │   │ usa `summa.exe` (crates/cli)│
   app/src-tauri            │ prompts.rs · pasta.rs         │   └────────────────────────────┘
   (janela, diálogos)       └───────────────┬──────────────┘
                                            │ chama
                            ┌───────────────▼──────────────┐
                            │ crates/motor (sem E/S)        │
                            │ medida · liga · fsrs · regras │
                            │ previsao · estudo · meta      │
                            └──────────────────────────────┘
```

## 1. Por que estas tecnologias
| Escolha | Motivo |
|---|---|
| **Rust** no motor e no núcleo | rápido (Monte Carlo de 4 mil provas e replay de milhares de respostas em milissegundos), seguro, um binário só, testes embutidos. Escala para projeto grande sem virar bagunça (tipos fortes) |
| **Tauri 2** para a janela | usa o WebView2 do Windows: instalador de ~3 MB, memória baixa, janela nativa e tela cheia. O mesmo código roda no macOS/Linux no futuro |
| **HTML/CSS/JS puro** nas telas (ES modules, sem build) | qualquer pessoa (ou IA) abre um arquivo e entende; nada de `node_modules`; o site Órbita provou o modelo |
| **SQLite** (rusqlite, embutido) | um arquivo, transações, consultas rápidas, legível por qualquer ferramenta; backup com `VACUUM INTO` |
| **JSON** para tudo o que entra | a IA do estudante escreve JSON muito bem; formatos em `FORMATOS.md` |

## 2. Camadas
### 2.1 `crates/motor` — a ciência (nenhuma E/S)
| Módulo | Conteúdo |
|---|---|
| `spec.rs` | spec do concurso (compatível com o Órbita), `Concurso` indexado, composição da prova, `mapa` assunto→nós do modelo, dificuldade média do banco |
| `medida.rs` | TRI 3PL (discriminação 1, chute fixo) + filtro de Kalman estendido em 3 camadas (geral → disciplina → nó), esquecimento (variância cresce, desvio volta à média com meia-vida de 150 dias), peso pela certeza, avaliação prequencial |
| `liga.rs` | rating (θ − 1σ), faixas Ferro → Summa ancoradas em acerto real, divisões e PDL, provisório, travamento de elite, rating de desempenho da partida |
| `regras.rs` | pontuação da banca, blocos, eliminatórias, anuladas, redação |
| `previsao.rs` | Monte Carlo do edital: 4 desfechos, 1º lugar, gabaritar, quantis, histograma, causa da eliminação |
| `estudo.rs` | valor do estudo (números aleatórios comuns), ganho marginal, dificuldade-alvo, horizonte (data oficial ou fictícia conservadora), projeção para o dia da prova |
| `fsrs.rs` | FSRS-6 por questão, erro com certeza = importante (95%), dia D (puxa a revisão para 2 dias antes) |
| `meta.rs` | metacognição (certeza × acerto, excesso de confiança, resolução), curva de cansaço |

### 2.2 `crates/nucleo` — dados e regras de uso
| Arquivo | Conteúdo |
|---|---|
| `esquema.rs` | tabelas (migração só por acréscimo, `PRAGMA user_version`) |
| `pasta.rs` | pasta do atleta, modelos embutidos (CLAUDE.md, habilidades), config em `%APPDATA%\Summa\config.json`, backup diário |
| `banco.rs` | usuários, concursos (com mapa para a taxonomia montado das próprias questões), itens para o motor, questão para a tela (gabarito só com `revelar`), busca, cadernos, marcações |
| `importar.rs` | pacotes Summa, cadernos do Órbita, specs, correções, importação completa do Órbita, pasta `entrada/` |
| `sessao.rs` | sessões: simulado, sob medida, avulsa (adaptativa), por matéria (avulsa com foco, D-059), treino, pontos fracos, revisão, caderno; responder; finalizar (nota pela banca, rating antes/depois, desempenho) |
| `analise.rs` | modelo de conhecimento × modelo ranqueado, rating, agenda FSRS, painel, armadilhas, plano do dia, série semanal de θ, relatório para a IA |
| `fluxo.rs` | Fluxo: próxima questão na hora, blocos com fim, sinais de pressa e cansaço, meta do dia, próximo passo (D-050, D-063) |
| `pendencias.rs` | pendências (erro, branco, chute, ajuda) e quando são quitadas; lista da tela Revisão (D-063) |
| `prompts.rs` | engenharia reversa da questão (avisa se já há aula), continuar aula, correção de discursiva/redação, leitura do bloco `<<<SUMMA … SUMMA>>>` |
| `aulas.rs` | biblioteca de `aulas/*.html`: lê o bloco `<script id="summa-aula">`, cache na tabela `aulas`, deduz concurso/assunto/taxon pelas questões, filtros |
| `api.rs` | **a API única das telas**: `despachar(estado, ação, args)` |

### 2.3 Portas
- `app/src-tauri` — janela, diálogo de pasta/arquivo, tela cheia, abrir no Explorer; repassa tudo ao `api.rs`.
- `crates/cli` (`summa.exe`) — comandos para a IA (`summa ajuda`) e `summa servir`, que serve as telas no navegador com o mesmo núcleo (desenvolvimento e testes automatizados).

## 3. Dois modelos por usuário (decisão central)
| | Modelo de **conhecimento** | Modelo **ranqueado** |
|---|---|---|
| Entra | todas as respostas (repetida pesa 0,35) | só a 1ª resposta a cada questão, em sessão ranqueada |
| Serve para | painel, previsão, pontos fracos, dificuldade-alvo | rating e faixa |
| Por quê | toda prática informa o que você sabe | rever questão mede memória do gabarito, não habilidade |

## 4. Fluxos principais
1. **Questão ranqueada**: sorteia o assunto pela composição do edital → escolhe questão inédita com acerto previsto ~65% (máxima informação) → responde com certeza → grava → rating antes/depois na hora.
2. **Simulado**: itens fixos (ou montados pelo edital), sem gabarito; ao finalizar, não respondidas viram "em branco", nota pela regra da banca, rating e desempenho.
3. **IA**: `summa desempenho` grava `saida/desempenho-*.json` → a IA decide → gera pacote em `entrada/` → o app importa em ≤ 5 s.
4. **Discursiva/redação**: resposta escrita → prompt de correção copiado → a IA devolve o bloco → colado (ou salvo em `entrada/`) → nota vira observação fracionária no modelo.

## 5. Como rodar
```powershell
# testes do motor e do núcleo
cargo test -p summa-motor -p summa-nucleo
# linha de comando
cargo run --release -p summa-cli -- ajuda
# telas no navegador (com uma pasta de testes)
cargo run --release -p summa-cli -- servir --porta 8790 --ui app/ui --pasta C:\caminho\pasta-de-teste
# app de Windows
cargo run --release -p summa-app
# instalador (precisa do CLI do Tauri: cargo install tauri-cli)
cargo tauri build --config app/src-tauri/tauri.conf.json
# ícones a partir dos SVG da marca
cargo run --release -p summa-ferramenta-marca
```
Dica desta máquina: `.cargo/config.toml` (fora do Git) põe a pasta `target` em `C:\summa-ferramentas\alvo` (caminho curto, fora do vault).

## 6. Como acrescentar
- **Concurso novo**: só dados (spec + questões). Receita na habilidade `summa-novo-concurso`.
- **Ação nova da tela**: função no núcleo → caso em `api.rs` → chamada `api("acao", {...})` na tela.
- **Tela nova**: arquivo em `app/ui/js/telas/`, entrada em `TELAS` de `app.js`.
- **Mudança no modelo**: teste em `crates/motor` primeiro; suba `VERSAO_MODELO` se números exibidos mudarem.
- **Tabela/coluna nova**: nova entrada em `MIGRACOES` (nunca editar as antigas).
