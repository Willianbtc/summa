# Publicar uma versão nova do Summa

Quem instalou o Summa recebe a versão nova sozinho: 8 s depois de abrir, o app lê
`https://github.com/Willianbtc/summa/releases/latest/download/latest.json`, mostra o aviso
"Summa X disponível" e, no clique, baixa, confere a assinatura, instala e reabre.

## A chave de assinatura (não perca, não publique)
- Privada: `C:\summa-ferramentas\chaves\summa-atualizacao.key` (fora do vault e do Git; sem senha).
- Pública: está em `app/src-tauri/tauri.conf.json` → `plugins.updater.pubkey`.
- **Guarde uma cópia da chave privada fora deste PC.** Sem ela, nenhuma versão nova é aceita pelos
  Summas já instalados (seria preciso pedir a todos que reinstalem à mão).

## Receita
1. Suba a versão nos dois lugares: `version` do `Cargo.toml` da raiz e de `app/src-tauri/tauri.conf.json`.
2. `cargo test -p summa-motor -p summa-nucleo` e `cargo build --release -p summa-cli`.
3. Copie `C:\summa-ferramentas\alvo\release\summa.exe` para `app/src-tauri/binarios/summa-x86_64-pc-windows-msvc.exe`.
3b. Gere o pacote inicial (o banco que vem no instalador, sem dado de usuário; D-039) a partir da
   **semente anterior + o site** (D-061). Nunca da pasta do atleta: ela guarda o texto antigo das
   questões, e a semente gerada dela desfaria as correções de quem já usa o Summa.
   ```bash
   S="<pasta temporária vazia>"; EXE=C:/summa-ferramentas/alvo/release/summa.exe
   cp -r app/src-tauri/semente "$S/geradora"
   SUMMA_SEMENTE="$S/nada" $EXE importar-orbita "<Orbita site>/site/dados" --pasta "$S/geradora"
   SUMMA_SEMENTE="$S/nada" $EXE gerar-semente app/src-tauri/semente --pasta "$S/geradora"
   ```
   Confira os números que ele imprime. `correcoes` conta as questões e textos que mudaram desde a
   semente anterior (acumulado): só pode crescer com correções que você fez. O `correcoes.json`
   vai no instalador junto com o banco. Aula ou questão que só exista na pasta do atleta: copie a
   aula para `$S/geradora/aulas/` e importe a questão na geradora antes do `gerar-semente`.
4. Em `app/`, com a chave no ambiente:
   ```bash
   export TAURI_SIGNING_PRIVATE_KEY='C:\summa-ferramentas\chaves\summa-atualizacao.key'
   export TAURI_SIGNING_PRIVATE_KEY_PASSWORD=''
   "/c/Users/Willian Wallace/Desktop/Willian Wallace/04 Projetos/Orbita site/apps/windows/node_modules/.bin/tauri.cmd" build
   ```
   Sai `Summa_<v>_x64-setup.exe` e o `.sig` em `C:\summa-ferramentas\alvo\release\bundle\nsis\`.
5. `python -X utf8 ferramentas/versao/latest_json.py "o que mudou"` → `ferramentas/saida/latest.json`.
6. Commit, tag `v<v>`, push; no GitHub crie a Release `v<v>` e anexe os 3 arquivos
   (instalador, `.sig`, `latest.json`). A Release precisa ser a "Latest".
