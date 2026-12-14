// Service worker do Summa 2 (gerado por ferramentas/montar_sw.py: não edite à mão).
// Casca: cache por versão (troca inteira a cada versão nova). Conteúdo: arquivos com ?v=hash são
// imutáveis (cache primeiro); indice.json sempre da rede quando houver (é por ele que as correções
// chegam); figuras guardadas na primeira vez que aparecem. Versões velhas do conteúdo são podadas.
// Nada entra no cache sem conferência (D-068): o CDN do GitHub Pages já serviu arquivo de 0 byte
// por minutos depois de uma publicação, ignorando "reload" e "no-cache"; guardar isso congelaria
// o app quebrado até a versão seguinte.

const VERSAO = "summa2-7fc4a23667";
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
const HASH = {
  "css/summa.css": "7688208fb19ed159",
  "img/apple-touch-icon.png": "c7b9520c167006fd",
  "img/icone-192.png": "0a4f9794db0f8f57",
  "img/icone-512.png": "d51f2dac9f95b101",
  "img/icone-maskable-512.png": "437b9f5e30674cb2",
  "img/icone.svg": "c8d5f1c42c8fa0d8",
  "img/summa-simbolo.svg": "aac5b70a51e71180",
  "index.html": "5f3fe26d9e1e9ba0",
  "js/app.js": "c34f315fcebe3a42",
  "js/dados/backup.js": "80e4691e584d1fff",
  "js/dados/conteudo.js": "0b72061fd5cb397a",
  "js/dados/db.js": "499a40c87d20878b",
  "js/dados/prompts.js": "cc7a6c13905d8210",
  "js/lib/mat.js": "d48ee2e1d0663fce",
  "js/lib/mol.js": "9d243f9640180f30",
  "js/loja.js": "d1388a18a4c80921",
  "js/motor/conteudo.js": "e1b2d7ff110b557a",
  "js/motor/medida.js": "39a4c064a5aa4e7f",
  "js/motor/memoria.js": "c969bb362961896f",
  "js/motor/num.js": "11539ec42b0be2e5",
  "js/motor/previsao.js": "b319392ab4f8b30b",
  "js/motor/regras.js": "97f106a94cab1ac1",
  "js/motor/replay.js": "8cd2539acb7ee93c",
  "js/motor/spec.js": "fa5c50e3d994c4f7",
  "js/motor/tutor.js": "306a93e12f709f18",
  "js/telas/ajustes.js": "2b42fb92c50e5943",
  "js/telas/assuntos.js": "eea6dca8345f111b",
  "js/telas/dossie.js": "ed78fe5a22f6e30c",
  "js/telas/hoje.js": "f0eaef77e7584961",
  "js/telas/inicio.js": "597e75abc538130a",
  "js/telas/simulado.js": "b4ed2300234e30a0",
  "js/telas/treino.js": "ef8d5c3636d8e37d",
  "js/ui/base.js": "b974557709afd231",
  "js/ui/disputa.js": "b8ac93c8b1388c03",
  "js/ui/graficos.js": "2874381aa15f2344",
  "js/ui/texto.js": "ceb70eda0db6d856",
  "js/worker.js": "f00bd3ce7e762cfb",
  "manifest.webmanifest": "89a78de9587ca16a",
};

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
