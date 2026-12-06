// ÁRVORES DO BOSQUE (D-053): cada bloco de foco planta uma árvore brasileira. Desenho
// procedural em SVG (sem imagens): a semente (id do bloco) decide os galhos e as folhas, então
// cada árvore é única e sempre a mesma. A espécie vem da disciplina (ordem do edital), o tamanho
// dos minutos de foco; quem desiste no meio planta uma árvore seca.
//
// arvoreSVG(especie, { f, seca, semente }) → string SVG (viewBox 0 0 120 140, chão em y = 132).
// `f` = crescimento de 0 a 1 (0 = semente, 1 = árvore adulta).

export const ESPECIES = {
  "ipe-amarelo": { nome: "Ipê-amarelo", cores: ["#B8861F", "#E0AE34", "#F5CF5C", "#FFE79A"], tronco: "#5B4636" },
  "ipe-roxo": { nome: "Ipê-roxo", cores: ["#8E3F86", "#B65DAE", "#D483CB", "#EDB4E6"], tronco: "#5B4636" },
  araucaria: { nome: "Araucária", cores: ["#1F4F3A", "#2D6B4F", "#3F8763", "#5BA57D"], tronco: "#6A4B37" },
  jacaranda: { nome: "Jacarandá", cores: ["#5552B5", "#6F6CD3", "#918EE8", "#B9B7F6"], tronco: "#4F4036" },
  "pau-brasil": { nome: "Pau-brasil", cores: ["#1E5C3A", "#2C7A4D", "#3E9A60", "#F2C94C"], tronco: "#8A3A2C" },
  embauba: { nome: "Embaúba", cores: ["#6F8E7B", "#8FAE99", "#B3CBBB", "#D7E6DC"], tronco: "#BDB6A2" },
  paineira: { nome: "Paineira", cores: ["#3E7C55", "#C85A86", "#E886AC", "#F7B9CF"], tronco: "#7C977A" },
};
const SECA = ["#5E5247", "#76685A", "#8E7F6E", "#A89886"];

