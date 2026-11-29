// Gráficos em SVG puro (sem biblioteca) e emblemas das faixas do ranqueado.
import { svgEl, num } from "./base.js";

export const CORES_FAIXA = ["#7B7F86", "#B07A4F", "#AEB8C3", "#D9A441", "#4FC2B5", "#3DAE6E", "#7B95FF", "#B07BF0", "#F06B54", "#F3CD74", "#FFFFFF"];

/** Emblema original de cada faixa: hexágono facetado; elite ganha anéis; Summa traz o Σ. */
export function emblema(nivel = 0, tam = 96, provisorio = false) {
  const c = CORES_FAIXA[Math.max(0, Math.min(10, nivel))];
  const id = "e" + Math.random().toString(36).slice(2, 8);
  const hex = (r) => [0, 1, 2, 3, 4, 5].map((k) => { const a = Math.PI / 3 * k - Math.PI / 2; return `${50 + r * Math.cos(a)},${50 + r * Math.sin(a)}`; }).join(" ");
  const chevrons = Math.min(4, Math.floor(nivel / 2) + 1);
  let marcas = "";
  for (let i = 0; i < chevrons; i++) {
    const y = 62 - i * 9;
    marcas += `<path d="M36 ${y} L50 ${y - 9} L64 ${y}" fill="none" stroke="${c}" stroke-width="4.2" stroke-linecap="square" opacity="${0.55 + 0.15 * i}"/>`;
  }
  const elite = nivel >= 7;
  const aneis = elite ? `<circle cx="50" cy="50" r="47" fill="none" stroke="${c}" stroke-width="1.2" opacity=".55"/><circle cx="50" cy="50" r="43.5" fill="none" stroke="${c}" stroke-width=".8" opacity=".35" stroke-dasharray="2 3"/>` : "";
  const centro = nivel === 10
    ? `<path transform="translate(50 50) scale(.12) translate(-256 -256)" d="M120 104 H392 L372 160 H209 L305 256 L209 352 H372 L392 408 H120 V362 L226 256 L120 150 Z" fill="#F2EFE8"/><path transform="translate(50 50) scale(.12) translate(-256 -256)" d="M362 222 L396 256 L362 290 L328 256 Z" fill="#E0AE4C"/>`
    : marcas + `<path d="M50 24 L55 29 L50 34 L45 29 Z" fill="${c}"/>`;
  return svgEl(`<svg viewBox="0 0 100 100" width="${tam}" height="${tam}" style="opacity:${provisorio ? 0.55 : 1};filter:drop-shadow(0 4px 14px ${c}33)">
    <defs><linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${c}" stop-opacity=".95"/><stop offset="1" stop-color="${c}" stop-opacity=".45"/></linearGradient></defs>
    ${aneis}
    <polygon points="${hex(41)}" fill="url(#${id})"/>
    <polygon points="${hex(35)}" fill="#0E1013"/>
    <polygon points="${hex(35)}" fill="none" stroke="${c}" stroke-opacity=".35" stroke-width="1"/>
    ${centro}
  </svg>`);
}

/** Linha do tempo (ex.: histórico do rating). pontos: [{x (ms), y}] */
export function linha(pontos, { altura = 180, cor = "#D9A441", faixas = [], fmtY = (v) => num(v) } = {}) {
  const W = 640, H = altura, m = { l: 44, r: 12, t: 12, b: 24 };
  if (!pontos.length) return svgEl(`<svg class="grafico" viewBox="0 0 ${W} ${H}"><text x="${W / 2}" y="${H / 2}" text-anchor="middle">Sem dados ainda</text></svg>`);
  const xs = pontos.map((p) => p.x), ys = pontos.map((p) => p.y);
  let x0 = Math.min(...xs), x1 = Math.max(...xs);
  if (x1 === x0) { x0 -= 86400000; x1 += 86400000; }
  let y0 = Math.min(...ys), y1 = Math.max(...ys);
  const pad = Math.max(20, (y1 - y0) * 0.15);
  y0 -= pad; y1 += pad;
  const X = (x) => m.l + ((x - x0) / (x1 - x0)) * (W - m.l - m.r);
  const Y = (y) => H - m.b - ((y - y0) / (y1 - y0)) * (H - m.t - m.b);
  let g = "";
  for (const f of faixas) if (f.y > y0 && f.y < y1) g += `<line x1="${m.l}" x2="${W - m.r}" y1="${Y(f.y)}" y2="${Y(f.y)}" stroke="${f.cor || "#2A2E35"}" stroke-dasharray="3 4"/><text x="${W - m.r - 2}" y="${Y(f.y) - 4}" text-anchor="end">${f.rotulo}</text>`;
  for (let k = 0; k <= 3; k++) { const v = y0 + ((y1 - y0) * k) / 3; g += `<text x="${m.l - 6}" y="${Y(v) + 4}" text-anchor="end">${fmtY(v)}</text>`; }
  const d = pontos.map((p, i) => (i ? "L" : "M") + X(p.x).toFixed(1) + " " + Y(p.y).toFixed(1)).join(" ");
  const area = d + ` L${X(pontos.at(-1).x).toFixed(1)} ${H - m.b} L${X(pontos[0].x).toFixed(1)} ${H - m.b} Z`;
  const ult = pontos.at(-1);
  return svgEl(`<svg class="grafico" viewBox="0 0 ${W} ${H}">
    <defs><linearGradient id="ga" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${cor}" stop-opacity=".22"/><stop offset="1" stop-color="${cor}" stop-opacity="0"/></linearGradient></defs>
    ${g}<path d="${area}" fill="url(#ga)"/><path d="${d}" fill="none" stroke="${cor}" stroke-width="2"/>
    <circle cx="${X(ult.x)}" cy="${Y(ult.y)}" r="4" fill="${cor}"/>
  </svg>`);
}

