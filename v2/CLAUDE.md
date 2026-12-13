# Regras para a IA que trabalha no Summa 2.0

App da web instalável (PWA), JavaScript puro em módulos, sem build e sem dependências. Fale em
pt-BR; comentários e textos de tela em português. A 1.x (Rust + Tauri) continua na pasta de cima,
intacta; a 2.0 lê dela só a semente de conteúdo (`../app/src-tauri/semente/`).

## Ler antes (só o necessário)
1. `docs/VISAO-2.md` — objetivo, o que saiu da 1.x e por quê.
2. `docs/MOTOR-2.md` — a matemática e onde está cada coisa.
3. O comentário no topo do arquivo que for mexer (cada arquivo do motor explica a parte dele).

## Comandos
- Testes: `node --test testes/` (rodar antes de terminar qualquer mudança).
- Depois de mexer em `app/`: `python -X utf8 ferramentas/montar_sw.py` (o teste `sw.test.mjs` cobra).
- Depois de publicar (uma vez, uns minutos depois do deploy): `node ferramentas/conferir_no_ar.mjs` confere pelo
  hash o que o site entrega e instala o service worker num Edge isolado (o painel do app não registra service worker em https).
- Conteúdo: `python -X utf8 ferramentas/gerar_conteudo.py` (lê a semente da 1.x, só leitura).
- Telas no navegador: `ferramentas/servir.py` (`.claude/launch.json` → `summa2`, porta 8792).
  Use um perfil de teste criado na hora; nunca dados reais de ninguém.

## Regras que não se quebram
1. **Nenhum concurso no código.** Tudo o que muda de concurso para concurso vem da spec.
2. **Só eventos.** O aparelho guarda eventos imutáveis; número calculado nunca é gravado. Mudou
   a regra de um evento? O replay inteiro precisa continuar valendo para eventos antigos.
3. **Id de questão nunca muda; questão não se apaga.** Questão com problema → `contestar`.
4. **Gabarito só depois de entregar** o simulado.
5. **Número exibido = modelo + teste + incerteza honesta.** Mudou a matemática? Teste primeiro;
   suba `VERSAO_MODELO` (`motor/replay.js`) se números exibidos mudarem.
6. **Um botão.** Nada de modo novo que transfira decisão ao estudante; o critério é pontos na
   prova por minuto. Nada de mecânica de vício nem número para proteger.
7. **Sem servidor, sem coleta, sem CDN, sem chave de IA.** CSP só `'self'`; a IA do estudante entra
   por copiar e colar (`dados/prompts.js`, blocos `<<<SUMMA … SUMMA>>>`).
8. Decisão técnica nova → linha em `../docs/decisoes/DECISOES.md`.
9. **Envio ao `main` publica sozinho** no GitHub Pages (`.github/workflows/pages.yml`, testes antes):
   commit e push só com o "sim" do dono. Nada de Release do GitHub para a 2.0 (o atualizador da
   1.x lê o `latest.json` da Release mais recente).
