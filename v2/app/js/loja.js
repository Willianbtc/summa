// Loja: o estado do app em um lugar. Eventos entram (gravados no IndexedDB), o replay atualiza
// o estado, a previsão roda no Worker, as telas escutam. As telas nunca calculam nada sozinhas.

import * as DB from "./dados/db.js";
import { carregarConteudo } from "./dados/conteudo.js";
import { reconstruir, aplicar, fechar, incremental, exameDe, poolDe, dataDaProva } from "./motor/replay.js";
import { contexto, projecao, metaDiaria, assuntoDoItem } from "./motor/tutor.js";
import { entradaDaPrevisao, prever, valorDoPonto } from "./motor/previsao.js";
import { estimarRedacao, calibrarCe } from "./motor/regras.js";
import { treinavel } from "./motor/spec.js";
import { novoId, DIA, diaLocal, inicioDoDia } from "./motor/num.js";

export const VERSAO_APP = "2.1.3";

export const loja = {
  perfil: null, db: null, conteudo: null, eventos: [], s: null,
  extra: { questoes: [], concursos: [] },
  previsao: null, calculando: false,
};

const ouvintes = new Set();
export function ouvir(fn) { ouvintes.add(fn); return () => ouvintes.delete(fn); }
function avisar(o) { for (const f of ouvintes) { try { f(o); } catch (e) { console.error(e); } } }

// ---------------------------------------------------------------- perfil e conteúdo

export async function abrirPerfil(id) {
  if (loja.db) loja.db.fechar();
  DB.escolherPerfil(id);
  loja.perfil = DB.perfis().find((p) => p.id === id) || null;
  loja.db = await DB.abrir(id);
  loja.extra = await loja.db.ler("extra", { questoes: [], concursos: [] });
  loja.conteudo = await carregarConteudo(loja.extra);
  loja.eventos = await loja.db.eventos();
  loja.previsao = null;
  reconstruirTudo();
}

/** Recarrega o conteúdo (depois de importar questões). */
export async function recarregarConteudo() {
  loja.conteudo = await carregarConteudo(loja.extra);
  reconstruirTudo();
}

function reconstruirTudo() {
  loja.s = reconstruir(loja.conteudo, loja.eventos, Date.now());
  agendarPrevisao(50);
  avisar("estado");
}

// ---------------------------------------------------------------- eventos

/** Grava um evento e atualiza o estado. */
export async function registrar(dados) {
  const ev = { id: novoId(), t: Date.now(), ...dados };
  await loja.db.gravar(ev);
  loja.eventos.push(ev);
  // trocou de concurso: a previsão anterior é de outra prova (e o valor do ponto, de outras
  // disciplinas com o mesmo id); some na hora em vez de aparecer errada até o Worker responder
  if (ev.tipo === "alvo") { loja.previsao = null; pedido++; loja.calculando = false; }
  if (incremental(loja.s, ev)) {
    aplicar(loja.s, ev);
    fechar(loja.s, Date.now());
    avisar("estado");
  } else reconstruirTudo();
  agendarPrevisao();
  return ev;
}

/** Grava vários eventos em ordem (t crescente, 1 ms entre eles) e reconstrói uma vez. */
export async function registrarLote(lista) {
  const base = Math.max(Date.now(), loja.s?.ultimaT + 1 || 0);
  const evs = lista.map((d, k) => ({ id: novoId(base + k), t: base + k, ...d }));
  await loja.db.juntar(evs);
  loja.eventos.push(...evs);
  reconstruirTudo();
  return evs;
}

/** Junta eventos de outro aparelho/backup (união por id). */
export async function juntarEventos(evs) {
  const n = await loja.db.juntar(evs);
  if (n) {
    loja.eventos = await loja.db.eventos();
    reconstruirTudo();
  }
  return n;
}

export async function gravarExtra(extra) {
  loja.extra = extra;
  await loja.db.escrever("extra", extra);
  await recarregarConteudo();
}

// ---------------------------------------------------------------- leituras

export const exame = () => (loja.s?.alvo ? exameDe(loja.conteudo, loja.s.alvo.concurso) : null);

export function valorMap() {
  const v = loja.previsao && loja.previsao.concurso === exame()?.id ? loja.previsao.valor : null;
  return v ? new Map(v.map((x) => [x.id, x.valor])) : null;
}

/** Contexto do tutor agora. */
export function ctx(extra = {}) {
  const ex = exame();
  if (!ex) return null;
  return contexto(loja.s, ex, poolDe(loja.conteudo, ex), Date.now(), { valor: valorMap(), ...extra });
}

/** Questões por dia nos últimos 14 dias (medido, se houver 3 dias de uso; senão a meta). */
export function ritmoDiario(t = Date.now()) {
  const s = loja.s;
  const dias = [...s.dias.keys()].sort((a, b) => a - b);
  const dp = dataDaProva(s.alvo, t);
  const meta = Number(s.config.get("meta")) > 0 ? Number(s.config.get("meta")) : metaDiaria(dp ? (dp - t) / DIA : null);
  if (dias.length < 3) return { porDia: meta, medido: false, meta };
  const hoje0 = inicioDoDia(t);
  let n = 0, janela = 0;
  const primeiro = dias[0];
  for (let k = 0; k < 14; k++) {
    const d = new Date(hoje0);
    d.setDate(d.getDate() - k);
    const chave = diaLocal(d.getTime());
    if (chave < primeiro) break;
    janela++;
    n += s.dias.get(chave)?.n || 0;
  }
  return { porDia: janela ? n / janela : meta, medido: true, meta };
}

