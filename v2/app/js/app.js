// Casca do Summa 2: rotas por hash, menu (trilho no PC, barra embaixo no celular), service worker.
// Treino e simulado em andamento ocupam a tela inteira: nada de menu na hora de pensar.

import { h, limpar, simbolo, icone, erro, toast } from "./ui/base.js";
import { esconderDica } from "./ui/graficos.js";
import * as DB from "./dados/db.js";
import { loja, abrirPerfil, ouvir } from "./loja.js";

const TELAS = {
  inicio: () => import("./telas/inicio.js"),
  hoje: () => import("./telas/hoje.js"),
  treino: () => import("./telas/treino.js"),
  simulado: () => import("./telas/simulado.js"),
  dossie: () => import("./telas/dossie.js"),
  assuntos: () => import("./telas/assuntos.js"),
  ajustes: () => import("./telas/ajustes.js"),
};
const MENU = [["hoje", "Hoje", "hoje"], ["dossie", "Dossiê", "dossie"], ["assuntos", "Assuntos", "mapa"], ["simulado", "Simulado", "prova"], ["ajustes", "Ajustes", "ajustes"]];

const app = document.getElementById("app");
let atual = null;
let rodando = Promise.resolve();

export function ir(hash) {
  if (location.hash === hash) rotear();
  else location.hash = hash;
}

function rotear() {
  rodando = rodando.then(trocar, trocar);
  return rodando;
}