/** Histograma da nota prevista com linhas de corte e 1º lugar. */
export function histograma(hist, { corte, primeiro, max, altura = 120 } = {}) {
  const W = 640, H = altura, m = { l: 8, r: 8, t: 8, b: 20 };
  const bins = hist.bins, k = bins.length, mx = Math.max(1, ...bins);
  const bw = (W - m.l - m.r) / k;
  const X = (v) => m.l + ((v - hist.lo) / hist.span) * (W - m.l - m.r);
  let s = "";
  bins.forEach((b, i) => {
    const hgt = (b / mx) * (H - m.t - m.b);
    s += `<rect x="${(m.l + i * bw + 1).toFixed(1)}" y="${(H - m.b - hgt).toFixed(1)}" width="${(bw - 2).toFixed(1)}" height="${hgt.toFixed(1)}" rx="2" fill="#3A4049"/>`;
  });
  const marca = (v, cor, rot) => (v == null ? "" : `<line x1="${X(v)}" x2="${X(v)}" y1="${m.t}" y2="${H - m.b}" stroke="${cor}" stroke-width="1.5"/><text x="${X(v) + 4}" y="${m.t + 10}" style="fill:${cor}">${rot}</text>`);
  s += marca(corte, "#5BA7E8", "corte") + marca(primeiro, "#D9A441", "1º");
  s += `<text x="${m.l}" y="${H - 4}">${num(hist.lo)}</text><text x="${W - m.r}" y="${H - 4}" text-anchor="end">${num(max ?? hist.lo + hist.span)}</text>`;
  return svgEl(`<svg class="grafico" viewBox="0 0 ${W} ${H}">${s}</svg>`);
}

/** Barras verticais pequenas (ex.: carga de revisão em 14 dias). */
export function barrinhas(valores, { altura = 48, cor = "#D9A441" } = {}) {
  const W = 280, H = altura, n = valores.length, mx = Math.max(1, ...valores), bw = W / n;
  const s = valores.map((v, i) => { const hgt = Math.max(1, (v / mx) * (H - 4)); return `<rect x="${i * bw + 1}" y="${H - hgt}" width="${bw - 2}" height="${hgt}" rx="1.5" fill="${i === 0 ? cor : "#3A4049"}"/>`; }).join("");
  return svgEl(`<svg class="grafico" viewBox="0 0 ${W} ${H}">${s}</svg>`);
}

/** Cor de domínio (0–1): vermelho → âmbar → verde. */
export function corDominio(p) {
  const stops = [[0.0, [239, 83, 80]], [0.45, [232, 163, 61]], [0.7, [217, 201, 90]], [0.85, [61, 190, 132]], [1, [61, 190, 132]]];
  for (let i = 1; i < stops.length; i++) {
    if (p <= stops[i][0]) {
      const [a, ca] = stops[i - 1], [b, cb] = stops[i];
      const t = (p - a) / (b - a || 1);
      const c = ca.map((x, j) => Math.round(x + (cb[j] - x) * t));
      return `rgb(${c.join(",")})`;
    }
  }
  return "rgb(61,190,132)";
}