// ---------------------------------------------------------------- previsão (Worker)

let worker = null, pedido = 0, timer = null, pendentes = new Map();

function obterWorker() {
  if (worker !== null) return worker;
  try {
    worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
    worker.onmessage = (e) => {
      const p = pendentes.get(e.data.id);
      if (!p) return;
      pendentes.delete(e.data.id);
      e.data.erro ? p.falha(new Error(e.data.erro)) : p.ok(e.data.ok);
    };
    worker.onerror = () => { worker = false; };
  } catch {
    worker = false;
  }
  return worker;
}

function rodar(msg) {
  const w = obterWorker();
  if (w) return new Promise((ok, falha) => { pendentes.set(msg.id, { ok, falha }); w.postMessage(msg); });
  // sem Worker: roda aqui mesmo (mais lento, mas funciona)
  const hoje = prever(msg.E, { n: 2500, semente: 7 });
  const dia = msg.proj ? prever(msg.E, { n: 2500, semente: 7, ajuste: msg.proj.ajuste, sdExtra: msg.proj.sdExtra }) : null;
  const valor = valorDoPonto(msg.E, { n: 3000, semente: 11, ajuste: msg.proj?.ajuste, sdExtra: msg.proj?.sdExtra || 0 }).porDisc;
  return Promise.resolve({ hoje, dia, valor });
}

export function agendarPrevisao(ms = 900) {
  clearTimeout(timer);
  timer = setTimeout(() => calcularPrevisao().catch((e) => console.error(e)), ms);
}

async function calcularPrevisao() {
  const ex = exame();
  if (!ex) { loja.previsao = null; return; }
  const t = Date.now();
  const red = estimarRedacao(loja.s.redacoes, t, ex.spec);
  const cal = calibrarCe(loja.s.calibCe, ex.pontuacao);
  const E = entradaDaPrevisao(loja.s.est, ex, t, { redacao: red, calib: cal });
  const dp = dataDaProva(loja.s.alvo, t);
  const dias = dp ? Math.max(0, (dp - t) / DIA) : 0;
  const rit = ritmoDiario(t);
  const proj = projecao(ctx(), E, rit.porDia, dias);
  const id = ++pedido;
  loja.calculando = true;
  avisar("previsao");
  try {
    const res = await rodar({ id, E, proj: dias > 0 ? proj : null });
    if (id !== pedido || exame()?.id !== ex.id) return;
    loja.previsao = { ...res, ritmo: rit, dias, t, redacao: red, calib: cal, E, concurso: ex.id };
  } finally {
    if (id === pedido) { loja.calculando = false; avisar("previsao"); }
  }
}

// ---------------------------------------------------------------- simulados

function embaralhar(a, sorte = Math.random) {
  for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(sorte() * (i + 1)); [a[i], a[j]] = [a[j], a[i]]; }
  return a;
}

/** Monta e começa um simulado. modo: "prova" (anterior) | "edital" | "mini". */
export async function criarSimulado(modo, provaId = null) {
  const ex = exame();
  const c = loja.conteudo;
  let itens = [];
  let duracao = ex.duracao || null;
  let titulo = "";
  if (modo === "prova") {
    const pv = c.provas.get(provaId);
    itens = pv.itens.filter((id) => c.porId.has(id)).map((id) => {
      const q = c.catalogo[c.porId.get(id)];
      const A = assuntoDoItem(ex, q);
      return { q: id, d: q.c === ex.id ? q.d : A ? ex.disc[A.d].id : q.d };
    });
    duracao = pv.duracao_min || duracao;
    titulo = pv.titulo;
  } else {
    const fracao = modo === "mini" ? 0.25 : 1;
    const pool = poolDe(c, ex);
    const usados = new Set();
    for (const D of ex.disc) {
      const n = Math.max(D.n ? 1 : 0, Math.round(D.n * fracao));
      for (let k = 0; k < n; k++) {
        // assunto pela composição; questão inédita (própria > banca > reserva), sem repetir
        let u = Math.random(), A = D.assuntos[D.assuntos.length - 1];
        for (const x of D.assuntos) { u -= x.p; if (u <= 0) { A = x; break; } }
        const p = pool.get(A.id);
        const pega = (lista, inedita) => lista.find((i) => { const q = c.catalogo[i]; return !usados.has(q.id) && (!inedita || !loja.s.visto.has(q.id)) && !loja.s.contestadas.has(q.id); });
        let i = null;
        for (const inedita of [true, false]) {
          for (const lista of [p.proprias, p.banca, p.reserva]) { i = pega(embaralhar(lista.slice()), inedita); if (i != null) break; }
          if (i != null) break;
        }
        if (i == null) continue;
        const q = c.catalogo[i];
        usados.add(q.id);
        itens.push({ q: q.id, d: D.id });
      }
    }
    duracao = duracao ? Math.round(duracao * (itens.length / Math.max(1, ex.total))) : null;
    titulo = modo === "mini" ? "Mini simulado (¼ da prova)" : "Simulado pelo edital";
  }
  return registrar({ tipo: "simulado", sim: novoId(), concurso: ex.id, modo, prova: provaId, titulo, itens, duracao_min: duracao });
}

/** Questões treináveis do catálogo que servem a este concurso (para contagens nas telas). */
export function contarDisponiveis() {
  const ex = exame();
  if (!ex) return 0;
  const pool = poolDe(loja.conteudo, ex);
  let n = 0;
  for (const p of pool.values()) n += p.proprias.length + p.banca.length + p.reserva.length;
  return n;
}

export { treinavel };
