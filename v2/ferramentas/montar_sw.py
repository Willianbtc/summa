"""Gera app/sw.js: lista dos arquivos da casca + versão pelo hash deles.

Rode depois de mexer em qualquer arquivo de app/ (fora de conteudo/):
    python -X utf8 ferramentas/montar_sw.py
O teste testes/sw.test.mjs falha se o sw.js estiver desatualizado.
"""
import hashlib
import pathlib

RAIZ = pathlib.Path(__file__).resolve().parent.parent / "app"
EXT = {".js", ".css", ".html", ".webmanifest", ".png", ".svg"}


def arquivos_da_casca():
    out = []
    for p in sorted(RAIZ.rglob("*")):
        rel = p.relative_to(RAIZ).as_posix()
        if not p.is_file() or rel.startswith("conteudo/") or rel == "sw.js" or p.suffix not in EXT:
            continue
        out.append(rel)
    return out


def versao(lista):
    h = hashlib.sha256()
    for rel in lista:
        h.update(rel.encode())
        h.update((RAIZ / rel).read_bytes().replace(b"\r\n", b"\n"))  # CRLF do Windows = LF do servidor
    return h.hexdigest()[:10]


MODELO = r'''// Service worker do Summa 2 (gerado por ferramentas/montar_sw.py: não edite à mão).
// Casca: cache por versão (troca inteira a cada versão nova). Conteúdo: arquivos com ?v=hash são
// imutáveis (cache primeiro); indice.json sempre da rede quando houver (é por ele que as correções
// chegam); figuras guardadas na primeira vez que aparecem. Versões velhas do conteúdo são podadas.

const VERSAO = "summa2-__VERSAO__";
const CONTEUDO = "summa2-conteudo";
const CASCA = __LISTA__;

self.addEventListener("install", (e) => {
  // "reload" pula o cache HTTP do navegador (o GitHub Pages guarda 10 min): a versão nova nunca
  // guarda arquivo da versão velha (app.js novo com base.js velho quebraria a casca).
  e.waitUntil(caches.open(VERSAO).then((c) => c.addAll(["./", ...CASCA].map((u) => new Request(u, { cache: "reload" })))));
});

self.addEventListener("activate", (e) => {
  e.waitUntil((async () => {
    for (const k of await caches.keys()) if (k.startsWith("summa2-") && k !== VERSAO && k !== CONTEUDO) await caches.delete(k);
    await self.clients.claim();
  })());
});

self.addEventListener("message", (e) => {
  if (e.data && e.data.tipo === "pular") self.skipWaiting();
});

async function podar(indice) {
  const validos = new Set([indice.catalogo, indice.textos, ...indice.fatias].map((f) => `${f.arquivo}?v=${f.hash}`));
  const cache = await caches.open(CONTEUDO);
  for (const req of await cache.keys()) {
    const u = new URL(req.url);
    if (!u.searchParams.has("v")) continue;
    const rel = u.pathname.slice(u.pathname.indexOf("/conteudo/") + 10) + u.search;
    if (!validos.has(rel)) await cache.delete(req);
  }
}

async function indice(req) {
  const cache = await caches.open(CONTEUDO);
  try {
    const r = await fetch(req, { cache: "no-cache" });
    if (r.ok) {
      await cache.put(req, r.clone());
      r.clone().json().then(podar).catch(() => {});
    }
    return r;
  } catch {
    const c = await cache.match(req);
    if (c) return c;
    throw new Error("sem internet e sem índice guardado");
  }
}

async function cachePrimeiro(req, nome) {
  const cache = await caches.open(nome);
  const c = await cache.match(req);
  if (c) return c;
  const r = await fetch(req);
  if (r.ok) cache.put(req, r.clone());
  return r;
}

self.addEventListener("fetch", (e) => {
  const req = e.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;
  if (url.pathname.includes("/conteudo/")) {
    e.respondWith(url.pathname.endsWith("/indice.json") ? indice(req) : cachePrimeiro(req, CONTEUDO));
    return;
  }
  if (req.mode === "navigate") {
    e.respondWith(caches.match("./", { cacheName: VERSAO }).then((c) => c || fetch(req)).catch(() => fetch(req)));
    return;
  }
  e.respondWith(caches.match(req, { cacheName: VERSAO, ignoreSearch: true }).then((c) => c || fetch(req)));
});
'''


def main():
    lista = arquivos_da_casca()
    v = versao(lista)
    texto = MODELO.replace("__VERSAO__", v).replace("__LISTA__", "[\n" + "".join(f'  "{x}",\n' for x in lista) + "]")
    (RAIZ / "sw.js").write_text(texto, encoding="utf-8", newline="\n")
    print(f"sw.js: {len(lista)} arquivos, versão {v}")


if __name__ == "__main__":
    main()
