// Replay: o estado do atleta é uma função pura de (conteúdo, eventos).
//
// O banco não guarda números calculados: guarda só o que aconteceu (eventos imutáveis, só por
// acréscimo). Habilidade, pendências, ritmo, simulados e a curva de evolução saem daqui, sempre
// do zero e sempre iguais. Consequências:
//  - desfazer = um evento "anular" (nada se apaga);
//  - gabarito corrigido no conteúdo vale para o passado inteiro na próxima abertura;
//  - dois aparelhos sincronizam pela união dos eventos (por id), sem conflito;
//  - modelo novo = reprocessar; não há migração de números.
//
// Eventos (todos com id, t em ms, tipo):
//   alvo      {concurso, dataProva|null}           escolhe/troca o concurso (data null = fictícia)
//   resposta  {q, marcada|null, certeza, ms, ajuda, foco, sim}
//   simulado  {sim, concurso, modo (prova|edital|mini), prova, itens:[{q,d}], duracao_min}
//   entrega   {sim, alcancado}                     fecha o simulado (só aí o gabarito aparece)
//   redacao   {nota, max, tema}
//   contestar {q, motivo}                          questão com problema: sai do treino e do modelo
//   config    {k, v}
//   anular    {alvo: id do evento}

import { DIA, diaLocal, inicioDoDia, clamp, acaso } from "./num.js";
import * as M from "./medida.js";
import * as Mem from "./memoria.js";
import { chaveDoItem, prepararExame, montarPool } from "./spec.js";
import { pontuar, provaCompleta } from "./regras.js";
import { pontosEsperados } from "./previsao.js";

export const VERSAO_MODELO = "2.0";
export const MEIA_VIDA_PRATICA = 150;

/** Tempo mínimo para ter lido a questão (15 palavras/s, entre 1,5 e 8 s). Mais rápido = chute. */
export const leituraMinimaMs = (q) => clamp((q.w || 0) / 15, 1.5, 8) * 1000;

/** Data da prova em vigor: a real, ou a fictícia (90 dias depois da escolha, nunca a menos de 45 dias). */
export function dataDaProva(alvo, t) {
  if (!alvo) return null;
  if (alvo.dataProva) return alvo.dataProva;
  return Math.max((alvo.desde || t) + 90 * DIA, inicioDoDia(t) + 45 * DIA);
}

export function exameDe(conteudo, id) {
  if (!id) return null;
  if (!conteudo._exames) conteudo._exames = new Map();
  let e = conteudo._exames.get(id);
  if (e === undefined) {
    const spec = conteudo.specs.get(id);
    e = spec ? prepararExame(spec, conteudo.catalogo) : null;
    conteudo._exames.set(id, e);
  }
  return e;
}

export function poolDe(conteudo, exame) {
  if (!conteudo._pools) conteudo._pools = new Map();
  let p = conteudo._pools.get(exame.id);
  if (!p) { p = montarPool(exame, conteudo.catalogo); conteudo._pools.set(exame.id, p); }
  return p;
}

const ordenar = (evs) => [...evs].sort((a, b) => a.t - b.t || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));

export function novoReplay(conteudo, anulados = new Set(), alvoFinal = null, contestadasFinal = new Set()) {
  return {
    conteudo, anulados, alvoFinal, contestadasFinal,
    exameFinal: alvoFinal ? exameDe(conteudo, alvoFinal.concurso) : null,
    est: M.novoEstado(), mem: Mem.novaMemoria(),
    alvo: null, visto: new Set(), pratica: new Map(), ritmo: new Map(),
    respostas: [], dias: new Map(), sims: new Map(), redacoes: [], contestadas: new Map(), config: new Map(),
    calibCe: [], ultimoDia: null, ultimaT: 0, nEventos: 0,
  };
}

/** Reconstrói tudo a partir dos eventos. */
export function reconstruir(conteudo, eventos, agora = Date.now()) {
  const ord = ordenar(eventos);
  const tipos = new Map(ord.map((e) => [e.id, e.tipo]));
  const anulados = new Set();
  for (const e of ord) if (e.tipo === "anular" && e.alvo && tipos.get(e.alvo) !== "anular") anulados.add(e.alvo);
  let alvoFinal = null;
  const contestadas = new Set();
  for (const e of ord) {
    if (anulados.has(e.id)) continue;
    if (e.tipo === "alvo") alvoFinal = e;
    else if (e.tipo === "contestar" && e.q) contestadas.add(e.q);
  }
  // questão contestada sai da medida inteira, inclusive das respostas dadas antes da contestação
  const s = novoReplay(conteudo, anulados, alvoFinal, contestadas);
  for (const e of ord) aplicar(s, e);
  fechar(s, agora);
  return s;
}

