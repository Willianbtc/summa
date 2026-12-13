// Service worker do Summa 2 (gerado por ferramentas/montar_sw.py: não edite à mão).
// Casca: cache por versão (troca inteira a cada versão nova). Conteúdo: arquivos com ?v=hash são
// imutáveis (cache primeiro); indice.json sempre da rede quando houver (é por ele que as correções
// chegam); figuras guardadas na primeira vez que aparecem. Versões velhas do conteúdo são podadas.

const VERSAO = "summa2-008ce2d653";
const CONTEUDO = "summa2-conteudo";
const CASCA = [
  "css/summa.css",
  "img/apple-touch-icon.png",
  "img/icone-192.png",
  "img/icone-512.png",
  "img/icone-maskable-512.png",
  "img/icone.svg",
  "img/summa-simbolo.svg",
  "index.html",
  "js/app.js",
  "js/dados/backup.js",
  "js/dados/conteudo.js",
  "js/dados/db.js",
  "js/dados/prompts.js",
  "js/lib/mat.js",
  "js/lib/mol.js",
  "js/loja.js",
  "js/motor/conteudo.js",
  "js/motor/medida.js",
  "js/motor/memoria.js",
  "js/motor/num.js",
  "js/motor/previsao.js",
  "js/motor/regras.js",
  "js/motor/replay.js",
  "js/motor/spec.js",
  "js/motor/tutor.js",
  "js/telas/ajustes.js",
  "js/telas/assuntos.js",
  "js/telas/dossie.js",
  "js/telas/hoje.js",
  "js/telas/inicio.js",
  "js/telas/simulado.js",
  "js/telas/treino.js",
  "js/ui/base.js",
  "js/ui/disputa.js",
  "js/ui/graficos.js",
  "js/ui/texto.js",
  "js/worker.js",
  "manifest.webmanifest",
];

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
