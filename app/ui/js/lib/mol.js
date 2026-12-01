// MOLÉCULAS DESENHADAS, sem biblioteca e sem internet (D-038).
//
// Escrita: SMILES, a fórmula em linha que as IAs já conhecem (CCO = etanol, c1ccccc1 = benzeno).
//   Questão e comentário: um bloco  [[mol:CCO|plana|Etanol]]   (SMILES | modos | legenda)
//   Aula: <div class="molecula" data-smiles="CCO" data-modo="plana" data-legenda="Etanol"></div>
// Modos (um ou vários, separados por espaço; sem modo = bastao):
//   bastao      fórmula em bastão (linhas)              plana   estrutural plana: todos os C e H, com traços
//   condensada  H3C–CH2–OH (grupos ligados por traços)  linha   CH3CH2OH (condensada numa linha)
//   lewis       fórmula eletrônica: pares de elétrons, os de cada átomo numa cor e o par compartilhado
//               destacado; "lewis limpa" = tudo na cor do texto, sem destaque
//   molecular   C2H6O      ligacoes  "8 simples"      todas  Lewis, plana, condensada, bastão e molecular
//   cores: heteroátomos coloridos (O vermelho, N azul…) · kekule: anel aromático com duplas, sem círculo
// SMILES entendido: B C N O P S F Cl Br I (e b c n o p s aromáticos), [colchetes] com isótopo, H,
// carga e quiralidade, ligações - = # :, ramos ( ), anéis 1–9 e %nn, partes com "." (sal), cis/trans
// com / \ (F/C=C\F) e @/@@ (vira cunha cheia ou tracejada no bastão).
// Confere: formulaMolecular() dá a fórmula de Hill do SMILES: a IA compara com a esperada.
// Galeria: ferramentas/galeria-moleculas.html. A MESMA função vai embutida no modelo de aula
// (entre MOL:INICIO e MOL:FIM; `python -X utf8 ferramentas/sincronizar-mat.py`).

const VALENCIAS = { B: [3], C: [4], N: [3, 5], O: [2], P: [3, 5], S: [2, 4, 6], F: [1], Cl: [1], Br: [1], I: [1] };
const ELETRONS = { H: 1, He: 2, Li: 1, Be: 2, B: 3, C: 4, N: 5, O: 6, F: 7, Ne: 8, Na: 1, Mg: 2, Al: 3, Si: 4, P: 5,
  S: 6, Cl: 7, Ar: 8, K: 1, Ca: 2, Se: 6, Br: 7, Kr: 8, I: 7, Xe: 8 };
const ORDEM = { "-": 1, "=": 2, "#": 3, $: 4, ":": 1.5, "/": 1, "\\": 1 };
const CORES_EL = { O: "#e0564c", N: "#4a8fe0", S: "#d4a017", P: "#e08a2c", F: "#2fa36b", Cl: "#2fa36b", Br: "#b5562f", I: "#9b59b6" };
const PALETA = ["#e0564c", "#4a8fe0", "#2fa36b", "#d08a1e"]; // elétrons de cada átomo (Lewis)
const MENOS = "−";
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

// ---------- leitura ----------
const montar = (atomos, ligacoes) => {
  const viz = atomos.map(() => []);
  for (const l of ligacoes) { viz[l.a].push({ v: l.b, l }); viz[l.b].push({ v: l.a, l }); }
  return { atomos, ligacoes, viz };
};

/** SMILES → {atomos, ligacoes, viz}. Erro de escrita lança Error dizendo onde. */
export function lerSmiles(fonte) {
  const s = String(fonte).trim();
  if (!s) throw new Error("SMILES vazio");
  const atomos = [], ligacoes = [], pilha = [], aneis = {};
  let ant = null, ordem = null, dir = null, i = 0;
  const ligar = (a, b, o, d) => {
    const arom = atomos[a].aromatico && atomos[b].aromatico;
    ligacoes.push({ a, b, o: o ?? (arom ? 1.5 : 1), d, id: ligacoes.length });
  };
  while (i < s.length) {
    const c = s[i];
    if (c === "(") { if (ant == null) throw new Error(`SMILES: ramo sem átomo antes (posição ${i + 1})`); pilha.push(ant); i++; continue; }
    if (c === ")") { if (!pilha.length) throw new Error(`SMILES: ")" sem "(" (posição ${i + 1})`); ant = pilha.pop(); i++; continue; }
    if (c in ORDEM) { ordem = ORDEM[c]; if (c === "/" || c === "\\") dir = c; i++; continue; }
    if (c === ".") { ant = null; i++; continue; }
    if (/[0-9%]/.test(c)) {
      const n = c === "%" ? s.substr(i + 1, 2) : c;
      i += c === "%" ? 3 : 1;
      if (ant == null) throw new Error(`SMILES: número de anel sem átomo antes (posição ${i})`);
      if (aneis[n]) {
        const r = aneis[n];
        ligar(r.atomo, ant, ordem ?? r.ordem, dir ?? r.dir);
        const ov = atomos[r.atomo].ordemViz;
        ov[ov.indexOf(r.marca)] = ant; // a ordem dos vizinhos (para @/@@) conta o anel onde o número foi escrito
        atomos[ant].ordemViz.push(r.atomo);
        delete aneis[n];
      } else {
        const marca = { anel: n };
        atomos[ant].ordemViz.push(marca);
        aneis[n] = { atomo: ant, ordem, dir, marca };
      }
      ordem = dir = null;
      continue;
    }
    let at, m;
    if (c === "[") {
      m = /^\[(\d+)?([A-Z][a-z]?|[a-z][a-z]?|\*)(@@?)?(H\d*)?([+-]\d*|[+-]{2,})?(?::\d+)?\]/.exec(s.slice(i));
      if (!m) throw new Error(`SMILES: colchete mal escrito na posição ${i + 1}`);
      const q = m[5] ? (m[5][0] === "+" ? 1 : -1) * (m[5].length > 1 && /\d/.test(m[5][1]) ? +m[5].slice(1) : m[5].length) : 0;
      at = { el: m[2], isotopo: m[1] ? +m[1] : null, quiral: m[3] || null, h: m[4] ? (m[4].length > 1 ? +m[4].slice(1) : 1) : 0, carga: q, colchete: true };
    } else {
      m = /^(Cl|Br|B|C|N|O|P|S|F|I|b|c|n|o|p|s|\*)/.exec(s.slice(i));
      if (!m) throw new Error(`SMILES: não entendi "${c}" na posição ${i + 1}`);
      at = { el: m[1], isotopo: null, quiral: null, h: null, carga: 0, colchete: false };
    }
    at.aromatico = /^[a-z]/.test(at.el);
    if (at.aromatico) at.el = at.el[0].toUpperCase() + at.el.slice(1);
    at.id = atomos.length;
    at.ordemViz = ant != null ? [ant] : [];
    if (at.quiral && at.h) at.ordemViz.push("H");
    atomos.push(at);
    i += m[0].length;
    if (ant != null) { ligar(ant, at.id, ordem, dir); atomos[ant].ordemViz.push(at.id); }
    ant = at.id;
    ordem = dir = null;
  }
  if (Object.keys(aneis).length) throw new Error(`SMILES: anel ${Object.keys(aneis).join(", ")} aberto e não fechado`);
  if (pilha.length) throw new Error('SMILES: "(" sem ")"');
  const mol = montar(atomos, ligacoes);
  for (const a of atomos) { // H implícitos pela valência (aromático: uma dupla a mais)
    const soma = mol.viz[a.id].reduce((t, x) => t + (x.l.o === 1.5 ? 1 : x.l.o), 0) + (a.aromatico ? 1 : 0);
    if (a.colchete) a.hTotal = a.h;
    else { const v = VALENCIAS[a.el] || [0]; a.hTotal = Math.max(0, (v.find((x) => x >= soma) ?? v[v.length - 1]) - soma); }
  }
  kekulizar(mol);
  return mol;
}