/** Um evento novo pode ser aplicado sem reconstruir tudo? (anular, contestar e troca de alvo pedem o replay inteiro) */
export const incremental = (s, ev) => ev.tipo !== "anular" && ev.tipo !== "alvo" && ev.tipo !== "contestar" && ev.t >= s.ultimaT;

function novoDia() {
  return { n: 0, certas: 0, ms: 0, esperado: null, max: null };
}

function fecharDia(s, dia, tFim) {
  if (!s.exameFinal) return;
  const d = s.dias.get(dia);
  if (!d) return;
  const pe = pontosEsperados(s.est, s.exameFinal, tFim);
  d.esperado = pe.total;
  d.max = pe.max;
}

/** Fecha o estado em "agora": a foto do dia de hoje entra na curva. */
export function fechar(s, agora) {
  if (s.ultimoDia !== null) fecharDia(s, s.ultimoDia, Math.max(agora, s.ultimaT));
}

export function aplicar(s, ev) {
  if (s.anulados.has(ev.id) || ev.tipo === "anular") return;
  const dia = diaLocal(ev.t);
  if (s.ultimoDia !== null && dia !== s.ultimoDia) fecharDia(s, s.ultimoDia, inicioDoDia(ev.t) - 1);
  s.ultimoDia = dia;
  s.nEventos++;
  switch (ev.tipo) {
    case "alvo":
      s.alvo = { concurso: ev.concurso, dataProva: ev.dataProva || null, desde: ev.t };
      break;
    case "resposta":
      responder(s, ev);
      break;
    case "simulado":
      if (!s.sims.has(ev.sim)) s.sims.set(ev.sim, { def: ev, resp: new Map(), entrega: null });
      break;
    case "entrega":
      entregar(s, ev);
      break;
    case "redacao":
      if (ev.max > 0) s.redacoes.push({ id: ev.id, t: ev.t, x: clamp(ev.nota / ev.max, 0, 1), nota: ev.nota, max: ev.max, tema: ev.tema || "" });
      break;
    case "contestar":
      s.contestadas.set(ev.q, { id: ev.id, t: ev.t, motivo: ev.motivo || "" });
      break;
    case "config":
      s.config.set(ev.k, ev.v);
      break;
  }
  if (ev.t > s.ultimaT) s.ultimaT = ev.t;
}

function responder(s, ev) {
  const i = s.conteudo.porId.get(ev.q);
  if (i == null) return;
  const q = s.conteudo.catalogo[i];
  const branco = ev.marcada == null;
  const y = branco ? null : q.g === ev.marcada ? 1 : 0;
  const sim = ev.sim ? s.sims.get(ev.sim) : null;
  if (sim && sim.entrega && !ev.interna) return; // resposta depois da entrega não vale
  const reg = {
    id: ev.id, t: ev.t, q: q.id, i, y, branco, marcada: ev.marcada ?? null,
    certeza: branco ? null : ev.certeza || "sei", ms: ev.ms || 0, ajuda: !!ev.ajuda, foco: ev.foco || null,
    sim: ev.sim || null, p: null, w: 0, causa: null, inedita: !s.visto.has(q.id), modelo: false,
  };
  if (sim) sim.resp.set(q.id, reg);
  s.respostas.push(reg);
  const dia = diaLocal(ev.t);
  let d = s.dias.get(dia);
  if (!d) s.dias.set(dia, (d = novoDia()));
  d.n++;
  if (y === 1) d.certas++;
  d.ms += Math.min(reg.ms, 15 * 60000);
  const fora = (q.x || 0) & 1 || s.contestadasFinal.has(q.id) || !(q.tp === "me" || q.tp === "ce");
  if (fora) { s.visto.add(q.id); return; }

  const rapido = !branco && reg.ms > 0 && reg.ms < leituraMinimaMs(q);
  const cert = rapido ? "chutei" : reg.certeza;
  const R = Mem.retencao(s.mem, q.id, ev.t);
  let w = branco ? M.P.W_BRANCO : y ? M.P.W_ACERTO[cert] ?? 1 : 1;
  if (!reg.inedita) w *= 0.5 * (1 - R);
  if (reg.ajuda) w *= 0.3;
  const { no, raiz } = chaveDoItem(q);
  reg.p = M.atualizar(s.est, {
    no, raiz, b: q.b || 0, c: acaso(q.tp, q.k), y: y ? 1 : 0, w, t: ev.t,
    foco: !!reg.foco, auditar: reg.inedita && !reg.ajuda && !rapido,
  });
  reg.w = w;
  reg.modelo = true;
  reg.rapido = rapido;
  const st = Mem.registrar(s.mem, q.id, { t: ev.t, y: y ? 1 : 0, branco, certeza: cert, ajuda: reg.ajuda, rapido }, dataDaProva(s.alvo, ev.t));
  reg.causa = st.pend ? st.causa : null;

  const pr = s.pratica.get(no);
  if (pr) {
    pr.n = pr.n * Math.pow(2, -(ev.t - pr.t) / DIA / MEIA_VIDA_PRATICA) + 1;
    pr.t = ev.t;
  } else s.pratica.set(no, { n: 1, t: ev.t, raiz });

  if (!branco && !reg.rapido && reg.ms >= 3000 && reg.ms <= 15 * 60000) { // chute por pressa não mede ritmo de resolução
    const r = s.ritmo.get(raiz) || { n: 0, ml: 0, ms: [] };
    const a = Math.max(1 / (r.n + 1), 0.1);
    r.ml += a * (Math.log(reg.ms / 1000) - r.ml);
    r.n++;
    r.ms.push(reg.ms);
    if (r.ms.length > 60) r.ms.shift();
    s.ritmo.set(raiz, r);
  }
  if (q.tp === "ce" && reg.inedita && !branco && !reg.ajuda) s.calibCe.push({ y: y ? 1 : 0, nivel: cert === "chutei" ? 0 : cert === "acho" ? 1 : 2 });
  s.visto.add(q.id);
}

