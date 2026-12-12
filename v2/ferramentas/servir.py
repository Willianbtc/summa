#!/usr/bin/env python3
"""Abre o Summa 2.0 neste PC:  python -X utf8 ferramentas/servir.py [--porta 8792] [--sem-navegador]

Servidor estático da pasta `app/`, só em 127.0.0.1 (nada sai do PC), com os tipos certos de
arquivo (.js como JavaScript mesmo que o registro do Windows diga outra coisa, senão os módulos
não carregam) e sem cache (em localhost o app desliga o modo sem internet, para não servir
arquivo velho enquanto se mexe no código). Para usar no celular, publique `app/` numa hospedagem
estática com HTTPS.
"""
import argparse
import http.server
import os
import webbrowser
from pathlib import Path

APP = Path(__file__).resolve().parent.parent / "app"

TIPOS = {
    ".js": "text/javascript",
    ".mjs": "text/javascript",
    ".json": "application/json",
    ".webmanifest": "application/manifest+json",
    ".svg": "image/svg+xml",
    ".css": "text/css",
    ".html": "text/html",
}


class Servir(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, **TIPOS}

    def __init__(self, *args, **kw):
        super().__init__(*args, directory=str(APP), **kw)

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_message(self, *args):
        pass


def main():
    ap = argparse.ArgumentParser(description="Abre o Summa 2.0 neste PC.")
    ap.add_argument("--porta", type=int, default=int(os.environ.get("PORT", "8792")))
    ap.add_argument("--sem-navegador", action="store_true", help="não abre o navegador")
    a = ap.parse_args()
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", a.porta), Servir)
    url = f"http://localhost:{a.porta}"
    print(f"Summa 2.0 em {url}  (Ctrl+C para parar)", flush=True)
    if not a.sem_navegador:
        webbrowser.open(url)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