/** Ordem de Kekulé (l.k) das ligações aromáticas: cada átomo que precisa ganha exatamente uma dupla. */
function kekulizar(mol) {
  const { atomos, ligacoes, viz } = mol;
  for (const l of ligacoes) l.k = l.o === 1.5 ? 1 : l.o;
  if (!ligacoes.some((l) => l.o === 1.5)) return;
  const precisa = atomos.map((a) => {
    if (!a.aromatico || viz[a.id].some((x) => x.l.o === 2)) return false;
    if (a.el === "C") return a.carga === 0;
    if (a.el === "N" || a.el === "P") return a.carga > 0 || viz[a.id].length + a.hTotal === 2; // piridina sim, pirrol não
    return false; // o, s, [nH]: doam o par
  });
  const usado = atomos.map(() => false);
  const tenta = () => {
    const a = precisa.findIndex((p, j) => p && !usado[j]);
    if (a < 0) return true;
    usado[a] = true;
    for (const { v, l } of viz[a]) {
      if (l.o !== 1.5 || !precisa[v] || usado[v]) continue;
      usado[v] = true; l.k = 2;
      if (tenta()) return true;
      usado[v] = false; l.k = 1;
    }
    usado[a] = false;
    return false;
  };
  if (!tenta()) for (const l of ligacoes) if (l.o === 1.5) l.k = 1;
}

/** Cópia com cada H como átomo (fórmula plana e Lewis); aromática vira a dupla/simples de Kekulé.
 *  `manter`: átomos que ficam com os H no rótulo (a metila inclinada da plana: H3C). */
function comHidrogenios(mol, manter = new Set()) {
  const atomos = mol.atomos.map((a) => ({ ...a, hTotal: manter.has(a.id) ? a.hTotal : 0, hOrig: a.hTotal, ordemViz: a.ordemViz.slice() }));
  const ligacoes = mol.ligacoes.map((l) => ({ ...l, o: l.k }));
  for (const a of mol.atomos) for (let j = 0; j < (manter.has(a.id) ? 0 : a.hTotal); j++) {
    const h = { el: "H", id: atomos.length, hTotal: 0, carga: 0, aromatico: false, isotopo: null, hidrogenio: true, ordemViz: [a.id] };
    atomos.push(h);
    ligacoes.push({ a: a.id, b: h.id, o: 1, k: 1, id: ligacoes.length });
    const ov = atomos[a.id].ordemViz, ix = ov.indexOf("H");
    if (ix >= 0) ov[ix] = h.id;
  }
  return montar(atomos, ligacoes);
}
const kekule = (mol) => montar(mol.atomos, mol.ligacoes.map((l) => ({ ...l, o: l.k })));
const ler = (x) => (typeof x === "string" ? lerSmiles(x) : x);

/** Fórmula molecular no sistema de Hill (C, H, depois os outros em ordem alfabética), com a carga. */
export function formulaMolecular(x) {
  const { atomos } = ler(x);
  const n = {};
  let carga = 0;
  for (const a of atomos) { n[a.el] = (n[a.el] || 0) + 1; n.H = (n.H || 0) + a.hTotal; carga += a.carga; }
  if (!n.H) delete n.H;
  const ordem = n.C ? ["C", "H", ...Object.keys(n).filter((e) => e !== "C" && e !== "H").sort()] : Object.keys(n).sort();
  const q = carga ? (Math.abs(carga) > 1 ? Math.abs(carga) : "") + (carga > 0 ? "+" : "-") : "";
  return ordem.filter((e) => n[e]).map((e) => e + (n[e] > 1 ? n[e] : "")).join("") + q;
}

/** Quantas ligações simples, duplas e triplas (com as C–H), e σ e π. */
export function contarLigacoes(x) {
  const mol = ler(x);
  const r = { simples: mol.atomos.reduce((t, a) => t + a.hTotal, 0), duplas: 0, triplas: 0 };
  for (const l of mol.ligacoes) r[l.k === 3 ? "triplas" : l.k === 2 ? "duplas" : "simples"]++;
  r.sigma = r.simples + r.duplas + r.triplas;
  r.pi = r.duplas + 2 * r.triplas;
  return r;
}
function textoLigacoes(r) {
  const p = [];
  if (r.simples) p.push(`${r.simples} simples`);
  if (r.duplas) p.push(`${r.duplas} dupla${r.duplas > 1 ? "s" : ""}`);
  if (r.triplas) p.push(`${r.triplas} tripla${r.triplas > 1 ? "s" : ""}`);
  return p.length ? p.join(", ").replace(/, ([^,]*)$/, " e $1") : "ligação iônica";
}

// ---------- geometria ----------
const v2 = (x, y) => ({ x, y });
const soma = (a, b) => v2(a.x + b.x, a.y + b.y), menos = (a, b) => v2(a.x - b.x, a.y - b.y), vezes = (a, k) => v2(a.x * k, a.y * k);
const ang = (a) => Math.atan2(a.y, a.x), polar = (t, r = 1) => v2(Math.cos(t) * r, Math.sin(t) * r);
const media = (ps) => vezes(ps.reduce(soma, v2(0, 0)), 1 / Math.max(1, ps.length));
const RAD = Math.PI / 180;
const distAng = (p, q) => { const d = Math.abs(p - q) % (2 * Math.PI); return Math.min(d, 2 * Math.PI - d); };

function caminho(viz, s, t, proibida) {
  const pai = new Map([[s, -1]]), fila = [s];
  while (fila.length) {
    const u = fila.shift();
    if (u === t) break;
    for (const { v, l } of viz[u]) if (l !== proibida && !pai.has(v)) { pai.set(v, u); fila.push(v); }
  }
  if (!pai.has(t)) return null;
  const c = [];
  for (let x = t; x !== -1; x = pai.get(x)) c.push(x);
  return c.reverse();
}

function componentes(mol) {
  const vistos = new Array(mol.atomos.length).fill(false), comps = [];
  for (let s = 0; s < mol.atomos.length; s++) {
    if (vistos[s]) continue;
    const c = [], fila = [s];
    vistos[s] = true;
    while (fila.length) { const u = fila.shift(); c.push(u); for (const { v } of mol.viz[u]) if (!vistos[v]) { vistos[v] = true; fila.push(v); } }
    comps.push(c);
  }
  return comps;
}

/** Anéis menores independentes (o menor ciclo de cada ligação, escolhidos por eliminação em GF(2)). */
function acharAneis(mol) {
  const { atomos, ligacoes, viz } = mol;
  const chave = new Map(ligacoes.map((l) => [Math.min(l.a, l.b) + "," + Math.max(l.a, l.b), l.id]));
  const cand = new Map();
  for (const l of ligacoes) {
    const c = caminho(viz, l.a, l.b, l);
    if (!c) continue;
    let bits = 0n;
    c.forEach((u, j) => { const w = c[(j + 1) % c.length]; bits |= 1n << BigInt(chave.get(Math.min(u, w) + "," + Math.max(u, w))); });
    cand.set(bits, c);
  }
  const alvo = ligacoes.length - atomos.length + componentes(mol).length;
  const base = [], aneis = [];
  const alto = (x) => x.toString(2).length;
  for (const [bits, c] of [...cand].sort((a, b) => a[1].length - b[1].length)) {
    if (aneis.length >= alvo) break;
    let x = bits;
    for (const b of base) if (x & (1n << BigInt(alto(b) - 1))) x ^= b;
    if (!x) continue;
    base.push(x);
    base.sort((a, b) => alto(b) - alto(a));
    aneis.push(c);
  }
  return aneis;
}