async function trocar() {
  const [caminho, query] = (location.hash.replace(/^#\/?/, "") || "hoje").split("?");
  const partes = caminho.split("/").filter(Boolean);
  let nome = TELAS[partes[0]] ? partes[0] : "hoje";
  const params = new URLSearchParams(query || "");
  try {
    const perfil = DB.perfilAtual();
    if (!perfil && nome !== "inicio") { location.replace("#/inicio?novo=1"); return; }
    if (perfil && (!loja.db || loja.perfil?.id !== perfil.id)) {
      if (!atual) limpar(app, h("div.carregando", h("div.girando"), "Abrindo…"));
      await abrirPerfil(perfil.id);
    }
    if (loja.s && !loja.s.alvo && nome !== "inicio") { location.replace("#/inicio"); return; }
    const mod = await TELAS[nome]();
    try { atual?.ctrl?.sair?.(); } catch (e) { console.error(e); }
    esconderDica();
    document.querySelectorAll(".modal-fundo").forEach((m) => m.remove());
    const telaCheia = nome === "inicio" || nome === "treino" || (nome === "simulado" && partes[1] && !loja.s?.sims.get(partes[1])?.entrega);
    const raiz = h("div");
    if (telaCheia) limpar(app, raiz);
    else {
      limpar(app, h("div.casca",
        h("nav.trilho", { "aria-label": "Menu" },
          h("div.marca", simbolo(30)),
          MENU.map(([id, rotulo, ic]) => h("a" + (id === nome ? ".ativo" : ""), { href: `#/${id}`, "aria-current": id === nome ? "page" : null }, icone(ic), rotulo))),
        h("main.principal", raiz)));
    }
    window.scrollTo(0, 0);
    const ctrl = await mod.default(raiz, params, partes);
    atual = { nome, ctrl };
  } catch (e) {
    erro(e);
    limpar(app, h("div.vazio", h("h2", "Algo deu errado"), h("p", String(e?.message || e)), h("button.botao", { on: { click: () => location.reload() } }, "Recarregar")));
  }
}

ouvir((motivo) => {
  if (atual?.ctrl?.atualizar && (motivo === "estado" || motivo === "previsao")) {
    try { atual.ctrl.atualizar(motivo); } catch (e) { console.error(e); }
  }
});

window.addEventListener("hashchange", rotear);
window.addEventListener("unhandledrejection", (e) => erro(e.reason));
window.addEventListener("error", (e) => { if (e.error) console.error(e.error); });

// ---------------------------------------------------------------- service worker (offline e atualização)

const emDesenvolvimento = ["localhost", "127.0.0.1"].includes(location.hostname) && !new URLSearchParams(location.search).has("sw");
if ("serviceWorker" in navigator && !emDesenvolvimento) {
  // recarrega só na troca de versão (a página já tinha service worker, ou o estudante tocou em
  // "Atualizar"). Na primeira instalação o clients.claim também troca o controlador, e recarregar
  // ali apagaria o que a pessoa está digitando no cadastro.
  const jaControlada = !!navigator.serviceWorker.controller;
  let pediuAtualizar = false;
  navigator.serviceWorker.register("./sw.js").then((reg) => {
    // O CDN já entregou o próprio sw.js vazio (D-068): um service worker vazio instala, não guarda
    // nada e não atende o "Atualizar". Só oferece a versão nova se ela responder a própria versão;
    // se não responder, pede o sw.js de novo daqui a um minuto (o novo substitui o que espera).
    const responde = (sw) => new Promise((ok) => {
      const canal = new MessageChannel();
      const prazo = setTimeout(() => ok(false), 3000);
      canal.port1.onmessage = (e) => { clearTimeout(prazo); ok(typeof e.data === "string" && e.data.startsWith("summa2-")); };
      sw.postMessage({ tipo: "versao" }, [canal.port2]);
    });
    const avisar = async (sw) => {
      if (!(await responde(sw))) { setTimeout(() => reg.update().catch(() => {}), 60 * 1000); return; }
      const barra = h("div.toast", "Versão nova do Summa pronta. ",
        h("button.botao.pequeno", { style: { marginLeft: "8px" }, on: { click: () => { pediuAtualizar = true; sw.postMessage({ tipo: "pular" }); } } }, "Atualizar"));
      let area = document.querySelector(".toasts");
      if (!area) document.body.append((area = h("div.toasts")));
      area.append(barra);
    };
    if (reg.waiting && navigator.serviceWorker.controller) avisar(reg.waiting);
    reg.addEventListener("updatefound", () => {
      const novo = reg.installing;
      novo?.addEventListener("statechange", () => { if (novo.state === "installed" && navigator.serviceWorker.controller) avisar(novo); });
    });
    setInterval(() => reg.update().catch(() => {}), 60 * 60 * 1000);
  }).catch((e) => console.warn("service worker:", e));
  let recarregou = false;
  navigator.serviceWorker.addEventListener("controllerchange", () => {
    if (jaControlada || pediuAtualizar) { if (!recarregou) { recarregou = true; location.reload(); } }
    else agendarPreCarga(); // primeira instalação: agora dá para guardar as questões
  });
} else if ("serviceWorker" in navigator) {
  // em desenvolvimento, um service worker antigo serviria arquivos velhos: tira e recarrega uma vez
  navigator.serviceWorker.getRegistrations().then(async (rs) => {
    if (!rs.length) return;
    await Promise.all(rs.map((r) => r.unregister()));
    for (const k of await caches.keys()) if (k.startsWith("summa2-")) await caches.delete(k);
    location.reload();
  }).catch(() => {});
}

// guarda as fatias de questões no cache quando sobra tempo (treino sem internet), uma vez por versão
let precarregando = false;
function preCarregarFatias() {
  const c = loja.conteudo;
  if (precarregando || !c || !navigator.onLine || navigator.connection?.saveData || !navigator.serviceWorker?.controller) return;
  const chave = "summa2:fatias:" + c.versao;
  if (localStorage.getItem(chave)) return;
  precarregando = true;
  const base = new URL("../conteudo/", import.meta.url);
  // índice, catálogo, questões e textos-base (as figuras ficam para "Guardar tudo", em Ajustes: são
  // a maior parte do peso). Índice e catálogo entram porque na primeira visita eles chegaram antes
  // do service worker assumir.
  const fila = [new URL("indice.json", base).href,
    ...[c.indice.catalogo, ...c.indice.fatias, c.indice.textos].filter(Boolean).map((f) => new URL(`${f.arquivo}?v=${f.hash}`, base).href)];
  let falhou = false;
  const um = async () => {
    while (fila.length) {
      try { const r = await fetch(fila.shift()); if (!r.ok) falhou = true; await r.arrayBuffer(); } catch { falhou = true; }
    }
  };
  Promise.all([um(), um()]).then(() => { precarregando = false; if (!falhou) localStorage.setItem(chave, "1"); });
}

// na abertura, a cada troca de tela (o perfil recém-criado já guarda) e quando o service worker assume
const agendarPreCarga = () => setTimeout(() => (window.requestIdleCallback || setTimeout)(preCarregarFatias), 4000);
rotear().then(agendarPreCarga);
window.addEventListener("hashchange", agendarPreCarga);
