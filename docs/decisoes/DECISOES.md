# Decisões técnicas do Summa

Uma linha de decisão + o porquê. Numeração permanente (nunca reaproveitar número).

| # | Data | Decisão | Por quê |
|---|---|---|---|
| D-001 | 29/11/2026 | Nome **Summa**, símbolo Σ com diamante dourado (**confirmado pelo dono em 29/11/2026**) | latim "o mais alto"; *summa cum laude*; a *Summa* de Santo Tomás (ordem total do conhecimento); Σ = soma (nota é soma); diamante = o ponto mais alto. Curto, sério, universal |
| D-002 | 29/11/2026 | Motor e núcleo em **Rust**; telas em HTML/CSS/JS puro; janela **Tauri 2** | velocidade e segurança no cálculo; front sem build legível por qualquer IA; instalador pequeno com WebView2; o Tauri já tinha sido usado nesta máquina (app do Órbita) |
| D-003 | 29/11/2026 | Motor sem E/S (`crates/motor`) | testável, auditável, reaproveitável (app, CLI, site no futuro via WebAssembly) |
| D-004 | 29/11/2026 | Banco **SQLite** local na pasta do atleta, migração só por acréscimo | um arquivo, legível, rápido, backup com `VACUUM INTO`; regra herdada do Órbita |
| D-005 | 29/11/2026 | Habilidade por **nó da taxonomia canônica** (geral → disciplina → nó), não por assunto da spec | um conhecimento vale em vários concursos; a spec mapeia seus assuntos para nós pelas próprias questões |
| D-006 | 29/11/2026 | **Dois modelos**: conhecimento (tudo, repetida pesa 0,35) × ranqueado (só 1ª resposta em modo ranqueado) | rating justo sem jogar fora a informação do treino |
| D-007 | 29/11/2026 | Rating = rating(θ − 1σ); faixas por acerto real; nova faixa **Summa** (98%) acima de Desafiante | conservador (TrueSkill), régua fixa, sem mecânica de vício; a nota máxima ganha nome próprio |
| D-008 | 29/11/2026 | Questão avulsa ranqueada: assunto sorteado pela composição do edital; questão inédita com acerto previsto ~65% | mede o nível na mistura real da prova, com máxima informação por questão |
| D-009 | 29/11/2026 | **Data fictícia conservadora**: 90 dias depois de escolher o concurso, nunca menos de 45 dias à frente | sem data, supor pouco tempo prepara melhor do que supor muito |
| D-010 | 29/11/2026 | Projeção para o dia da prova com ritmo encolhido para zero (prior 0,01 logit/dia) e retorno decrescente | evita prometer demais com poucos dados; sempre rotulada "projeção" |
| D-011 | 29/11/2026 | Previsão marcada como **provisória** abaixo de 30 respostas | incerteza honesta (com zero dados o modelo é só o candidato médio) |
| D-012 | 29/11/2026 | O Summa **não chama IA**: gera o prompt e lê o bloco `<<<SUMMA … SUMMA>>>`; a IA também pode escrever em `entrada/` | funciona com qualquer IA, sem chave; o estudante controla o que envia |
| D-013 | 29/11/2026 | **API única** das telas (`api.rs::despachar`), usada pelo Tauri e por `summa servir` | uma porta para testar e documentar; testes automáticos das telas no navegador |
| D-014 | 29/11/2026 | Importador do Órbita aplica a camada científica (`meta/questoes.json`: taxon, b0, origem, texto extraído) e copia imagens para `midia/orbita/` | aproveitar o melhor do site sem mexer nos JSON de origem |
| D-015 | 29/11/2026 | Origem: "inedita" do Órbita → `ia`; "curso" → `professor` | rótulos do pedido do dono (oficial, IA, professor) |
| D-016 | 29/11/2026 | Executável do app = `summa-app.exe`; da linha de comando = `summa.exe` | o Windows não diferencia maiúsculas: `Summa.exe` e `summa.exe` colidem |
| D-017 | 29/11/2026 | Licença **AGPL-3.0-or-later** (confirmada pelo dono em 29/11/2026) | "presente para a humanidade": qualquer um pode modificar, mas ninguém pode fechar o código e vender (nem como serviço web). Alternativa se o dono preferir liberdade total: MIT |
| D-018 | 29/11/2026 | Pasta `target` do Rust fora do vault (`C:\summa-ferramentas\alvo`, via `.cargo/config.toml` local) | caminho curto, não pesa no Obsidian |
| D-019 | 29/11/2026 | Backups diários automáticos do banco (14 mais recentes) em `backups/` | proteção sem nuvem, coerente com a escolha do dono |
| D-020 | 29/11/2026 | Reportar questão pode **suspender** na hora; reimportar o mesmo id tira a suspensão e resolve os reportes | questão de IA com gabarito errado não pode contaminar o rating; o conserto é da IA, o atleta só aponta |
| D-021 | 29/11/2026 | `summa.exe` vai embutido no instalador e o app copia para a pasta do atleta; a CLI usa a pasta atual se houver `summa.db` | a IA do estudante trabalha na pasta dele sem configurar PATH |
| D-022 | 29/11/2026 | Pacote do site Órbita num arquivo só: tipos `taxonomia` e `midias` (imagens em base64, só dentro de `midia/`) | o visitante baixa um .json e importa sem a pasta `site/dados`; sem dependência de rede no app (offline) |
| D-023 | 29/11/2026 | Atualização automática pelo GitHub Releases (`latest.json` + instalador assinado com minisign; chave privada fora do Git em `C:\summa-ferramentas\chaves`) | o dono quer que quem baixou receba as versões novas; a assinatura impede que alguém troque o instalador; o aviso só aparece no app e falha em silêncio sem internet |
| D-024 | 29/11/2026 | **Biblioteca de aulas**: metadados dentro da própria aula (`<script type="application/json" id="summa-aula">`), índice-cache na tabela `aulas` (migração v3, relido quando muda tamanho/data); a aula só aparece na sessão depois de responder; a prática da aula entra como pacote em `entrada/` | a IA escreve arquivo, nunca o banco (D-012); a aula é a fonte da verdade e sobrevive a qualquer banco; aulas antigas seguem visíveis como "sem vínculo"; a aula revela o gabarito, então esconder antes da resposta protege o rating justo; reaproveitar a aula em vez de pagar de novo pelos tokens |