/** Coordenadas locais de um sistema de anéis: o primeiro anel regular, os outros encostados num lado comum. */
function arranjarSistema(aneis) {
  const P = new Map(), feitos = [];
  const ordem = [...aneis].sort((a, b) => Math.abs(a.length - 6) - Math.abs(b.length - 6));
  const k0 = ordem[0].length, R0 = 0.5 / Math.sin(Math.PI / k0);
  ordem[0].forEach((a, j) => P.set(a, polar(Math.PI / 2 + (j * 2 * Math.PI) / k0, R0)));
  feitos.push(ordem[0]);
  let resto = ordem.slice(1);
  while (resto.length) {
    let feito = false;
    for (const anel of resto) {
      const k = anel.length, R = 0.5 / Math.sin(Math.PI / k), apot = 0.5 / Math.tan(Math.PI / k);
      let lado = null;
      for (let j = 0; j < k && lado == null; j++) if (P.has(anel[j]) && P.has(anel[(j + 1) % k])) lado = j;
      if (lado != null) { // fundido: do outro lado da aresta comum
        const u = anel[lado], w = anel[(lado + 1) % k];
        const velho = feitos.find((r) => r.includes(u) && r.includes(w)) || feitos[0];
        const cv = media(velho.map((a) => P.get(a))), m = media([P.get(u), P.get(w)]);
        const d = menos(P.get(w), P.get(u));
        let nrm = vezes(v2(-d.y, d.x), 1 / Math.hypot(d.x, d.y));
        if ((m.x - cv.x) * nrm.x + (m.y - cv.y) * nrm.y < 0) nrm = vezes(nrm, -1);
        const c = soma(m, vezes(nrm, apot));
        const tu = ang(menos(P.get(u), c)), tw = ang(menos(P.get(w), c));
        let passo = tw - tu;
        while (passo > Math.PI) passo -= 2 * Math.PI;
        while (passo < -Math.PI) passo += 2 * Math.PI;
        for (let j = 0; j < k; j++) { const a = anel[(lado + j) % k]; if (!P.has(a)) P.set(a, soma(c, polar(tu + j * passo, R))); }
      } else {
        const j = anel.findIndex((a) => P.has(a));
        if (j < 0) continue;
        const s = anel[j], velho = feitos.find((r) => r.includes(s)); // espiro: anel novo do lado de fora
        const fora = menos(P.get(s), media(velho.map((a) => P.get(a)))), c = soma(P.get(s), vezes(fora, R / Math.hypot(fora.x, fora.y)));
        const t = ang(menos(P.get(s), c));
        for (let q = 0; q < k; q++) { const a = anel[(j + q) % k]; if (!P.has(a)) P.set(a, soma(c, polar(t + (q * 2 * Math.PI) / k, R))); }
      }
      feitos.push(anel);
      resto = resto.filter((r) => r !== anel);
      feito = true;
      break;
    }
    if (!feito) break;
  }
  return P;
}

/** Posição de cada átomo (ligação = 1, y para cima). estilo "bastao": zigue-zague de 120°;
 *  "plana": cadeia reta, ramos e H a 90° (H–C–C–O–H com os H em cima e embaixo), =CH2 a 120°. */
export function arranjar(mol, estilo = "bastao") {
  const { atomos, viz } = mol, n = atomos.length, plana = estilo === "plana";
  const aneis = acharAneis(mol);
  const sis = [];
  for (const r of aneis) {
    const juntos = sis.filter((s) => r.some((a) => s.atomos.has(a)));
    const novo = { aneis: [r, ...juntos.flatMap((s) => s.aneis)], atomos: new Set([...r, ...juntos.flatMap((s) => [...s.atomos])]) };
    for (const s of juntos) sis.splice(sis.indexOf(s), 1);
    sis.push(novo);
  }
  const sisDe = new Array(n).fill(null);
  for (const s of sis) for (const a of s.atomos) sisDe[a] = s;
  const estereo = new Set(mol.ligacoes.filter((l) => l.o === 2 && [l.a, l.b].every((c) => viz[c].some((x) => x.l !== l && x.l.d))).map((l) => l.id));
  const pos = new Array(n), feito = new Array(n).fill(false);
  const tamanho = (v, de) => {
    const vistos = new Set([de, v]), fila = [v];
    while (fila.length) { const u = fila.shift(); for (const { v: w } of viz[u]) if (!vistos.has(w) && !feito[w]) { vistos.add(w); fila.push(w); } }
    return vistos.size;
  };
  const ordenar = (lista, de) => lista.sort((a, b) => (atomos[a.v].hidrogenio ? 1 : 0) - (atomos[b.v].hidrogenio ? 1 : 0) || tamanho(b.v, de) - tamanho(a.v, de));
  const colocarSistema = (s, entrada, ondeEntrada, rumoPai) => {
    const L = arranjarSistema(s.aneis);
    let rot = 0, origem = v2(0, 0), ref = v2(0, 0);
    if (entrada != null) {
      const fora = menos(L.get(entrada), media(viz[entrada].filter((x) => s.atomos.has(x.v)).map((x) => L.get(x.v))));
      rot = rumoPai - ang(fora);
      origem = ondeEntrada;
      ref = L.get(entrada);
    }
    const c = Math.cos(rot), sn = Math.sin(rot);
    for (const a of s.atomos) { const p = menos(L.get(a), ref); pos[a] = soma(origem, v2(p.x * c - p.y * sn, p.x * sn + p.y * c)); feito[a] = true; }
    const centros = s.aneis.map((r) => media(r.map((x) => pos[x])));
    for (const a of s.atomos) {
      const fora = ordenar(viz[a].filter((x) => !feito[x.v]), a);
      if (!fora.length) continue;
      // no maior vão entre as ligações; empate (junção de hexágonos): o vão mais longe dos anéis
      const rumos = viz[a].filter((x) => feito[x.v]).map((x) => ang(menos(pos[x.v], pos[a]))).sort((p, q) => p - q);
      const vaos = rumos.map((r, j) => { const prox = j + 1 < rumos.length ? rumos[j + 1] : rumos[0] + 2 * Math.PI; return { t: r + (prox - r) / 2, g: prox - r }; });
      const maior = Math.max(...vaos.map((v) => v.g));
      const longe = (t) => Math.min(...centros.map((cc) => Math.hypot(pos[a].x + Math.cos(t) * 0.6 - cc.x, pos[a].y + Math.sin(t) * 0.6 - cc.y)));
      const t = vaos.filter((v) => v.g > maior - 0.1).sort((p, q) => longe(q.t) - longe(p.t))[0].t;
      const abre = fora.length === 1 ? [0] : fora.length === 2 ? [35, -35] : [60, 0, -60];
      fora.forEach((x, j) => colocar(x.v, a, t + (abre[j] ?? 0) * RAD, 1));
    }
  };
  const colocar = (v, de, rumo, lado) => {
    if (feito[v]) return;
    if (sisDe[v]) { colocarSistema(sisDe[v], v, soma(pos[de], polar(rumo)), rumo + Math.PI); return; }
    pos[v] = soma(pos[de], polar(rumo));
    feito[v] = true;
    const filhos = ordenar(viz[v].filter((x) => !feito[x.v]), v);
    const k = filhos.length;
    if (!k) return;
    const ligPai = viz[v].find((x) => x.v === de)?.l;
    const linear = viz[v].some((x) => x.l.o === 3) || viz[v].filter((x) => x.l.o === 2).length === 2;
    if (linear && k === 1) return colocar(filhos[0].v, v, rumo, lado);
    // na plana, átomo de dupla com cis/trans fica a 120° (H3C e CH3 do mesmo lado ou em lados opostos)
    if (plana && !viz[v].some((x) => x.l.o === 2 && estereo.has(x.l.id))) {
      if (ligPai?.o === 2 && k === 2 && filhos.every((x) => atomos[x.v].hidrogenio)) { // =CH2: H a 120°
        colocar(filhos[0].v, v, rumo + 60 * RAD, -lado);
        colocar(filhos[1].v, v, rumo - 60 * RAD, lado);
        return;
      }
      const vagas = [0, 90 * lado, -90 * lado, 45 * lado, -45 * lado, 135 * lado, -135 * lado]; // diagonais só se faltar (PCl5)
      for (const x of [...filhos.filter((y) => !atomos[y.v].hidrogenio), ...filhos.filter((y) => atomos[y.v].hidrogenio)]) {
        const t = vagas.shift() ?? 0;
        colocar(x.v, v, rumo + t * RAD, -lado);
      }
      return;
    }
    if (k === 1) return colocar(filhos[0].v, v, rumo + lado * 60 * RAD, -lado);
    if (k === 2) { colocar(filhos[0].v, v, rumo + lado * 60 * RAD, -lado); colocar(filhos[1].v, v, rumo - lado * 60 * RAD, lado); return; }
    const leque = k === 3 ? [0, 90, -90] : Array.from({ length: k }, (_, j) => -90 + (180 * j) / (k - 1));
    filhos.forEach((x, j) => colocar(x.v, v, rumo + leque[j] * RAD, -lado));
  };
  let deslocX = 0;
  for (const comp of componentes(mol)) {
    const anelado = comp.filter((a) => sisDe[a]);
    if (anelado.length) {
      colocarSistema(anelado.map((a) => sisDe[a]).sort((a, b) => b.atomos.size - a.atomos.size)[0], null);
    } else {
      const pesados = comp.filter((a) => !atomos[a].hidrogenio);
      const dentro = (a) => (pesados.length ? !atomos[a].hidrogenio : true);
      const longe = (s) => { const d = new Map([[s, 0]]), f = [s]; let u = s; while (f.length) { u = f.shift(); for (const { v } of viz[u]) if (!d.has(v) && dentro(v)) { d.set(v, d.get(u) + 1); f.push(v); } } return u; };
      let ini = longe(longe(pesados[0] ?? comp[0]));
      if (plana) { // cadeia da esquerda para a direita começando pelo carbono (H3C–…–OH, H–C≡N)
        const outra = longe(ini), boa = (a) => (atomos[a].el === "C" ? 2 : 0) + (viz[a].filter((x) => dentro(x.v)).length <= 1 ? 1 : 0);
        if (boa(outra) > boa(ini) || (boa(outra) === boa(ini) && outra < ini)) ini = outra;
      }
      const ligDupla = plana && mol.ligacoes.find((l) => estereo.has(l.id) && comp.includes(l.a));
      if (ligDupla) ini = ligDupla.a; // cis/trans na plana: a dupla deitada no meio, substituintes a 120°
      pos[ini] = v2(0, 0);
      feito[ini] = true;
      const f = ordenar(viz[ini].filter((x) => !feito[x.v]), ini);
      if (ligDupla) {
        colocar(ligDupla.b, ini, 0, 1);
        f.filter((x) => x.v !== ligDupla.b).forEach((x, j) => colocar(x.v, ini, (j ? -120 : 120) * RAD, j ? 1 : -1));
      } else if (plana) {
        const pesado = f.filter((x) => !atomos[x.v].hidrogenio);
        if (!pesado.length) f.forEach((x, j) => colocar(x.v, ini, [180, 0, -90, 90, 135, 45][j] * RAD, -1)); // H2O, NH3, CH4: H–X–H
        else {
          const dupla = pesado[0].l.o === 2 && f.length === 3;
          const rumos = dupla ? [0, 120, -120] : [0, 180, 90, -90, 135, -135];
          f.forEach((x, j) => colocar(x.v, ini, rumos[j] * RAD, -1));
        }
      } else if (f.length) colocar(f[0].v, ini, 30 * RAD, -1);
    }
    corrigirCisTrans(mol, comp, pos);
    desembaracar(mol, comp, pos);
    const xs = comp.map((a) => pos[a].x), ys = comp.map((a) => pos[a].y);
    const dx = deslocX - Math.min(...xs), cy = (Math.min(...ys) + Math.max(...ys)) / 2;
    for (const a of comp) pos[a] = v2(pos[a].x + dx, pos[a].y - cy);
    deslocX = Math.max(...comp.map((a) => pos[a].x)) + 1.9;
  }
  return { pos, aneis };
}