// gerador pseudoaleatório com semente (mulberry32)
function sorteio(semente) {
  let a = (Number(semente) || 1) * 2654435761 >>> 0;
  return () => {
    a |= 0; a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const r1 = (x) => Math.round(x * 10) / 10;
const CHAO = 132;

function broto(f) {
  // semente que germina: caule e duas folhinhas
  const a = 6 + 30 * f;
  return `<path d="M60 ${CHAO} q-1 ${-a / 2} 1 ${-a}" stroke="#5E8C55" stroke-width="2.2" fill="none" stroke-linecap="round"/>
    <ellipse cx="${r1(55 - 2 * f)}" cy="${r1(CHAO - a + 2)}" rx="${r1(4 + 6 * f)}" ry="${r1(2 + 2.5 * f)}" transform="rotate(-25 ${r1(55 - 2 * f)} ${r1(CHAO - a + 2)})" fill="#7DBA6A"/>
    <ellipse cx="${r1(66 + 2 * f)}" cy="${r1(CHAO - a + 1)}" rx="${r1(4 + 6 * f)}" ry="${r1(2 + 2.5 * f)}" transform="rotate(25 ${r1(66 + 2 * f)} ${r1(CHAO - a + 1)})" fill="#9BD083"/>`;
}

// tronco afinando, de (x0, chão) até (x1, y1), com largura w na base
function tronco(x0, x1, y1, w, cor, barriga = 0) {
  const b = barriga;
  return `<path d="M${r1(x0 - w)} ${CHAO} C${r1(x0 - w - b)} ${r1(CHAO - 20)} ${r1(x1 - w * 0.35)} ${r1(y1 + 25)} ${r1(x1 - w * 0.3)} ${r1(y1)}
    L${r1(x1 + w * 0.3)} ${r1(y1)} C${r1(x1 + w * 0.35)} ${r1(y1 + 25)} ${r1(x0 + w + b)} ${r1(CHAO - 20)} ${r1(x0 + w)} ${CHAO} Z" fill="${cor}"/>`;
}
function galho(x0, y0, x1, y1, w, cor) {
  const mx = (x0 + x1) / 2, my = Math.min(y0, y1) - 4;
  return `<path d="M${r1(x0)} ${r1(y0)} Q${r1(mx)} ${r1(my)} ${r1(x1)} ${r1(y1)}" stroke="${cor}" stroke-width="${r1(w)}" fill="none" stroke-linecap="round"/>`;
}

// copa em cachos de bolhas: sombra embaixo, luz em cima
function copa(rnd, cx, cy, rx, ry, cores, { cachos = 5, bolhas = 5, raio = 8, falhas = 0, pontos = null } = {}) {
  const centros = [];
  for (let k = 0; k < cachos; k++) {
    const a = (k / cachos) * Math.PI * 2 + rnd() * 0.9;
    const d = k === 0 ? 0 : 0.45 + 0.5 * rnd();
    centros.push([cx + Math.cos(a) * rx * d, cy + Math.sin(a) * ry * d * 0.9]);
  }
  let sombra = "", meio = "", luz = "", pts = "";
  for (const [x, y] of centros) {
    for (let b = 0; b < bolhas; b++) {
      if (rnd() < falhas) continue;
      const bx = x + (rnd() - 0.5) * raio * 2.2, by = y + (rnd() - 0.5) * raio * 1.6, br = raio * (0.55 + 0.6 * rnd());
      sombra += `<circle cx="${r1(bx + 1.5)}" cy="${r1(by + 2)}" r="${r1(br)}" fill="${cores[0]}"/>`;
      meio += `<circle cx="${r1(bx)}" cy="${r1(by)}" r="${r1(br * 0.92)}" fill="${cores[1]}"/>`;
      if (by < cy + ry * 0.3 && rnd() < 0.7) luz += `<circle cx="${r1(bx - br * 0.25)}" cy="${r1(by - br * 0.3)}" r="${r1(br * 0.5)}" fill="${cores[2]}"/>`;
      if (rnd() < 0.35) luz += `<circle cx="${r1(bx - br * 0.4)}" cy="${r1(by - br * 0.45)}" r="${r1(br * 0.2)}" fill="${cores[3]}"/>`;
      if (pontos && rnd() < 0.5) pts += `<circle cx="${r1(bx + (rnd() - 0.5) * br)}" cy="${r1(by + (rnd() - 0.5) * br)}" r="1.3" fill="${pontos}"/>`;
    }
  }
  return { svg: sombra + meio + luz + pts, centros };
}

function folhosa(rnd, esp, f, seca, op) {
  const c = seca ? SECA : esp.cores, ct = seca ? "#6A5D52" : esp.tronco;
  const lean = (rnd() - 0.5) * 8 * f + (op.inclina || 0) * f;
  const th = (op.altura || 52) * f, x1 = 60 + lean, y1 = CHAO - th, w = (op.base || 4.5) * (0.5 + 0.5 * f);
  let s = tronco(60, x1, y1, w, ct, (op.barriga || 0) * f);
  if (op.espinhos && !seca) for (let k = 0; k < 7; k++) s += `<circle cx="${r1(60 + (rnd() - 0.5) * w * 2.2)}" cy="${r1(CHAO - 6 - rnd() * th * 0.6)}" r="0.9" fill="#4E6A4C"/>`;
  const rx = (op.rx || 30) * (0.35 + 0.65 * f), ry = (op.ry || 18) * (0.35 + 0.65 * f);
  const cy = y1 - ry * 0.35;
  const k = copa(rnd, x1, cy, rx, ry, c, { cachos: op.cachos || 5, bolhas: seca ? 2 : op.bolhas || 5, raio: (op.raio || 8) * (0.45 + 0.55 * f), falhas: seca ? 0.45 : op.falhas || 0, pontos: seca ? null : op.pontos });
  let galhos = "";
  for (const [gx, gy] of k.centros.slice(1)) galhos += galho(x1, y1 + 6, gx, gy + 3, Math.max(1, w * 0.45), ct);
  if (seca) {
    // seca: galhos à mostra, copa rala e folhas caídas
    for (let j = 0; j < 4; j++) s += `<ellipse cx="${r1(40 + rnd() * 40)}" cy="${r1(CHAO - 1 + rnd() * 2)}" rx="2.6" ry="1.1" fill="${SECA[2]}"/>`;
    return s + galhos + k.svg;
  }
  // pétalas no chão (ipês e paineira florescem e soltam flores)
  if (op.petalas && f > 0.6) for (let j = 0; j < 6; j++) s += `<ellipse cx="${r1(36 + rnd() * 48)}" cy="${r1(CHAO - 0.5 + rnd() * 2)}" rx="2" ry="1" fill="${c[2]}"/>`;
  return s + galhos + k.svg;
}

function araucaria(rnd, esp, f, seca) {
  const c = seca ? SECA : esp.cores, ct = seca ? "#6A5D52" : esp.tronco;
  const th = 92 * f, topo = CHAO - th, w = 3.6 * (0.5 + 0.5 * f);
  let s = tronco(60, 60, topo, w, ct);
  const tufo = (x, y, r) => {
    let t = "";
    for (let k = 0; k < (seca ? 3 : 7); k++) {
      const a = Math.PI + (k / 6) * Math.PI;
      t += `<path d="M${r1(x)} ${r1(y)} q${r1(Math.cos(a) * r * 0.5)} ${r1(-r * 0.6)} ${r1(Math.cos(a) * r)} ${r1(Math.sin(a) * r * 0.55)}" stroke="${c[k % 2 ? 1 : 2]}" stroke-width="${r1(2.2 + r * 0.12)}" fill="none" stroke-linecap="round"/>`;
    }
    return t + `<ellipse cx="${r1(x)}" cy="${r1(y)}" rx="${r1(r * 0.7)}" ry="${r1(r * 0.32)}" fill="${c[0]}"/>`;
  };
  if (f < 0.55) {
    // jovem: cônica, como um pinheirinho
    const n = 3 + Math.round(4 * f);
    for (let k = 0; k < n; k++) {
      const y = CHAO - 10 - (th - 10) * (k / n), larg = (n - k) * 4.2 * (0.5 + f);
      s += `<path d="M${r1(60 - larg)} ${r1(y)} Q60 ${r1(y - 9)} ${r1(60 + larg)} ${r1(y)}" stroke="${c[1 + (k % 2)]}" stroke-width="3" fill="none" stroke-linecap="round"/>`;
    }
    return s + tufo(60, topo, 6 + 6 * f);
  }
  // adulta: o candelabro — braços que sobem em camadas e a taça no topo
  const camadas = 3 + Math.round(2 * f);
  for (let k = 0; k < camadas; k++) {
    const y = topo + 6 + k * 7.5, alc = (16 + k * 5) * f, sob = 6 + k;
    for (const lado of [-1, 1]) {
      const x2 = 60 + lado * alc, y2 = y - sob;
      s += galho(60, y, x2, y2, 1.6, ct);
      s += tufo(x2, y2, 5 + k * 0.6);
    }
  }
  return s + tufo(60, topo, 9 * f);
}

function embauba(rnd, esp, f, seca) {
  const c = seca ? SECA : esp.cores, ct = seca ? "#7A7064" : esp.tronco;
  const th = 80 * f, x1 = 60 + (rnd() - 0.5) * 6 * f, y1 = CHAO - th, w = 2.6 * (0.5 + 0.5 * f);
  let s = tronco(60, x1, y1, w, ct);
  for (let k = 1; k < 6; k++) s += `<path d="M${r1(60 - w + (x1 - 60) * k / 6)} ${r1(CHAO - th * k / 6)} h${r1(w * 2)}" stroke="#8F8878" stroke-width="0.7"/>`;
  // guarda-chuvas de folhas palmadas
  const folha = (x, y, r) => {
    let t = "";
    for (let k = 0; k < (seca ? 3 : 8); k++) {
      const a = -Math.PI + (k / 7) * Math.PI, dx = Math.cos(a) * r, dy = Math.sin(a) * r * 0.45 + r * 0.15;
      t += `<ellipse cx="${r1(x + dx * 0.55)}" cy="${r1(y + dy * 0.55)}" rx="${r1(r * 0.5)}" ry="${r1(r * 0.16)}" transform="rotate(${r1((a * 180) / Math.PI)} ${r1(x + dx * 0.55)} ${r1(y + dy * 0.55)})" fill="${c[1 + (k % 3)]}"/>`;
    }
    return t;
  };
  const n = f < 0.5 ? 1 : 3;
  for (let k = 0; k < n; k++) {
    const dx = k === 0 ? 0 : (k === 1 ? -1 : 1) * 13 * f, dy = k === 0 ? 0 : 8;
    if (k) s += galho(x1, y1 + 10, x1 + dx, y1 + dy, 1.5, ct);
    s += folha(x1 + dx, y1 + dy, 14 * (0.5 + 0.5 * f));
  }
  return s;
}

const FORMAS = {
  "ipe-amarelo": { altura: 54, rx: 30, ry: 18, cachos: 5, bolhas: 5, raio: 7.5, falhas: 0.15, petalas: true },
  "ipe-roxo": { altura: 54, rx: 30, ry: 18, cachos: 5, bolhas: 5, raio: 7.5, falhas: 0.15, petalas: true },
  jacaranda: { altura: 46, rx: 42, ry: 13, cachos: 6, bolhas: 5, raio: 7, inclina: 6 },
  "pau-brasil": { altura: 40, rx: 30, ry: 22, cachos: 7, bolhas: 6, raio: 8, pontos: "#F2C94C" },
  paineira: { altura: 50, rx: 32, ry: 19, cachos: 5, bolhas: 5, raio: 8, barriga: 7, base: 6, espinhos: true, petalas: true },
};

/** SVG de uma árvore. `f` de 0 a 1; `seca` = bloco abandonado. */
export function arvoreSVG(especie, { f = 1, seca = false, semente = 1, classe = "" } = {}) {
  const esp = ESPECIES[especie] || ESPECIES["ipe-amarelo"];
  const rnd = sorteio(semente);
  const ff = Math.max(0, Math.min(1, f));
  let corpo;
  if (ff < 0.12 && !seca) corpo = broto(ff / 0.12);
  else {
    const g = seca ? Math.max(ff, 0.45) : 0.18 + 0.82 * ((ff - 0.12) / 0.88);
    corpo = especie === "araucaria" ? araucaria(rnd, esp, g, seca) : especie === "embauba" ? embauba(rnd, esp, g, seca) : folhosa(rnd, esp, g, seca, FORMAS[especie] || FORMAS["ipe-amarelo"]);
  }
  const sombra = `<ellipse cx="60" cy="${CHAO + 1}" rx="${r1(10 + 22 * ff)}" ry="3" fill="#000" opacity=".22"/>`;
  return `<svg class="${classe}" viewBox="0 0 120 140" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">${sombra}${corpo}</svg>`;
}

/** Crescimento (0–1) de uma árvore pronta pelo tamanho 1–5 do núcleo. */
export const fDoTamanho = (t) => [0, 0.3, 0.5, 0.7, 0.86, 1][Math.max(0, Math.min(5, t | 0))];