function entregar(s, ev) {
  const sim = s.sims.get(ev.sim);
  if (!sim || sim.entrega) return;
  const itens = sim.def.itens || [];
  const alc = ev.alcancado ?? itens.length - 1;
  itens.forEach((it, k) => {
    if (sim.resp.has(it.q) || k > alc) return;
    // deixada em branco antes do ponto alcançado: não sabia (entra no modelo e vira pendência)
    responder(s, { id: `${ev.id}:${k}`, t: ev.t, q: it.q, marcada: null, sim: ev.sim, ms: 0, interna: true });
  });
  const exame = exameDe(s.conteudo, sim.def.concurso);
  let nota = null, completa = false;
  if (exame) {
    const corr = itens.map((it) => {
      const r = sim.resp.get(it.q);
      const i = s.conteudo.porId.get(it.q);
      const q = i == null ? null : s.conteudo.catalogo[i];
      return { d: it.d, y: r && !r.branco ? r.y : null, anulada: !!((q?.x || 0) & 1) };
    });
    nota = pontuar(exame, corr);
    completa = provaCompleta(exame, itens.length);
  }
  const naoAlcancadas = Math.max(0, itens.length - 1 - alc);
  sim.entrega = { t: ev.t, alcancado: alc, naoAlcancadas, nota, completa, ms: ev.t - sim.def.t };
}

// ---------------------------------------------------------------- leituras do estado

/** Minutos por questão na disciplina-mãe (média geométrica recente; padrão pelo formato). */
export function minutosPorQuestao(s, raiz, padrao = 2) {
  const r = s.ritmo.get(raiz);
  if (!r || r.n < 3) return padrao;
  return clamp(Math.exp(r.ml) / 60, 0.3, 15);
}

/** Prática acumulada num nó em t (decai com meia-vida de 150 dias). */
export function praticaNo(s, no, t) {
  const p = s.pratica.get(no);
  return p ? p.n * Math.pow(2, -Math.max(0, t - p.t) / DIA / MEIA_VIDA_PRATICA) : 0;
}

/** Resumo do dia de hoje. */
export function hoje(s, t) {
  const d = s.dias.get(diaLocal(t));
  return d ? { n: d.n, certas: d.certas, ms: d.ms } : { n: 0, certas: 0, ms: 0 };
}

/** Dias seguidos com pelo menos uma questão (até hoje ou ontem). */
export function sequencia(s, t) {
  let n = 0;
  let d = new Date(inicioDoDia(t));
  if (!s.dias.has(diaLocal(d.getTime()))) d.setDate(d.getDate() - 1);
  while (s.dias.has(diaLocal(d.getTime()))) {
    n++;
    d.setDate(d.getDate() - 1);
  }
  return n;
}

/** Último simulado entregue (ou null). */
export function ultimoSimulado(s) {
  let u = null;
  for (const x of s.sims.values()) if (x.entrega && (!u || x.entrega.t > u.entrega.t)) u = x;
  return u;
}

/** Simulado aberto (começado e não entregue), se houver. */
export function simuladoAberto(s) {
  for (const x of s.sims.values()) if (!x.entrega) return x;
  return null;
}
