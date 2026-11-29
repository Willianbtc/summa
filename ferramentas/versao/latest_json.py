"""Gera o latest.json que o Summa instalado lê para se atualizar sozinho.

Uso (depois do `tauri build` com a chave de assinatura):
    python -X utf8 ferramentas/versao/latest_json.py "Notas da versão"

Lê a versão do app/src-tauri/tauri.conf.json e a assinatura do instalador em
C:\\summa-ferramentas\\alvo\\release\\bundle\\nsis\\ e grava ferramentas/saida/latest.json.
Envie o instalador, o .sig e o latest.json para a Release `v<versão>` no GitHub.
Receita completa: docs/PUBLICAR-VERSAO.md.
"""
import datetime
import json
import os
import sys

RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
NSIS = os.environ.get("SUMMA_NSIS", r"C:\summa-ferramentas\alvo\release\bundle\nsis")
REPO = "Willianbtc/summa"

conf = json.load(open(os.path.join(RAIZ, "app", "src-tauri", "tauri.conf.json"), encoding="utf-8"))
versao = conf["version"]
instalador = f"Summa_{versao}_x64-setup.exe"
sig = os.path.join(NSIS, instalador + ".sig")
if not os.path.exists(sig):
    sys.exit(f"falta {sig}: rode o tauri build com TAURI_SIGNING_PRIVATE_KEY")

dados = {
    "version": versao,
    "notes": sys.argv[1] if len(sys.argv) > 1 else f"Summa {versao}",
    "pub_date": datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z"),
    "platforms": {
        "windows-x86_64": {
            "signature": open(sig, encoding="utf-8").read().strip(),
            "url": f"https://github.com/{REPO}/releases/download/v{versao}/{instalador}",
        }
    },
}
saida = os.path.join(RAIZ, "ferramentas", "saida")
os.makedirs(saida, exist_ok=True)
with open(os.path.join(saida, "latest.json"), "w", encoding="utf-8", newline="\n") as f:
    json.dump(dados, f, ensure_ascii=False, indent=2)
print(f"latest.json da versão {versao} em {saida}")
