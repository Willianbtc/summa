// Disputa: a prova vista como o que ela é, uma competição por vagas. Zonas (eliminado, abaixo do
// corte, classificado, vagas imediatas, 1º lugar), a pista com os degraus, quanto falta para o
// próximo e os recordes. Só desenha números que a previsão, a medida e o simulado já calculam:
// nada aqui inventa chance. Recorde é marca que não se perde (nada de sequência para proteger).

import { h, num, chance, data, diaParaMs } from "./base.js";
import { COR } from "./graficos.js";
import { diaLocal, inicioDoDia, DIA } from "../motor/num.js";

/** cor = da pista (paleta validada dos gráficos); tinta = do texto (legível no fundo escuro). */
export const ZONAS = {
  elim: { nome: "Zona de eliminação", cor: COR.elim, tinta: "#EC8A86" },
  abaixo: { nome: "Abaixo do corte", cor: COR.abaixo, tinta: "#AEB4BE" },
  class: { nome: "Classificado", cor: COR.class, tinta: "#82B8EA" },
  imed: { nome: "Vagas imediatas", cor: COR.imed, tinta: "#53CF97" },
  primeiro: { nome: "Nota de 1º lugar", cor: COR.primeiro, tinta: "#E9BC5E" },
};

/** Degraus em pontos (estimativas da spec): corte, imediatas, 1º lugar. */
export function degraus(r) {
  return [["class", "Corte", r.corte], ["imed", "Imediatas", r.imediatas], ["primeiro", "1º lugar", r.primeiro]]
    .filter(([, , v]) => v != null && isFinite(v)).map(([id, nome, v]) => ({ id, nome, v }));
}

/** Zona de uma nota v (com pElim ≥ 50%, a zona é a de eliminação, seja qual for a nota). */
export function zonaDe(v, r, pElim = 0) {
  if (pElim >= 0.5) return "elim";
  let z = "abaixo";
  for (const d of degraus(r)) if (v >= d.v - 1e-9) z = d.id;
  return z;
}

/** Próximo degrau acima de v: {id, nome, v, falta} ou null (já acima do 1º). */
export function proximoDegrau(v, r) {
  for (const d of degraus(r)) if (v < d.v - 1e-9) return { ...d, falta: d.v - v };
  return null;
}

export function chipZona(z, texto = null) {
  return h("span.zona", { style: { "--z": ZONAS[z].tinta } }, h("i"), texto || ZONAS[z].nome);
}

/** "Faltam 5,7 pontos para o corte · ≈ 6 questões certas a mais" (ptsQ = pontos de uma questão certa, em média). */
export function fraseDistancia(v, r, ptsQ, { verbo = "Faltam" } = {}) {
  const d = proximoDegrau(v, r);
  if (!d) {
    const p = degraus(r).at(-1);
    return h("div.distancia", h("span", "Acima da nota estimada do 1º lugar por ", h("b", `${num(v - p.v, 1)} ${v - p.v >= 1.95 ? "pontos" : "ponto"}`), "."));
  }
  const q = ptsQ > 0 ? Math.max(1, Math.ceil(d.falta / ptsQ - 1e-9)) : null;
  const alvo = { class: "o corte", imed: "as vagas imediatas", primeiro: "a nota do 1º lugar" }[d.id];
  return h("div.distancia", { style: { "--z": ZONAS[d.id].tinta } },
    h("span", `${verbo} `, h("b", `${num(d.falta, 1)} ${d.falta >= 1.95 ? "pontos" : "ponto"}`), ` para ${alvo}`),
    q ? h("span.q", `≈ ${q} ${q === 1 ? "questão certa" : "questões certas"} a mais`) : null);
}

/**
 * Pista de 0 ao máximo: as zonas coloridas, a faixa de 80% e você. A zona em que você está
 * acende; as outras ficam apagadas. r = {corte, imediatas, primeiro}.
 */
