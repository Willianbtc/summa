# Regras para a IA que trabalha no código do Summa

Summa: programa de Windows (Rust + Tauri) de treino por questões para concurso público. Fale em
pt-BR; comentários e textos de tela em português.

**Summa 2.0** (app da web, publicado em https://willianbtc.github.io/summa/) mora em `v2/`, com
regras próprias em `v2/CLAUDE.md`. Este arquivo vale para a 1.x.

## Ler antes (nesta ordem, só o necessário)
0. **`docs/COMO-FUNCIONA.md`** — o programa inteiro explicado para quem chega sem contexto (cada algoritmo com fórmula, parâmetros e arquivo). Para decidir o que melhorar: `docs/pesquisa/AVALIACAO.md` (fila recomendada).
1. `docs/VISAO.md` — objetivo e princípios que não se quebram.
2. `docs/ARQUITETURA.md` — mapa das camadas e "como acrescentar".
3. Mexeu em rating/medida? `docs/RANQUEADO.md` e o topo de `crates/motor/src/medida.rs`/`liga.rs`.
4. Formato de dados: `docs/FORMATOS.md`. Roteiro e status: `docs/ROTEIRO.md`. Decisões: `docs/decisoes/DECISOES.md`.

## Mapa rápido
| Caminho | O que é |
|---|---|
| `crates/motor/` | matemática pura (sem E/S): medida, liga, fsrs, regras, previsão, estudo, meta |
| `crates/nucleo/` | SQLite, pasta do atleta, importação, sessões, análises, prompts, **`api.rs` (API única das telas)** |
| `crates/cli/` | `summa.exe` (para a IA do estudante) e `summa servir` (telas no navegador) |
| `app/src-tauri/` | janela Tauri; só repassa para `api.rs` |
| `app/ui/` | telas: HTML/CSS/JS puro, ES modules, **sem build**; `js/app.js` (casca e rotas), `js/telas/*.js`, `js/lib/` |
| `modelos/pasta-do-atleta/` | arquivos copiados para a pasta do estudante (CLAUDE.md e habilidades da IA dele) |
| `marca/` | SVG da marca (fonte única); `ferramentas/marca` gera PNG/ICO |

## Comandos
- Testes: `cargo test -p summa-motor -p summa-nucleo` (rodar antes de terminar qualquer mudança no motor/núcleo).
- Versão que está rodando: `summa versao` (programa, modelo, esquema). Depois de compilar ou publicar, copie o `summa.exe` novo para a pasta do atleta (o app faz isso ao abrir, mas só o app instalado).
- App: `cargo run --release -p summa-app`. CLI: `cargo run --release -p summa-cli -- ajuda`.
- Testar telas no navegador: `summa servir --porta 8790 --ui app/ui --pasta <pasta de teste>` (nunca a pasta real do atleta).
- Mexeu em `app/ui/js/lib/mat.js` (fórmulas) ou `mol.js` (estruturas químicas)? `python -X utf8 ferramentas/sincronizar-mat.py` copia os dois para o modelo de aula (os testes `modelo_de_aula_tem_o_mat_atual` e `…_mol_atual` avisam). Confira o desenho em `ferramentas/galeria-formulas.html` e `ferramentas/galeria-moleculas.html` (servidas por `python -m http.server`; ambas contam sozinhas os erros).
- Nesta máquina a pasta `target` fica em `C:\summa-ferramentas\alvo` (`.cargo/config.toml` local, fora do Git); Rust em `~/.cargo/bin`.

## Regras que não se quebram
1. **Nenhum concurso no código.** Tudo o que muda de concurso para concurso vem da spec.
2. **Migração só por acréscimo** (`crates/nucleo/src/esquema.rs`): nova entrada em `MIGRACOES`, nunca editar as antigas. Id de questão nunca muda; questão não se apaga.
3. **Gabarito só com `revelar`**: no simulado, nada de correta/comentário antes de finalizar.
4. **Rating justo**: só a 1ª resposta em sessão ranqueada entra no modelo ranqueado; nada de mecânica de vício (ver `docs/RANQUEADO.md`).
5. **Número exibido = modelo + teste + incerteza honesta.** Mudou a matemática? Teste primeiro; suba `VERSAO_MODELO` se números exibidos mudarem.
6. **Front sem build e sem dependências externas** (sem CDN: o app roda offline e a CSP só permite `'self'`).
7. Decisão técnica nova → linha em `docs/decisoes/DECISOES.md`; tarefa concluída → `[x]` em `docs/ROTEIRO.md`.
8. Não ler, copiar nem publicar dados pessoais da pasta do atleta de ninguém.