/** Dupla com / \ dos dois lados: se o desenho saiu com o lado errado, espelha um lado na linha da dupla. */
function corrigirCisTrans(mol, comp, pos) {
  const { ligacoes, viz } = mol;
  const sobe = (c, x) => (x.l.d === "/" ? 1 : -1) * (x.l.b === c ? -1 : 1);
  for (const l of ligacoes) {
    if (l.o !== 2 || !comp.includes(l.a)) continue;
    const xa = viz[l.a].find((x) => x.l !== l && x.l.d), xb = viz[l.b].find((x) => x.l !== l && x.l.d);
    if (!xa || !xb) continue;
    const cis = sobe(l.a, xa) === sobe(l.b, xb);
    const P = pos[l.a], d = menos(pos[l.b], P);
    const lado = (p) => Math.sign(d.x * (p.y - P.y) - d.y * (p.x - P.x));
    if ((lado(pos[xa.v]) === lado(pos[xb.v])) === cis) continue;
    // todo o lado de l.b (os substituintes dele e o que vem depois) passa para o outro lado da dupla
    const vistos = new Set([l.b]), fila = [l.b];
    let anel = false;
    while (fila.length) { const u = fila.shift(); for (const { v, l: m } of viz[u]) { if (m === l) continue; if (v === l.a) anel = true; else if (!vistos.has(v)) { vistos.add(v); fila.push(v); } } }
    if (anel) continue;
    vistos.delete(l.b);
    espelhar(pos, vistos, P, pos[l.b]);
  }
}
function espelhar(pos, conjunto, P, Q) {
  const d = menos(Q, P), dd = d.x * d.x + d.y * d.y;
  for (const u of conjunto) {
    const w = menos(pos[u], P), pr = soma(P, vezes(d, (w.x * d.x + w.y * d.y) / dd));
    pos[u] = menos(vezes(pr, 2), pos[u]);
  }
}

/** Ramos que se sobrepõem (ácido cítrico): espelha o lado menor de uma ligação simples fora de anel na reta
 *  da própria ligação, se isso afasta os átomos. Espelhar numa ligação simples não muda ângulos nem o cis/trans (na dupla mudaria: fica de fora). */
function desembaracar(mol, comp, pos) {
  if (comp.length > 120) return;
  const { viz, ligacoes } = mol;
  const ligados = new Set(ligacoes.flatMap((l) => [l.a + "," + l.b, l.b + "," + l.a]));
  const aperto = () => {
    let s = 0;
    for (let i = 0; i < comp.length; i++) for (let j = i + 1; j < comp.length; j++) {
      const a = comp[i], b = comp[j];
      if (ligados.has(a + "," + b)) continue;
      const d = Math.hypot(pos[a].x - pos[b].x, pos[a].y - pos[b].y);
      if (d < 1.2) s += (1.2 - d) ** 2;
    }
    return s;
  };
  const lado = (l) => {
    const vistos = new Set([l.b]), fila = [l.b];
    while (fila.length) { const u = fila.shift(); for (const { v, l: m } of viz[u]) { if (m === l) continue; if (v === l.a) return null; if (!vistos.has(v)) { vistos.add(v); fila.push(v); } } }
    return vistos;
  };
  let atual = aperto();
  for (let passada = 0; passada < 4 && atual > 1e-9; passada++) {
    let melhorou = false;
    for (const l of ligacoes) {
      if (!comp.includes(l.a) || l.o > 1) continue; // espelhar na própria dupla trocaria cis por trans
      let s = lado(l);
      if (!s || s.size < 2 || s.size > comp.length - 2) continue;
      if (s.size > comp.length / 2) s = new Set(comp.filter((a) => !s.has(a)));
      const guarda = new Map([...s].map((u) => [u, pos[u]]));
      espelhar(pos, s, pos[l.a], pos[l.b]);
      const novo = aperto();
      if (novo < atual - 1e-9) { atual = novo; melhorou = true; } else for (const [u, p] of guarda) pos[u] = p;
    }
    if (!melhorou) break;
  }
}

/** Cunhas de @/@@: para cada centro quiral, uma ligação (o ramo menor, fora de anel) vira cunha cheia
 *  (para o leitor) ou tracejada (para trás), a que reproduz a quiralidade escrita. Sem ramo fora de
 *  anel, o H aparece escrito com a cunha. Convenção conferida contra a L-alanina (S). */