export function pista(r, { voce, max, faixa = null, rotulo = null, zona = null }) {
  const pos = (v) => Math.max(0, Math.min(100, (v / Math.max(1e-9, max)) * 100));
  const ds = degraus(r);
  const cortes = [0, ...ds.map((d) => pos(d.v)), 100];
  const ids = ["abaixo", ...ds.map((d) => d.id)];
  const z = zona || zonaDe(voce, r);
  const partes = ids.map((id, i) => h("i" + (id === z || (z === "elim" && id === "abaixo") ? ".acesa" : ""), {
    style: { left: `${cortes[i]}%`, width: `${Math.max(0, cortes[i + 1] - cortes[i])}%`, background: ZONAS[id].cor } }));
  const pv = pos(voce);
  const el = h("div.pista", { role: "img", "aria-label": `${rotulo || "Você"}: ${num(voce, 1)} de ${num(max)} pontos. ${ds.map((d) => `${d.nome} ${num(d.v, 1)}`).join(", ")}.` },
    h("div.trilho-pista", partes),
    faixa ? h("div.faixa80", { style: { left: `${pos(faixa[0])}%`, width: `${Math.max(0.8, pos(faixa[1]) - pos(faixa[0]))}%` }, title: `faixa de 80%: ${num(faixa[0])} a ${num(faixa[1])}` }) : null,
    ds.map((d) => h("div.degrau", { style: { left: `${pos(d.v)}%`, background: ZONAS[d.id].tinta } })),
    h("div.voce", { style: { left: `${pv}%` } }, h("b", rotulo || "você")));
  // rótulo do "você" sem sair da caixa nas pontas
  const b = el.querySelector(".voce b");
  b.style.transform = pv < 8 ? "translateX(-12%)" : pv > 92 ? "translateX(-88%)" : "translateX(-50%)";
  const leg = h("div.degraus-leg",
    ds.map((d) => h("span", h("i", { style: { background: ZONAS[d.id].tinta } }), d.nome, " ", h("b", num(d.v, 1)))),
    faixa ? h("span.mudo", `faixa de 80%: ${num(faixa[0])} a ${num(faixa[1])}`) : null);
  return h("div.pista-caixa", el, leg);
}

/** Número que corre do último valor mostrado até o novo (placar). Sem animação se reduzido. */
const ultimos = new Map();
export function contar(el, chave, v, casas = 1) {
  const de = ultimos.get(chave);
  ultimos.set(chave, v);
  el.textContent = num(v, casas);
  if (de == null || Math.abs(de - v) < 0.05 || matchMedia("(prefers-reduced-motion: reduce)").matches) return el;
  const t0 = performance.now(), dur = 700;
  const passo = (t) => {
    const k = Math.min(1, (t - t0) / dur), e = 1 - Math.pow(1 - k, 3);
    el.textContent = num(de + (v - de) * e, casas);
    if (k < 1 && el.isConnected) requestAnimationFrame(passo);
  };
  requestAnimationFrame(passo);
  return el;
}

/**
 * Recordes (marcas que não se perdem): maior nota esperada pela medida (fim de dia), melhor
 * simulado completo e melhor mini (aproveitamento), dias com treino.
 */
export function recordes(s, concurso) {
  let medida = null;
  for (const [d, x] of s.dias) if (x.esperado != null && (!medida || x.esperado > medida.v + 1e-9)) medida = { v: x.esperado, t: diaParaMs(d), max: x.max };
  let completo = null, mini = null;
  for (const x of s.sims.values()) {
    const n = x.entrega?.nota;
    if (!n || !n.max || x.def.concurso !== concurso || n.pontos <= 0) continue; // nota zero ou negativa não é marca
    const ap = n.pontos / n.max;
    if (x.entrega.completa) { if (!completo || n.pontos > completo.v) completo = { v: n.pontos, max: n.max, t: x.entrega.t, sim: x.def.sim }; }
    else if (!mini || ap > mini.v) mini = { v: ap, t: x.entrega.t, sim: x.def.sim };
  }
  return { medida, completo, mini, dias: s.dias.size };
}

/** O dia de hoje bateu o recorde da medida? (precisa de pelo menos um dia antes para comparar) */
export function recordeHoje(s, hoje) {
  const dias = [...s.dias.entries()].filter(([, x]) => x.esperado != null);
  const h0 = dias.find(([d]) => d === hoje);
  if (!h0 || dias.length < 2) return false;
  const antes = Math.max(...dias.filter(([d]) => d !== hoje).map(([, x]) => x.esperado));
  return h0[1].esperado > antes + 0.05;
}

/** Dias com treino nos últimos n dias (constância sem "sequência" que zera e pune). */
export function diasAtivos(s, t, n = 14) {
  const meioDia = inicioDoDia(t) + DIA / 2;
  let k = 0;
  for (let i = 0; i < n; i++) if (s.dias.has(diaLocal(meioDia - i * DIA))) k++;
  return k;
}

export { chance, data };
