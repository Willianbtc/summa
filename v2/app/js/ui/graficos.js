// Gráficos em SVG puro: barra de desfechos, histograma da nota, evolução e calibração.
// Marcas finas, cantos de 4 px, 2 px de intervalo entre partes, rótulos em tinta de texto,
// dica ao passar o mouse (ou tocar). Cores validadas no fundo escuro (dataviz, 12/12/2026).

import { h, svg, num, chance, dataCurta, esc } from "./base.js";

export const COR = {
  elim: "#C94F4B", abaixo: "#3A3F48", class: "#4E8FCB", imed: "#2FA572", primeiro: "#BF8C33",
  linha: "#5BA7E8", grade: "#23272E", eixo: "#80858E", texto: "#B5B8BE", forte: "#ECEAE4",
};

// ---------------------------------------------------------------- dica (tooltip)

let dica = null;
function mostrarDica(html, x, y) {
  if (!dica) document.body.append((dica = h("div.dica", { role: "tooltip" })));
  dica.innerHTML = html;
  dica.style.display = "block";
  const r = dica.getBoundingClientRect();
  const nx = Math.min(window.innerWidth - r.width - 8, Math.max(8, x - r.width / 2));
  const ny = y - r.height - 12 < 8 ? y + 18 : y - r.height - 12;
  dica.style.left = nx + "px";
  dica.style.top = ny + "px";
}
export function esconderDica() { if (dica) dica.style.display = "none"; }
function comDica(el, html) {
  const ver = (e) => { const p = e.touches?.[0] || e; mostrarDica(typeof html === "function" ? html() : html, p.clientX, p.clientY); };
  el.addEventListener("pointermove", ver);
  el.addEventListener("pointerdown", ver);
  el.addEventListener("pointerleave", esconderDica);
  return el;
}

// ---------------------------------------------------------------- barra de desfechos

/** Partes que somam 1: eliminado, abaixo do corte, classificado, vagas imediatas, 1º lugar. */
export function partesDesfecho(p) {
  const elim = p.pElim;
  const primeiro = p.p1;
  const imed = Math.max(0, p.pImed - p.p1);
  const cl = Math.max(0, p.pClass - p.pImed);
  const abaixo = Math.max(0, 1 - elim - cl - imed - primeiro);
  return [
    { id: "elim", nome: "Eliminado", v: elim, cor: COR.elim },
    { id: "abaixo", nome: "Abaixo do corte", v: abaixo, cor: COR.abaixo },
    { id: "class", nome: "Classificado", v: cl, cor: COR.class },
    { id: "imed", nome: "Vagas imediatas", v: imed, cor: COR.imed },
    { id: "primeiro", nome: "1º lugar", v: primeiro, cor: COR.primeiro },
  ];
}

export function barraDesfechos(p, { legenda = true } = {}) {
  const partes = partesDesfecho(p).filter((x) => x.v > 0.0005);
  const barra = h("div.desfechos", { role: "img", "aria-label": partes.map((x) => `${x.nome} ${chance(x.v)}`).join(", ") });
  for (const x of partes) {
    const bloco = h("div.desfecho", { style: { flexGrow: String(x.v), background: x.cor } },
      x.v >= 0.12 ? h("span", chance(x.v)) : null);
    comDica(bloco, `<b>${esc(x.nome)}</b><br>${chance(x.v)} das provas simuladas`);
    barra.append(bloco);
  }
  if (!legenda) return barra;
  const leg = h("div.legenda", partesDesfecho(p).map((x) =>
    h("span.item" + (x.v < 0.0005 ? ".zero" : ""), h("i", { style: { background: x.cor } }), x.nome, " ", h("b", chance(x.v)))));
  return h("div", barra, leg);
}

// ---------------------------------------------------------------- histograma