export function cunhas(mol, pos, aneis) {
  const naAnel = new Set();
  for (const r of aneis) r.forEach((u, j) => naAnel.add(Math.min(u, r[(j + 1) % r.length]) + "," + Math.max(u, r[(j + 1) % r.length])));
  const res = [], usadas = new Set();
  const tam = (v, de) => { const vistos = new Set([de, v]), f = [v]; while (f.length) { const u = f.shift(); for (const { v: w } of mol.viz[u]) if (!vistos.has(w)) { vistos.add(w); f.push(w); } } return vistos.size; };
  for (const a of mol.atomos) {
    if (!a.quiral || a.ordemViz.some((x) => typeof x === "object")) continue;
    const ov = a.ordemViz, X = pos[a.id];
    if (ov.length !== 4) continue;
    const plano = (id) => { const d = menos(pos[id], X), n = Math.hypot(d.x, d.y) || 1; return [d.x / n, d.y / n, 0]; };
    const viz = mol.viz[a.id];
    const cands = viz.filter((x) => !naAnel.has(Math.min(a.id, x.v) + "," + Math.max(a.id, x.v)) && !usadas.has(x.l.id))
      .sort((p, q) => (mol.atomos[q.v].quiral ? 0 : 1) - (mol.atomos[p.v].quiral ? 0 : 1) || tam(p.v, a.id) - tam(q.v, a.id));
    const temH = ov.includes("H");
    let rumoH = null;
    if (temH) { const s = viz.map((x) => plano(x.v)).reduce((t, v) => [t[0] + v[0], t[1] + v[1]], [0, 0]); rumoH = Math.atan2(-s[1], -s[0]); }
    const tenta = (escolha) => { // escolha: id do vizinho ou "H"
      for (const z of [1, -1]) {
        const vet = (id) => {
          if (id === "H") return escolha === "H" ? [Math.cos(rumoH) * 0.6, Math.sin(rumoH) * 0.6, 0.8 * z] : [Math.cos(rumoH) * 0.4, Math.sin(rumoH) * 0.4, -0.9 * z];
          const p = plano(id);
          return id === escolha ? [p[0] * 0.6, p[1] * 0.6, 0.8 * z] : p;
        };
        const [p0, p1, p2, p3] = ov.map(vet);
        const d1 = p1.map((c, j) => c - p0[j]), d2 = p2.map((c, j) => c - p0[j]), d3 = p3.map((c, j) => c - p0[j]);
        const V = d1[0] * (d2[1] * d3[2] - d2[2] * d3[1]) - d1[1] * (d2[0] * d3[2] - d2[2] * d3[0]) + d1[2] * (d2[0] * d3[1] - d2[1] * d3[0]);
        if (Math.abs(V) > 1e-6 && (V < 0) === (a.quiral === "@")) return z;
      }
      return 0;
    };
    let feito = false;
    for (const c of cands) {
      const z = tenta(c.v);
      if (z) { res.push({ centro: a.id, viz: c.v, tipo: z > 0 ? "cunha" : "tracejada" }); usadas.add(c.l.id); feito = true; break; }
    }
    if (!feito && temH) { const z = tenta("H"); if (z) res.push({ centro: a.id, viz: "H", rumo: rumoH, tipo: z > 0 ? "cunha" : "tracejada" }); }
  }
  return res;
}

// ---------- desenho ----------
const largura = (t, FS) => [...t.replace(/\^/g, "")].reduce((s, c) => s + FS * (/[A-Z]/.test(c) ? 0.64 : /[a-z]/.test(c) ? 0.5 : /\d/.test(c) ? 0.42 : 0.45), 0);
/** "H3C", "NH4^+" → tspans com índice embaixo e carga em cima (deslocamento absoluto: a âncora centra o rótulo todo). */
function tspans(t, FS) {
  let out = "", desl = 0;
  const vai = (alvo) => { const d = alvo - desl; desl = alvo; return d ? ` dy="${d.toFixed(2)}"` : ""; };
  for (const m of t.matchAll(/(\d+)|\^([0-9]*[+−])|([^\d^]+)/g)) {
    if (m[1]) out += `<tspan${vai(FS * 0.3)} font-size="${(FS * 0.68).toFixed(1)}">${m[1]}</tspan>`;
    else if (m[2]) out += `<tspan${vai(-FS * 0.42)} font-size="${(FS * 0.68).toFixed(1)}">${m[2]}</tspan>`;
    else out += `<tspan${vai(0)}>${esc(m[3])}</tspan>`;
  }
  return out;
}
const textoCarga = (q) => (Math.abs(q) > 1 ? Math.abs(q) : "") + (q > 0 ? "+" : MENOS);
const FONTE = "'Cambria Math',Cambria,serif";

function moldura(P, extras, M, B, escala, titulo, corpo) {
  const xs = [...P.map((p) => p.x), ...extras.map((p) => p.x)], ys = [...P.map((p) => p.y), ...extras.map((p) => p.y)];
  const x0 = Math.min(...xs) - M, y0 = Math.min(...ys) - M, w = Math.max(...xs) - Math.min(...xs) + 2 * M, h = Math.max(...ys) - Math.min(...ys) + 2 * M;
  const em = (v) => ((v / B) * escala).toFixed(2) + "em";
  const t = titulo ? `<title>${esc(titulo)}</title>` : "";
  return `<svg xmlns="http://www.w3.org/2000/svg" class="molecula" viewBox="${x0.toFixed(1)} ${y0.toFixed(1)} ${w.toFixed(1)} ${h.toFixed(1)}" width="${em(w)}" height="${em(h)}" role="img"${titulo ? ` aria-label="${esc(titulo)}"` : ""}>${t}${corpo}</svg>`;
}

