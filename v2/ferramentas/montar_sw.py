"""Gera app/sw.js: lista dos arquivos da casca, o SHA-256 de cada um e a versão pelo hash deles.

Rode depois de mexer em qualquer arquivo de app/ (fora de conteudo/):
    python -X utf8 ferramentas/montar_sw.py
O teste testes/sw.test.mjs falha se o sw.js estiver desatualizado.

O SHA-256 é dos bytes crus, os mesmos que o servidor entrega (o .gitattributes força LF em toda
cópia do repositório; PNG é binário). O teste roda no GitHub antes de publicar, na mesma cópia que
vai ao ar: se um dia os bytes divergirem, nada é publicado (D-068).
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


def hash_do_arquivo(rel):
    return hashlib.sha256((RAIZ / rel).read_bytes()).hexdigest()[:16]


MODELO = r'''// Service worker do Summa 2 (gerado por ferramentas/montar_sw.py: não edite à mão).
// Casca: cache por versão (troca inteira a cada versão nova). Conteúdo: arquivos com ?v=hash são
// imutáveis (cache primeiro); indice.json sempre da rede quando houver (é por ele que as correções
// chegam); figuras guardadas na primeira vez que aparecem. Versões velhas do conteúdo são podadas.
// Nada entra no cache sem conferência (D-068): o CDN do GitHub Pages já serviu arquivo de 0 byte
// por minutos depois de uma publicação, ignorando "reload" e "no-cache"; guardar isso congelaria
// o app quebrado até a versão seguinte.

const VERSAO = "summa2-__VERSAO__";
const CONTEUDO = "summa2-conteudo";
const CASCA = __LISTA__;
const HASH = __HASH__;

async function sha256(buf) {
  const d = new Uint8Array(await crypto.subtle.digest("SHA-256", buf));
  let s = "";
  for (const b of d) s += b.toString(16).padStart(2, "0");
  return s;
}

const esperar = (ms) => new Promise((ok) => setTimeout(ok, ms));

// Baixa um arquivo da casca e confere com o SHA-256 desta versão. Tentar de novo só adianta se
// outro nó do CDN responder; se não bater, a instalação falha inteira, a versão anterior segue
// valendo e o navegador tenta de novo mais tarde (ao abrir o app ou no reg.update de hora em hora).
async function baixarConferido(url, hash) {
  for (let t = 0; t < 3; t++) {
    if (t) await esperar(2000 * t);
    const r = await fetch(new Request(url, { cache: "reload" })).catch(() => null);
    if (r && r.ok && (await sha256(await r.clone().arrayBuffer())).startsWith(hash)) return r;
  }
  throw new Error(`${url} chegou diferente do esperado (vazio ou velho): instalação adiada`);
}

self.addEventListener("install", (e) => {
  // "reload" pula o cache HTTP do navegador; o hash pega o que o CDN guardou (vazio ou de outra
  // versão: app.js novo com base.js velho quebraria a casca). Grava só com tudo conferido.
  e.waitUntil((async () => {
    const pares = await Promise.all([["./", HASH["index.html"]], ...CASCA.map((u) => [u, HASH[u]])]
      .map(async ([u, h]) => [u, await baixarConferido(u, h)]));
    const c = await caches.open(VERSAO);
    for (const [u, r] of pares) await c.put(u, r);
  })());
});

self.addEventListener("activate", (e) => {
  e.waitUntil((async () => {
    for (const k of await caches.keys()) if (k.startsWith("summa2-") && k !== VERSAO && k !== CONTEUDO) await caches.delete(k);
    await self.clients.claim();
  })());
});

self.addEventListener("message", (e) => {
  if (e.data && e.data.tipo === "pular") self.skipWaiting();
  // a página só oferece "Atualizar" se a versão nova responder (um sw.js vazio não responde)
  if (e.data && e.data.tipo === "versao") e.ports[0]?.postMessage(VERSAO);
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
  const r = await fetch(req, { cache: "no-cache" }).catch(() => null);
  if (r && r.ok) {
    const j = await r.clone().json().catch(() => null);
    if (j && Array.isArray(j.fatias)) { // índice inteiro: guarda e poda o conteúdo que ficou velho
      await cache.put(req, r.clone());
      podar(j).catch(() => {});
      return r;
    }
  }
  const c = await cache.match(req); // sem internet ou índice quebrado (vazio): vale o último bom
  if (c) return c;
  if (r) return r;
  throw new Error("sem internet e sem índice guardado");
}

// Conteúdo com ?v= só entra conferido (v é o começo do SHA-256 do arquivo); figura, se não vier vazia.
async function conferido(req, r) {
  if (!r || !r.ok) return false;
  const buf = await r.clone().arrayBuffer();
  if (!buf.byteLength) return false;
  const v = new URL(req.url).searchParams.get("v");
  return !v || (await sha256(buf)).startsWith(v);
}

async function cachePrimeiro(req, nome) {
  const cache = await caches.open(nome);
  const c = await cache.match(req);
  // a cópia guardada também é conferida: até a 2.1.0 entrava o que viesse, até arquivo vazio
  if (await conferido(req, c)) return c;
  if (c) await cache.delete(req);
  let r = await fetch(req);
  if (!(await conferido(req, r))) {
    // o cache HTTP do navegador pode ter guardado a cópia ruim: "reload" busca de novo e a substitui
    const r2 = await fetch(req.url, { cache: "reload" }).catch(() => null);
    // nenhuma conferiu: passa a mais nova sem guardar (a página decide se a cópia serve)
    if (!(await conferido(req, r2))) return r2 && r2.ok ? r2 : r;
    r = r2;
  }
  await cache.put(req, r.clone());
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
    texto = (MODELO.replace("__VERSAO__", v)
             .replace("__LISTA__", "[\n" + "".join(f'  "{x}",\n' for x in lista) + "]")
             .replace("__HASH__", "{\n" + "".join(f'  "{x}": "{hash_do_arquivo(x)}",\n' for x in lista) + "}"))
    (RAIZ / "sw.js").write_text(texto, encoding="utf-8", newline="\n")
    print(f"sw.js: {len(lista)} arquivos, versão {v}")


if __name__ == "__main__":
    main()