/** marcas = [{v, nome, cor}] em pontos. */
export function histograma(p, marcas = [], { alto = 150 } = {}) {
  const W = 640, H = alto, mE = 8, mD = 8, mT = 22, mB = 22;
  const bins = p.hist.bins, nb = bins.length, total = bins.reduce((a, b) => a + b, 0) || 1;
  const maxB = Math.max(...bins) || 1;
  const x = (v) => mE + ((v - p.hist.lo) / p.hist.span) * (W - mE - mD);
  const bw = (W - mE - mD) / nb;
  const y = (c) => H - mB - (c / maxB) * (H - mT - mB);
  let s = `<svg class="grafico" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="Distribuição da nota em ${num(p.n)} provas simuladas">`;
  s += `<line x1="${mE}" x2="${W - mD}" y1="${H - mB}" y2="${H - mB}" stroke="${COR.grade}" stroke-width="1"/>`;
  bins.forEach((c, i) => {
    if (!c) return;
    const x0 = mE + i * bw + 1, w = Math.max(1, bw - 2), y0 = y(c), hh = H - mB - y0;
    const r = Math.min(4, w / 2, hh);
    s += `<path data-i="${i}" class="barra" fill="${COR.linha}" fill-opacity=".55" d="M${x0},${H - mB} V${y0 + r} Q${x0},${y0} ${x0 + r},${y0} H${x0 + w - r} Q${x0 + w},${y0} ${x0 + w},${y0 + r} V${H - mB} Z"/>`;
  });
  for (const m of marcas) {
    if (m.v == null || !isFinite(m.v)) continue;
    const xm = x(m.v);
    s += `<line x1="${xm}" x2="${xm}" y1="${mT - 6}" y2="${H - mB}" stroke="${m.cor}" stroke-width="2" stroke-dasharray="${m.tracejado ? "4 3" : ""}"/>`;
  }
  s += `<text x="${mE}" y="${H - 6}" fill="${COR.eixo}" font-size="11">${num(p.hist.lo)}</text>`;
  s += `<text x="${W - mD}" y="${H - 6}" fill="${COR.eixo}" font-size="11" text-anchor="end">${num(p.hist.lo + p.hist.span)} pontos</text>`;
  s += "</svg>";
  const el = svg(s);
  const caixa = h("div.grafico-caixa", el);
  // rótulos das marcas em HTML (não deformam com o viewBox esticado)
  for (const m of marcas) {
    if (m.v == null || !isFinite(m.v)) continue;
    const pc = ((x(m.v)) / W) * 100;
    caixa.append(h("span.marca-rotulo", { style: { left: `clamp(0px, calc(${pc}% - 30px), calc(100% - 60px))`, color: m.cor } }, m.nome));
  }
  el.querySelectorAll(".barra").forEach((b) => {
    const i = Number(b.dataset.i);
    const de = p.hist.lo + (i / nb) * p.hist.span, ate = p.hist.lo + ((i + 1) / nb) * p.hist.span;
    comDica(b, `<b>${num(de, 1)} a ${num(ate, 1)} pontos</b><br>${chance(bins[i] / total)} das provas simuladas`);
  });
  return caixa;
}

// ---------------------------------------------------------------- evolução

/** pts = [{t, v}] · refs = [{v, nome, cor}] */
export function linhaEvolucao(pts, refs = [], { alto = 170, max = null, rotulo = "pontos" } = {}) {
  if (pts.length < 2) return h("p.mudo.pequeno", "A curva aparece a partir do segundo dia de treino.");
  const W = 640, H = alto, mE = 34, mD = 10, mT = 12, mB = 22;
  const t0 = pts[0].t, t1 = pts[pts.length - 1].t;
  const vs = pts.map((p) => p.v).concat(refs.map((r) => r.v)).filter((v) => isFinite(v));
  let lo = Math.min(...vs), hi = Math.max(...vs);
  if (max != null) hi = Math.min(max, hi);
  const pad = Math.max(1, (hi - lo) * 0.12);
  lo = Math.max(0, lo - pad); hi = hi + pad;
  const x = (t) => mE + ((t - t0) / Math.max(1, t1 - t0)) * (W - mE - mD);
  const y = (v) => H - mB - ((v - lo) / Math.max(1e-9, hi - lo)) * (H - mT - mB);
  let s = `<svg class="grafico" viewBox="0 0 ${W} ${H}" role="img" aria-label="Evolução da nota esperada">`;
  for (const g of [lo, (lo + hi) / 2, hi]) {
    s += `<line x1="${mE}" x2="${W - mD}" y1="${y(g)}" y2="${y(g)}" stroke="${COR.grade}" stroke-width="1"/>`;
    s += `<text x="${mE - 6}" y="${y(g) + 4}" fill="${COR.eixo}" font-size="11" text-anchor="end">${num(g)}</text>`;
  }
  for (const r of refs) {
    if (!isFinite(r.v) || r.v < lo || r.v > hi) continue;
    s += `<line x1="${mE}" x2="${W - mD}" y1="${y(r.v)}" y2="${y(r.v)}" stroke="${r.cor}" stroke-width="1.5" stroke-dasharray="5 4"/>`;
    s += `<text x="${W - mD}" y="${y(r.v) - 5}" fill="${r.cor}" font-size="11" text-anchor="end">${esc(r.nome)}</text>`;
  }
  s += `<polyline fill="none" stroke="${COR.linha}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" points="${pts.map((p) => `${x(p.t).toFixed(1)},${y(p.v).toFixed(1)}`).join(" ")}"/>`;
  const ult = pts[pts.length - 1];
  s += `<circle cx="${x(ult.t)}" cy="${y(ult.v)}" r="4" fill="${COR.linha}" stroke="#121418" stroke-width="2"/>`;
  s += `<text x="${mE}" y="${H - 6}" fill="${COR.eixo}" font-size="11">${dataCurta(t0)}</text>`;
  s += `<text x="${W - mD}" y="${H - 6}" fill="${COR.eixo}" font-size="11" text-anchor="end">${dataCurta(t1)}</text>`;
  s += `<line class="mira" x1="0" x2="0" y1="${mT}" y2="${H - mB}" stroke="${COR.eixo}" stroke-width="1" visibility="hidden"/>`;
  s += `<circle class="ponto" r="5" fill="${COR.linha}" stroke="#121418" stroke-width="2" visibility="hidden"/>`;
  s += `<rect class="alvo" x="${mE}" y="0" width="${W - mE - mD}" height="${H}" fill="transparent"/>`;
  s += "</svg>";
  const el = svg(s);
  const mira = el.querySelector(".mira"), ponto = el.querySelector(".ponto"), alvo = el.querySelector(".alvo");
  const mover = (e) => {
    const r = el.getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * W;
    let melhor = pts[0];
    for (const p of pts) if (Math.abs(x(p.t) - px) < Math.abs(x(melhor.t) - px)) melhor = p;
    const cx = x(melhor.t), cy = y(melhor.v);
    mira.setAttribute("x1", cx); mira.setAttribute("x2", cx); mira.setAttribute("visibility", "visible");
    ponto.setAttribute("cx", cx); ponto.setAttribute("cy", cy); ponto.setAttribute("visibility", "visible");
    mostrarDica(`<b>${dataCurta(melhor.t)}</b><br>${num(melhor.v, 1)} ${rotulo}${melhor.n != null ? `<br>${melhor.n} questões no dia` : ""}`, r.left + (cx / W) * r.width, r.top + (cy / H) * r.height);
  };
  alvo.addEventListener("pointermove", mover);
  alvo.addEventListener("pointerdown", mover);
  alvo.addEventListener("pointerleave", () => { mira.setAttribute("visibility", "hidden"); ponto.setAttribute("visibility", "hidden"); esconderDica(); });
  return h("div.grafico-caixa", el);
}