/** Bastão, plana e condensada: traços entre os átomos. */
function svgTracos(mol, tipo, op) {
  const { atomos, ligacoes, viz } = mol;
  const { pos, aneis } = arranjar(mol, tipo === "bastao" ? "bastao" : "plana");
  const B = { condensada: 42, plana: 34 }[tipo] ?? 30, FS = 14.5, TR = 1.35;
  const P = pos.map((p) => v2(p.x * B, -p.y * B));
  const ordemL = (l) => (tipo === "bastao" && !op.kekule ? l.o : l.k);
  const circulos = tipo === "bastao" && !op.kekule ? aneis.filter((r) => r.every((a) => atomos[a].aromatico)) : [];
  const rotulado = atomos.map((a) => tipo !== "bastao" || a.el !== "C" || a.carga || a.isotopo || !viz[a.id].length || op.carbonos);
  const hEsq = atomos.map((a) => a.hTotal && viz[a.id].reduce((t, z) => t + (P[z.v].x - P[a.id].x), 0) > 4);
  // rótulo: na condensada o grupo inteiro (H3C, CH2, OH) centrado; nos outros o símbolo centrado e os H ao lado
  const grupo = (a) => {
    const h = a.hTotal ? "H" + (a.hTotal > 1 ? a.hTotal : "") : "";
    return (hEsq[a.id] ? h + a.el : a.el + h) + (a.carga ? "^" + textoCarga(a.carga) : "");
  };
  const caixa = (a) => (tipo === "condensada" ? largura(grupo(a), FS) / 2 : largura(a.el, FS) / 2);
  const recuo = (a, u) => {
    if (!rotulado[a]) return 0;
    const hw = caixa(atomos[a]) + 1.6, hh = FS * 0.5;
    return Math.min(Math.abs(u.x) > 1e-6 ? hw / Math.abs(u.x) : Infinity, Math.abs(u.y) > 1e-6 ? hh / Math.abs(u.y) : Infinity) + 0.8;
  };
  const partes = [], cheios = [], extras = [];
  const linha = (p, q) => partes.push(`<line x1="${p.x.toFixed(2)}" y1="${p.y.toFixed(2)}" x2="${q.x.toFixed(2)}" y2="${q.y.toFixed(2)}"/>`);
  const est = tipo === "bastao" ? cunhas(mol, pos, aneis) : [];
  const cunhaDe = new Map(est.filter((c) => c.viz !== "H").map((c) => [c.centro + "," + c.viz, c]));
  const cunha = (p, q, tipoC) => { // estreita no centro quiral, larga na ponta
    const d = menos(q, p), len = Math.hypot(d.x, d.y), nrm = vezes(v2(-d.y, d.x), 1 / len), larga = B * 0.11;
    if (tipoC === "cunha") cheios.push(`<polygon points="${p.x.toFixed(2)},${p.y.toFixed(2)} ${soma(q, vezes(nrm, larga)).x.toFixed(2)},${soma(q, vezes(nrm, larga)).y.toFixed(2)} ${soma(q, vezes(nrm, -larga)).x.toFixed(2)},${soma(q, vezes(nrm, -larga)).y.toFixed(2)}"/>`);
    else for (let j = 1; j <= 6; j++) { const t = j / 6.4, c = soma(p, vezes(d, t)), w = larga * t; linha(soma(c, vezes(nrm, w)), soma(c, vezes(nrm, -w))); }
  };
  for (const l of ligacoes) {
    let p = P[l.a], q = P[l.b];
    const d = menos(q, p), len = Math.hypot(d.x, d.y), u = vezes(d, 1 / len), nrm = v2(-u.y, u.x);
    p = soma(p, vezes(u, recuo(l.a, u)));
    q = menos(q, vezes(u, recuo(l.b, u)));
    const o = ordemL(l);
    const c1 = cunhaDe.get(l.a + "," + l.b), c2 = cunhaDe.get(l.b + "," + l.a);
    if (c1) { cunha(p, q, c1.tipo); continue; }
    if (c2) { cunha(q, p, c2.tipo); continue; }
    if (o === 1 || o === 1.5) { linha(p, q); continue; }
    if (o === 3) { for (const k of [-1, 0, 1]) linha(soma(p, vezes(nrm, k * 3.6)), soma(q, vezes(nrm, k * 3.6))); continue; }
    // dupla: dentro do anel; letra nas duas pontas ou ponta solta: centrada; senão para o lado dos vizinhos
    let lado = 0;
    const doAnel = aneis.find((r) => { const i = r.indexOf(l.a), j = r.indexOf(l.b); return i >= 0 && j >= 0 && (Math.abs(i - j) === 1 || Math.abs(i - j) === r.length - 1); });
    if (!(rotulado[l.a] && rotulado[l.b])) {
      if (doAnel) { const c = media(doAnel.map((a) => P[a])); lado = Math.sign((c.x - p.x) * nrm.x + (c.y - p.y) * nrm.y) || 1; }
      else if (viz[l.a].length > 1 && viz[l.b].length > 1) {
        const c = media([...viz[l.a], ...viz[l.b]].filter((x) => x.v !== l.a && x.v !== l.b).map((x) => P[x.v]));
        lado = Math.sign((c.x - p.x) * nrm.x + (c.y - p.y) * nrm.y) || 1;
      }
    }
    if (!lado) { for (const k of [-1, 1]) linha(soma(p, vezes(nrm, k * 2.6)), soma(q, vezes(nrm, k * 2.6))); continue; }
    linha(p, q);
    const enc = B * 0.16;
    linha(soma(soma(p, vezes(nrm, lado * 5.2)), vezes(u, rotulado[l.a] ? 0 : enc)), menos(soma(q, vezes(nrm, lado * 5.2)), vezes(u, rotulado[l.b] ? 0 : enc)));
  }
  for (const r of circulos) {
    const c = media(r.map((a) => P[a])), apot = (0.5 / Math.tan(Math.PI / r.length)) * B;
    partes.push(`<circle cx="${c.x.toFixed(2)}" cy="${c.y.toFixed(2)}" r="${(apot * 0.62).toFixed(2)}" fill="none"/>`);
  }
  const textos = [];
  const cor = (a) => (op.cores && CORES_EL[a.el] ? ` fill="${CORES_EL[a.el]}"` : "");
  for (const c of est.filter((x) => x.viz === "H")) { // H escrito com a cunha (centro quiral só com ligações de anel)
    const X = P[c.centro], Q = soma(X, v2(Math.cos(c.rumo) * B * 0.8, -Math.sin(c.rumo) * B * 0.8));
    const u = vezes(menos(Q, X), 1 / Math.hypot(Q.x - X.x, Q.y - X.y));
    cunha(X, menos(Q, vezes(u, FS * 0.5)), c.tipo);
    textos.push(`<text x="${Q.x.toFixed(2)}" y="${Q.y.toFixed(2)}" text-anchor="middle" dominant-baseline="central">H</text>`);
    extras.push(Q);
  }
  for (const a of atomos) {
    if (!rotulado[a.id]) continue;
    const { x, y } = P[a.id];
    if (tipo === "condensada") { textos.push(`<text x="${x.toFixed(2)}" y="${y.toFixed(2)}" text-anchor="middle" dominant-baseline="central"${cor(a)}>${tspans(grupo(a), FS)}</text>`); continue; }
    const w = largura(a.el, FS) / 2, wH = a.hTotal ? FS * (a.hTotal > 1 ? 1.0 : 0.66) : 0, pq = FS * 0.7;
    textos.push(`<text x="${x.toFixed(2)}" y="${y.toFixed(2)}" text-anchor="middle" dominant-baseline="central"${cor(a)}>${a.el}</text>`);
    let ini = x - w, fim = x + w;
    if (a.hTotal) {
      const h = `H${a.hTotal > 1 ? `<tspan font-size="68%" dy=".32em">${a.hTotal}</tspan>` : ""}`;
      if (hEsq[a.id]) { textos.push(`<text x="${(x - w).toFixed(2)}" y="${y.toFixed(2)}" text-anchor="end" dominant-baseline="central"${cor(a)}>${h}</text>`); ini -= wH; }
      else { textos.push(`<text x="${(x + w).toFixed(2)}" y="${y.toFixed(2)}" dominant-baseline="central"${cor(a)}>${h}</text>`); fim += wH; }
    }
    const peq = (t, px, py, aoFim) => textos.push(`<text x="${px.toFixed(2)}" y="${py.toFixed(2)}" font-size="${pq.toFixed(1)}" dominant-baseline="central"${aoFim ? ' text-anchor="end"' : ""}>${t}</text>`);
    if (a.isotopo) peq(a.isotopo, ini - 0.6, y - FS * 0.42, true);
    if (a.carga) { // a carga vai para o canto livre: direita em cima, em cima, direita embaixo…
      const rumos = viz[a.id].map((z) => Math.atan2(P[z.v].y - y, P[z.v].x - x));
      const folga = (t) => Math.min(Math.PI, ...rumos.map((r) => distAng(r, t)));
      const cantos = [[-35, fim + 0.5, y - FS * 0.42], [-90, x + w * 0.2, y - FS * 0.95], [35, fim + 0.5, y + FS * 0.42], [-145, ini - 0.5, y - FS * 0.42, 1], [145, ini - 0.5, y + FS * 0.42, 1]];
      const c = cantos.find(([t]) => folga(t * RAD) >= 50 * RAD) || cantos[0];
      peq(textoCarga(a.carga), c[1], c[2], c[3]);
    }
  }
  const corpo = `<g stroke="currentColor" stroke-width="${TR}" stroke-linecap="round">${partes.join("")}</g>`
    + `<g fill="currentColor">${cheios.join("")}</g>`
    + `<g fill="currentColor" font-family="${FONTE}" font-size="${FS}">${textos.join("")}</g>`;
  return moldura(P, extras, FS * (tipo === "condensada" ? 2.2 : 1.5), B, op.escala ?? { condensada: (B / FS) * 0.95, plana: (B / FS) * 0.95 }[tipo] ?? 1.9, op.titulo, corpo);
}