// ---------------------------------------------------------------- calibração

/** faixas = [{de, ate, n, previsto, real}] (auditoria do modelo). */
export function calibracao(faixas, { alto = 220 } = {}) {
  const W = 260, H = alto, m = 30;
  const x = (v) => m + v * (W - m - 8), y = (v) => H - m - v * (H - m - 8);
  const nMax = Math.max(1, ...faixas.map((f) => f.n));
  let s = `<svg class="grafico quadrado" viewBox="0 0 ${W} ${H}" role="img" aria-label="Calibração: chance prevista contra acerto real">`;
  for (const g of [0, 0.5, 1]) {
    s += `<line x1="${x(0)}" x2="${x(1)}" y1="${y(g)}" y2="${y(g)}" stroke="${COR.grade}"/>`;
    s += `<text x="${x(0) - 5}" y="${y(g) + 4}" fill="${COR.eixo}" font-size="10" text-anchor="end">${g * 100}%</text>`;
    s += `<text x="${x(g)}" y="${H - m + 14}" fill="${COR.eixo}" font-size="10" text-anchor="middle">${g * 100}%</text>`;
  }
  s += `<line x1="${x(0)}" y1="${y(0)}" x2="${x(1)}" y2="${y(1)}" stroke="${COR.eixo}" stroke-dasharray="4 4"/>`;
  faixas.forEach((f, i) => {
    if (!f.n) return;
    const r = 4 + 6 * Math.sqrt(f.n / nMax);
    s += `<circle data-i="${i}" cx="${x(f.previsto)}" cy="${y(f.real)}" r="${r}" fill="${COR.linha}" fill-opacity=".8" stroke="#121418" stroke-width="2"/>`;
  });
  s += `<text x="${W / 2}" y="${H - 2}" fill="${COR.texto}" font-size="10" text-anchor="middle">chance prevista</text>`;
  s += "</svg>";
  const el = svg(s);
  el.querySelectorAll("circle[data-i]").forEach((c) => {
    const f = faixas[Number(c.dataset.i)];
    comDica(c, `<b>Previsto ${num(f.previsto * 100)}%</b><br>acertou ${num(f.real * 100)}% de ${f.n} questões`);
  });
  return h("div.grafico-caixa.calib", el);
}

// ---------------------------------------------------------------- barrinha de proporção

/** Barra fina de 0 a 1 com marca opcional (domínio de um assunto, progresso do dia). */
export function barrinha(v, { cor = COR.linha, marca = null, titulo = "" } = {}) {
  const b = h("div.barrinha", { title: titulo || null }, h("i", { style: { width: `${Math.max(0, Math.min(1, v)) * 100}%`, background: cor } }));
  if (marca != null) b.append(h("b", { style: { left: `${Math.max(0, Math.min(1, marca)) * 100}%` } }));
  return b;
}