/** Direções livres em volta de um átomo para os pares isolados (graus no SVG: 0 = direita, −90 = em cima). */
function direcoesLivres(rumos, n) {
  const esc0 = [];
  const mx = rumos.reduce((t, r) => t + Math.cos(r), 0), my = rumos.reduce((t, r) => t + Math.sin(r), 0);
  const cand = [];
  if (rumos.length && Math.hypot(mx, my) > 0.3) cand.push(Math.atan2(-my, -mx)); // do lado oposto às ligações
  cand.push(-Math.PI / 2, Math.PI / 2, Math.PI, 0);
  for (const c of cand) if (esc0.length < n && rumos.every((r) => distAng(r, c) >= 50 * RAD) && esc0.every((e) => distAng(e, c) >= 60 * RAD)) esc0.push(c);
  while (esc0.length < n) { // maior vão
    const todos = [...rumos, ...esc0].map((r) => ((r % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI)).sort((p, q) => p - q);
    if (!todos.length) { esc0.push(-Math.PI / 2); continue; }
    let melhor = 0, vao = -1;
    todos.forEach((r, j) => { const prox = j + 1 < todos.length ? todos[j + 1] : todos[0] + 2 * Math.PI; if (prox - r > vao) { vao = prox - r; melhor = r + vao / 2; } });
    esc0.push(melhor);
  }
  return esc0;
}

/** Fórmula eletrônica de Lewis: cada ligação vira pares de pontos entre os átomos (um ponto de cada
 *  átomo, na cor dele), os pares isolados vão nos lados livres, íons entre colchetes com a carga. */
function svgLewis(base, op) {
  const mol = comHidrogenios(base);
  const { atomos, ligacoes, viz } = mol;
  const { pos } = arranjar(mol, "plana");
  const B = 38, FS = 16, R = 2.05, PASSO = 6.4;
  const P = pos.map((p) => v2(p.x * B, -p.y * B));
  const umaCor = op.limpa || op.mono;
  const cor = new Array(atomos.length);
  for (const a of componentes(mol).flat()) { // vizinhos sempre de cores diferentes: cada par mostra de quem é cada elétron
    const usados = new Set(viz[a].map((x) => cor[x.v]).filter(Boolean));
    const lista = atomos[a].el === "H" ? ["currentColor", ...PALETA] : [...PALETA, "currentColor"];
    cor[a] = umaCor ? "currentColor" : lista.find((c) => !usados.has(c)) ?? "currentColor";
  }
  const pontos = [], ovais = [], textos = [], extras = [];
  const ponto = (p, c) => { pontos.push(`<circle cx="${p.x.toFixed(2)}" cy="${p.y.toFixed(2)}" r="${R}" fill="${c}"/>`); extras.push(p); };
  for (const l of ligacoes) {
    const p = P[l.a], q = P[l.b], m = media([p, q]), d = menos(q, p), len = Math.hypot(d.x, d.y), u = vezes(d, 1 / len), nrm = v2(-u.y, u.x);
    const k = l.o;
    for (let j = 0; j < k; j++) {
      const c = soma(m, vezes(nrm, (j - (k - 1) / 2) * PASSO * 1.15));
      ponto(soma(c, vezes(u, -PASSO / 2)), cor[l.a]);
      ponto(soma(c, vezes(u, PASSO / 2)), cor[l.b]);
    }
    if (!op.limpa) {
      const graus = (Math.atan2(u.y, u.x) / RAD).toFixed(1), w = PASSO + 2 * R + 6, h = (k - 1) * PASSO * 1.15 + 2 * R + 5;
      ovais.push(`<rect x="${(m.x - w / 2).toFixed(2)}" y="${(m.y - h / 2).toFixed(2)}" width="${w.toFixed(2)}" height="${h.toFixed(2)}" rx="${Math.min(h / 2, 5).toFixed(2)}" transform="rotate(${graus} ${m.x.toFixed(2)} ${m.y.toFixed(2)})"/>`);
    }
  }
  const comps = componentes(mol);
  for (const a of atomos) {
    const { x, y } = P[a.id];
    textos.push(`<text x="${x.toFixed(2)}" y="${y.toFixed(2)}" text-anchor="middle" dominant-baseline="central">${a.el}</text>`);
    const V = ELETRONS[a.el];
    if (V == null) continue;
    const ligadas = viz[a.id].reduce((t, z) => t + z.l.o, 0);
    const livres = V - ligadas - a.carga;
    if (livres <= 0) continue;
    const pares = Math.floor(livres / 2), sozinho = livres % 2;
    const rumos = viz[a.id].map((z) => Math.atan2(P[z.v].y - y, P[z.v].x - x));
    const dirs = direcoesLivres(rumos, pares + sozinho);
    const hw = largura(a.el, FS) / 2, hh = FS * 0.44;
    dirs.forEach((t, j) => {
      const u = v2(Math.cos(t), Math.sin(t)), nrm = v2(-u.y, u.x);
      const dist = Math.min(Math.abs(u.x) > 1e-6 ? hw / Math.abs(u.x) : Infinity, Math.abs(u.y) > 1e-6 ? hh / Math.abs(u.y) : Infinity) + 4.2;
      const c = soma(P[a.id], vezes(u, dist));
      if (j < pares) { ponto(soma(c, vezes(nrm, PASSO / 2)), cor[a.id]); ponto(soma(c, vezes(nrm, -PASSO / 2)), cor[a.id]); }
      else ponto(c, cor[a.id]);
    });
  }
  // cargas: íon (parte com carga) entre colchetes com a carga do lado; molécula neutra: carga formal no átomo
  const marcas = [];
  for (const comp of comps) {
    const q = comp.reduce((t, a) => t + atomos[a].carga, 0);
    const pts = [...comp.map((a) => P[a]), ...extras.filter((p) => comp.some((a) => Math.hypot(p.x - P[a].x, p.y - P[a].y) < B * 0.62))];
    const x0 = Math.min(...pts.map((p) => p.x)) - FS * 0.75, x1 = Math.max(...pts.map((p) => p.x)) + FS * 0.75;
    const y0 = Math.min(...pts.map((p) => p.y)) - FS * 0.7, y1 = Math.max(...pts.map((p) => p.y)) + FS * 0.7;
    if (q) {
      const temPonto = pts.length > comp.length;
      if (temPonto || comp.length > 1) {
        marcas.push(`<path d="M${(x0 + 4).toFixed(2)} ${y0.toFixed(2)}H${x0.toFixed(2)}V${y1.toFixed(2)}H${(x0 + 4).toFixed(2)}M${(x1 - 4).toFixed(2)} ${y0.toFixed(2)}H${x1.toFixed(2)}V${y1.toFixed(2)}H${(x1 - 4).toFixed(2)}"/>`);
        textos.push(`<text x="${(x1 + 2).toFixed(2)}" y="${(y0 + FS * 0.3).toFixed(2)}" font-size="${(FS * 0.7).toFixed(1)}">${textoCarga(q)}</text>`);
        extras.push(v2(x0, y0), v2(x1 + FS * 0.8, y1));
      } else { // cátion sem elétron de valência: Na⁺
        const a = atomos[comp[0]];
        textos.push(`<text x="${(P[a.id].x + largura(a.el, FS) / 2 + 0.5).toFixed(2)}" y="${(P[a.id].y - FS * 0.42).toFixed(2)}" font-size="${(FS * 0.7).toFixed(1)}" dominant-baseline="central">${textoCarga(q)}</text>`);
        extras.push(v2(P[a.id].x + FS * 1.2, P[a.id].y));
      }
    } else for (const a of comp.map((i) => atomos[i]).filter((t) => t.carga)) {
      textos.push(`<text x="${(P[a.id].x + FS * 0.42).toFixed(2)}" y="${(P[a.id].y - FS * 0.95).toFixed(2)}" font-size="${(FS * 0.62).toFixed(1)}" text-anchor="middle">${textoCarga(a.carga)}</text>`);
    }
  }
  const corpo = `<g fill="none" stroke="currentColor" stroke-opacity=".45" stroke-width=".9">${ovais.join("")}</g>`
    + `<g fill="none" stroke="currentColor" stroke-width="1.3">${marcas.join("")}</g>`
    + pontos.join("")
    + `<g fill="currentColor" font-family="${FONTE}" font-size="${FS}">${textos.join("")}</g>`;
  return moldura(P, extras, FS * 0.9, B, op.escala ?? (B / FS) * 0.98, op.titulo, corpo); // letra do tamanho do texto
}

/** SMILES → <svg> (string). op.modo: "bastao" (padrão), "plana", "condensada" ou "lewis". */
export function svgMolecula(smiles, op = {}) {
  const mol = ler(smiles);
  const modo = op.modo || "bastao";
  if (modo === "lewis") return svgLewis(mol, op);
  if (modo === "plana") { // metila presa a anel ou a dupla com cis/trans sai inclinada: escrita H3C, como nos livros
    const { viz, atomos, ligacoes } = mol, emAnel = new Set(acharAneis(mol).flat());
    const est = new Set(ligacoes.filter((l) => l.k === 2 && [l.a, l.b].every((c) => viz[c].some((x) => x.l !== l && x.l.d))).flatMap((l) => [l.a, l.b]));
    const manter = new Set(atomos.filter((a) => a.el === "C" && a.hTotal === 3 && viz[a.id].length === 1 && (emAnel.has(viz[a.id][0].v) || est.has(viz[a.id][0].v))).map((a) => a.id));
    return svgTracos(comHidrogenios(mol, manter), "plana", op);
  }
  if (modo === "condensada") return svgTracos(kekule(mol), "condensada", op);
  return svgTracos(mol, "bastao", op);
}

/** Condensada numa linha: CH3CH2OH, CH3COOH, CH3CH(CH3)CH3, CH2=CHCH3. Cadeia com anel: null. */
export function formulaCondensada(x) {
  const mol = kekule(ler(x));
  if (acharAneis(mol).length) return null;
  const { atomos, viz } = mol;
  const terminal = (v) => viz[v].length === 1 && atomos[v].hTotal === 0;
  const tam = (v, de) => { const vistos = new Set([de, v]), f = [v]; while (f.length) { const u = f.shift(); for (const { v: w } of viz[u]) if (!vistos.has(w)) { vistos.add(w); f.push(w); } } return vistos.size; };
  const anda = (v, de) => {
    const a = atomos[v];
    const filhos = viz[v].filter((x) => x.v !== de);
    // =O, ≡N e os O do nitro entram no grupo: CHO, COOH, CN, NO2
    const dobra = filhos.filter((x) => terminal(x.v) && (x.l.o > 1 || (a.el !== "C" && atomos[x.v].el === "O")));
    const resto = filhos.filter((x) => !dobra.includes(x)).sort((p, q) => tam(q.v, v) - tam(p.v, v));
    const cont = {};
    for (const x of dobra) cont[atomos[x.v].el] = (cont[atomos[x.v].el] || 0) + 1;
    const somaQ = a.carga + dobra.reduce((t, x) => t + atomos[x.v].carga, 0);
    const h = a.hTotal ? "H" + (a.hTotal > 1 ? a.hTotal : "") : "";
    // começo com um H só: HCOOH, HC≡CH, HCN (como nos livros); senão CH3…
    let t = (de < 0 && a.hTotal === 1 && filhos.length ? h + a.el : a.el + h) + Object.entries(cont).map(([e, n]) => e + (n > 1 ? n : "")).join("");
    if (somaQ) t += "^" + textoCarga(somaQ);
    const [principal, ...ramos] = resto;
    for (const r of ramos) t += "(" + (r.l.o === 2 ? "=" : r.l.o === 3 ? "≡" : "") + anda(r.v, v) + ")";
    if (principal) t += (principal.l.o === 2 ? "=" : principal.l.o === 3 ? "≡" : "") + anda(principal.v, v);
    return t;
  };
  const partes = componentes(mol).map((comp) => {
    const carbono = comp.filter((a) => atomos[a].el === "C");
    const pontaC = carbono.filter((a) => viz[a].filter((x) => !terminal(x.v) || x.l.o === 1).length <= 1);
    const ini = pontaC[0] ?? carbono[0] ?? comp.filter((a) => viz[a].length <= 1)[0] ?? comp[0];
    return { q: comp.reduce((t, a) => t + atomos[a].carga, 0), c: carbono.length > 0, t: anda(ini, -1) };
  });
  // parte orgânica primeiro (CH3COO⁻Na⁺); entre as inorgânicas, o cátion antes (NaCl)
  return partes.sort((p, q) => q.c - p.c || q.q - p.q).map((p) => p.t).join("");
}

/** Fórmula molecular como nos livros: orgânica na ordem de Hill (C4H10O); inorgânica do menos para o
 *  mais eletronegativo (H2O, HCl, HCN, CO2, H2SO4, NaCl), com os hidretos de N, P, B, Si e C com o
 *  elemento antes (NH3, PH3, CH4); sal sem carga (NaCl), íon solto com a carga (NH4+). */
export function formulaUsual(x) {
  const mol = ler(x);
  const { atomos, viz } = mol;
  const EN = { Na: 0.93, K: 0.82, Li: 0.98, Ca: 1, Mg: 1.31, Al: 1.61, B: 2.04, Si: 1.9, H: 2.1, P: 2.19, C: 2.55, S: 2.58, Se: 2.55, I: 2.66, Br: 2.96, N: 3.04, Cl: 3.16, O: 3.44, F: 3.98 };
  const organica = atomos.some((a) => a.el === "C" && (a.hTotal || viz[a.id].some((z) => atomos[z.v].el === "C")))
    && !(atomos.length === 2 && atomos.some((a) => a.el === "N")); // HCN fica HCN
  if (organica) return formulaMolecular(mol);
  const comps = componentes(mol).map((comp) => {
    const n = {};
    let q = 0;
    for (const i of comp) { const a = atomos[i]; n[a.el] = (n[a.el] || 0) + 1; if (a.hTotal) n.H = (n.H || 0) + a.hTotal; q += a.carga; }
    const comH = comp.filter((i) => atomos[i].hTotal);
    const hidreto = comH.length && comH.every((i) => ["N", "P", "B", "Si", "C", "As"].includes(atomos[i].el)) && Object.keys(n).length === 2;
    let ordem = Object.keys(n).sort((p, r) => (EN[p] ?? 1.5) - (EN[r] ?? 1.5));
    if (hidreto) ordem = ordem.filter((e) => e !== "H").concat("H");
    if (q < 0 && ordem.join("") === "HO") ordem = ["O", "H"]; // OH⁻
    return { q, t: ordem.map((e) => e + (n[e] > 1 ? n[e] : "")).join("") };
  });
  const total = comps.reduce((t, c) => t + c.q, 0);
  const t = comps.sort((p, r) => r.q - p.q).map((c) => c.t).join("");
  return t + (total ? "^" + textoCarga(total) : ""); // CO3^2−: a carga marcada, para não virar índice
}
const htmlQuimico = (t) => esc(t).replace(/\^([0-9]*[+−-])/g, "<sup>$1</sup>").replace(/([A-Za-z)])(\d+)/g, "$1<sub>$2</sub>");

const MODOS = ["lewis", "plana", "condensada", "linha", "bastao", "molecular", "ligacoes", "todas"];
const BANDEIRAS = ["cores", "kekule", "limpa", "mono", "carbonos"];
const TITULOS = { lewis: "Fórmula eletrônica (Lewis)", plana: "Fórmula estrutural plana", condensada: "Fórmula condensada",
  linha: "Fórmula condensada", bastao: "Fórmula em bastão", molecular: "Fórmula molecular", ligacoes: "Ligações" };
const sem = (s) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** "SMILES|modos|legenda" (o miolo de [[mol:…]]) → <figure> em HTML: um desenho por modo, título
 *  embaixo quando há mais de um, legenda no fim. SMILES com erro aparece escrito, nunca some. */
export function figuraMolecula(texto, padrao = "") {
  const [smiles, ...resto] = String(texto).split("|").map((s) => s.trim());
  let palavras = [], legenda = resto.filter(Boolean).join(" | ");
  const p = sem(resto[0] || padrao).split(/\s+/).filter(Boolean);
  // o 2º campo é de modos quando só tem modos (ou está vazio: "CCO||Etanol"); senão já é a legenda
  if (resto[0] === "" || (p.length && p.every((w) => MODOS.includes(w) || BANDEIRAS.includes(w)))) {
    palavras = p;
    legenda = resto.slice(1).filter(Boolean).join(" | ");
  }
  let modos = palavras.filter((w) => MODOS.includes(w));
  if (!modos.length) modos = ["bastao"];
  if (modos.includes("todas")) modos = ["lewis", "plana", "condensada", "bastao", "molecular"];
  const op = Object.fromEntries(BANDEIRAS.map((b) => [b, palavras.includes(b)]));
  const estilo = "margin:18px auto;text-align:center;max-width:100%";
  try {
    const mol = lerSmiles(smiles);
    const cel = modos.map((m) => {
      let h;
      if (m === "molecular") h = `<span style="font:1.35em ${FONTE}">${htmlQuimico(formulaUsual(mol))}</span>`;
      else if (m === "linha") { const c = formulaCondensada(mol); h = c ? `<span style="font:1.25em ${FONTE}">${htmlQuimico(c)}</span>` : svgMolecula(mol, { ...op, modo: "condensada" }); }
      else if (m === "ligacoes") h = `<span style="font-size:1.05em">${textoLigacoes(contarLigacoes(mol))}</span>`;
      else h = svgMolecula(mol, { ...op, modo: m, titulo: legenda || TITULOS[m] });
      const tit = modos.length > 1 ? `<span style="font-size:.74em;letter-spacing:.02em;opacity:.7">${TITULOS[m]}</span>` : "";
      return `<div style="display:inline-grid;justify-items:center;align-content:end;gap:8px;max-width:100%;overflow-x:auto">${h}${tit}</div>`;
    });
    return `<figure class="molecula" style="${estilo}"><div style="display:flex;flex-wrap:wrap;justify-content:center;align-items:flex-end;gap:16px 36px">${cel.join("")}</div>`
      + (legenda ? `<figcaption style="margin-top:10px;font-size:.92em;opacity:.85">${esc(legenda)}</figcaption>` : "") + "</figure>";
  } catch (e) {
    return `<figure class="molecula tex-erro" style="${estilo}" title="Estrutura com erro de escrita">${esc(e.message)}: ${esc(smiles)}</figure>`;
  }
}
