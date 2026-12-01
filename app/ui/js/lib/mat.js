// MATEMÁTICA BONITA, sem biblioteca e sem internet.
//
// Escrita (subconjunto de LaTeX), igual em questão, comentário e aula:
//   \( ... \)  fórmula dentro da frase        \[ ... \]  fórmula em destaque, na sua linha
//   \frac{a}{b}  a^{2}  x_{1}  \sqrt{x}  \sqrt[3]{x}  \cdot \times \div \pm \le \ge \neq \approx
//   \Rightarrow \to  \text{palavras}  \left( ... \right)  \boxed{...}  \color{ouro}{...}  \cancel{x}
//   \underbrace{a}_{\text{nome}}  \bar{x}  \overline{AB}  \hat{p}  \vec{v}  \dot{x}  \ddot{x}  f'(x)
//   \sum_{k=1}^{n}  \int_{a}^{b}  \iint  \oint  \lim_{x\to 0}  \frac{\partial f}{\partial x}  \nabla  \binom{n}{k}
//   letras gregas (\alpha \Delta \hbar ...)  \mathrm{m/s^{2}}  \mathbf{F}  \mathbb{R}  6{,}02\times10^{23}  30^\circ
//   Ambientes: \begin{aligned} (contas alinhadas no &) · cases · pmatrix bmatrix vmatrix matrix · array{c|cc} com \hline
//   Contas alinhadas também sem ambiente: linhas separadas por \\ e o ponto de alinhamento marcado com & (antes do =).
//   Química (no jeito do mhchem): \ce{2H2 + O2 -> 2H2O}  \ce{SO4^2-}  \ce{N2 + 3H2 <=> 2NH3}  \ce{CaCO3 ->[\Delta] CaO + CO2 ^}
//   \ce{^{14}_{6}C}  \ce{CuSO4.5H2O}  \ce{CH3-CH2-OH}  \ce{Ag+(aq) + Cl-(aq) -> AgCl v};  setas \xrightarrow[em baixo]{em cima}.
//
// Vira MathML, que o WebView2/Edge/Chrome/Firefox desenham nativamente (frações empilhadas,
// expoentes, raízes) com a Cambria Math do Windows. Números no jeito brasileiro (8.820,00 e
// 1,05) ficam inteiros. Fórmula com erro aparece crua, nunca some.
//
// A MESMA função vai embutida no modelo de aula
// (modelos/pasta-do-atleta/.claude/skills/summa-aula/modelo.html): mudou aqui, mude lá.
// Galeria para conferir o desenho: ferramentas/galeria-formulas.html.

const NS = "http://www.w3.org/1998/Math/MathML";

const GREGO = {
  alpha: "α", beta: "β", gamma: "γ", delta: "δ", epsilon: "ε", varepsilon: "ε", zeta: "ζ", eta: "η",
  theta: "θ", vartheta: "ϑ", iota: "ι", kappa: "κ", lambda: "λ", mu: "μ", nu: "ν", xi: "ξ", omicron: "ο", pi: "π",
  varpi: "ϖ", rho: "ρ", varrho: "ϱ", sigma: "σ", varsigma: "ς", tau: "τ", upsilon: "υ", phi: "φ", varphi: "φ",
  chi: "χ", psi: "ψ", omega: "ω",
  Gamma: "Γ", Delta: "Δ", Theta: "Θ", Lambda: "Λ", Xi: "Ξ", Pi: "Π", Sigma: "Σ", Upsilon: "Υ", Phi: "Φ", Psi: "Ψ", Omega: "Ω",
};
// operadores e relações (mo)
const OPS = {
  cdot: "·", times: "×", div: "÷", pm: "±", mp: "∓", ast: "∗", star: "⋆", bullet: "•", circ: "∘", oplus: "⊕",
  otimes: "⊗", odot: "⊙", setminus: "∖", wedge: "∧", vee: "∨", land: "∧", lor: "∨", neg: "¬", lnot: "¬",
  cup: "∪", cap: "∩", le: "≤", leq: "≤", ge: "≥", geq: "≥", leqslant: "⩽", geqslant: "⩾", neq: "≠", ne: "≠",
  approx: "≈", equiv: "≡", sim: "∼", simeq: "≃", cong: "≅", propto: "∝", ll: "≪", gg: "≫", lesssim: "≲", gtrsim: "≳",
  doteq: "≐", in: "∈", notin: "∉", ni: "∋", subset: "⊂", subseteq: "⊆", supset: "⊃", supseteq: "⊇", mid: "∣",
  nmid: "∤", parallel: "∥", perp: "⊥", forall: "∀", exists: "∃", nexists: "∄", therefore: "∴", because: "∵",
  to: "→", rightarrow: "→", leftarrow: "←", gets: "←", leftrightarrow: "↔", longrightarrow: "⟶", longleftarrow: "⟵",
  longleftrightarrow: "⟷", Rightarrow: "⇒", Leftarrow: "⇐", implies: "⇒", impliedby: "⇐", Leftrightarrow: "⇔",
  iff: "⇔", Longrightarrow: "⟹", Longleftarrow: "⟸", Longleftrightarrow: "⟺", mapsto: "↦", longmapsto: "⟼",
  uparrow: "↑", downarrow: "↓", updownarrow: "↕", Uparrow: "⇑", Downarrow: "⇓", nearrow: "↗", searrow: "↘",
  rightleftharpoons: "⇌", leftrightharpoons: "⇋", rightleftarrows: "⇄", rightharpoonup: "⇀", leftharpoondown: "↽",
  hookrightarrow: "↪", degree: "°", percent: "%", "%": "%", "{": "{", "}": "}", "|": "‖", langle: "⟨", rangle: "⟩",
  lvert: "|", rvert: "|", vert: "|", lVert: "‖", rVert: "‖", Vert: "‖", lfloor: "⌊", rfloor: "⌋", lceil: "⌈",
  rceil: "⌉", lbrace: "{", rbrace: "}", backslash: "∖", dagger: "†", ddagger: "‡",
};
// símbolos que são "letra" (mi, de pé): sem espaço de operação em volta
const SIMBOLOS = {
  infty: "∞", partial: "∂", nabla: "∇", hbar: "ℏ", hslash: "ℏ", ell: "ℓ", Re: "ℜ", Im: "ℑ", aleph: "ℵ", wp: "℘",
  imath: "\u{1D6A4}", jmath: "\u{1D6A5}", emptyset: "∅", varnothing: "∅", angle: "∠", measuredangle: "∡",
  triangle: "△", square: "□", Box: "□", ldots: "…", dots: "…", cdots: "⋯", vdots: "⋮", ddots: "⋱", prime: "′",
  top: "⊤", bot: "⊥", AA: "Å", S: "§", checkmark: "✓", $: "$", "#": "#", "&": "&", _: "_",
};
const FUNCS = new Set(["log", "ln", "lg", "exp", "sin", "cos", "tan", "sen", "tg", "cot", "cotg", "sec", "csc", "cossec",
  "cosec", "arcsin", "arccos", "arctan", "arcsen", "arctg", "sinh", "cosh", "tanh", "senh", "tgh", "coth", "arg", "dim",
  "ker", "deg", "hom", "mod"]);
// funções com limites embaixo no destaque (lim, máx): mo com movablelimits
const LIMS = { lim: "lim", liminf: "lim inf", limsup: "lim sup", max: "max", min: "min", sup: "sup", inf: "inf",
  det: "det", gcd: "gcd", Pr: "Pr", mdc: "mdc", mmc: "mmc" };
// operadores grandes: [símbolo, limites embaixo/em cima no destaque]
const GRANDES = { sum: ["∑", 1], prod: ["∏", 1], coprod: ["∐", 1], bigcup: ["⋃", 1], bigcap: ["⋂", 1], bigoplus: ["⨁", 1],
  bigotimes: ["⨂", 1], bigvee: ["⋁", 1], bigwedge: ["⋀", 1], int: ["∫"], iint: ["∬"], iiint: ["∭"], oint: ["∮"], oiint: ["∯"] };
const ESPACOS = { ",": ".1667em", ":": ".2222em", ";": ".2778em", " ": ".25em", "!": "0", quad: "1em", qquad: "2em",
  enspace: ".5em", thinspace: ".1667em", medspace: ".2222em", thickspace: ".2778em", negthinspace: "0" };
// [caractere, estica]: \hat e \widehat esticam com o circunflexo combinante (o ^ comum não estica no Chromium)
const ACENTOS = { hat: ["̂", 1], widehat: ["̂", 1], check: ["ˇ"], tilde: ["~"], widetilde: ["~"], vec: ["→", 1],
  overrightarrow: ["→", 1], overleftarrow: ["←", 1], overleftrightarrow: ["↔", 1], dot: ["˙"], ddot: ["¨"], acute: ["´"],
  grave: ["`"], breve: ["˘"], mathring: ["˚"], arc: ["⏜", 1], overarc: ["⏜", 1], wideparen: ["⏜", 1] };
// grupos com fecho próprio: \{ … \}, \langle … \rangle, \lfloor … \rfloor
const FECHOS = { "{": ["{", "}", "}"], langle: ["⟨", "rangle", "⟩"], lfloor: ["⌊", "rfloor", "⌋"], lceil: ["⌈", "rceil", "⌉"],
  lvert: ["|", "rvert", "|"], lVert: ["‖", "rVert", "‖"] };
const SETAS_X = { xrightarrow: "→", xleftarrow: "←", xleftrightarrow: "↔", xRightarrow: "⇒", xLeftarrow: "⇐",
  xLeftrightarrow: "⇔", xmapsto: "↦", xrightleftarrows: "⇄", xrightleftharpoons: "⇌", xleftrightharpoons: "⇌" };
const BIG = { big: "1.2em", Big: "1.8em", bigg: "2.4em", Bigg: "3em" };
for (const [n, v] of Object.entries(BIG)) for (const s of ["l", "r", "m"]) BIG[n + s] = v;
const NEGA = { "=": "≠", in: "∈", subset: "⊄", subseteq: "⊈", supset: "⊅", "<": "≮", ">": "≯", le: "≰", ge: "≱",
  mid: "∤", equiv: "≢", sim: "≁", approx: "≉", cong: "≇", parallel: "∦", exists: "∄", ni: "∌" };
NEGA.in = "∉";
const ESTILOS = { displaystyle: { displaystyle: "true", scriptlevel: "0" }, textstyle: { displaystyle: "false", scriptlevel: "0" },
  scriptstyle: { displaystyle: "false", scriptlevel: "1" }, scriptscriptstyle: { displaystyle: "false", scriptlevel: "2" } };
// espaçamento fixo (o do navegador não serve): barra de unidade e "%" grudados, ":" de proporção com folga
const ESP = { "/": ["0", "0"], ":": [".2778em", ".2778em"], "°": ["0", "0"], "%": ["0", "0"], "!": ["0", "0"], ".": ["0", "0"],
  "′": ["0", "0"], "″": ["0", "0"], "‴": ["0", "0"], "⁗": ["0", "0"], ";": ["0", ".2778em"], "|": ["0", "0"],
  "⋅": [".1em", ".1em"] }; // ⋅ do \pu: kJ⋅mol⁻¹ junto, como nas tabelas
const CERCAS = "()[]{}|‖⟨⟩⌊⌋⌈⌉";
const NAO_ESTICA = CERCAS + "↑↓↕⇑⇓"; // a seta de gás (↑) esticava até a altura da linha da Cambria Math
const FECHA = new Set([")", "]", "}", "!", "′", "″", "‴", "⁗", "°", "%", "⟩", "|", "‖", "⌋", "⌉", "↑", "↓"]);
// \bar e \overline: traço pintado em cima do conteúdo, não o caractere ‾. Na Cambria Math o ‾
// sai com 0,8 px, encostado na letra (some na tela) e não estica sobre várias letras (em x₁+x₂
// caía no "+" e virava ∓). O traço cobre a base inteira, com a espessura do traço da fração;
// é fundo e não borda porque o Chromium arredonda a borda para baixo (sairia com a metade).
// Como no \overline do TeX: folga de um traço acima (não cola na raiz de \sqrt{\bar{x}}), o
// traço e um respiro até a letra.
const TRACO = "max(1px,.066em)";
const IMPRIME = "-webkit-print-color-adjust:exact;print-color-adjust:exact";
const BARRA = `background:linear-gradient(currentColor,currentColor) 0 ${TRACO}/100% ${TRACO} no-repeat;padding-top:calc(2*${TRACO} + .1em);${IMPRIME}`;
const SUBLINHA = `background:linear-gradient(currentColor,currentColor) 0 100%/100% ${TRACO} no-repeat;padding-bottom:calc(2*${TRACO} + .05em);${IMPRIME}`;
// \cancel: risco em diagonal pintado (o MathML do Chromium não tem menclose)
const risco = (dir) => `linear-gradient(to ${dir},transparent calc(50% - .035em),currentColor calc(50% - .035em) calc(50% + .035em),transparent calc(50% + .035em))`;
const RISCO = { cancel: risco("bottom right"), bcancel: risco("top right"), xcancel: risco("bottom right") + "," + risco("top right") };
// Seta de equilíbrio ⇌ desenhada: a da Cambria Math não estica embaixo de "calor"/"catalisador".
// Um SVG só (máscara na cor do texto), do tamanho da célula (.62em de altura): as duas linhas vão de
// ponta a ponta e as farpas ficam em sub-SVGs presos às pontas, na escala da altura (1 unidade =
// .01em), então linha e farpa se encontram no mesmo ponto em qualquer tamanho de letra. (Linhas por
// gradiente e farpas em camada separada desencontravam 1 px na letra pequena: a seta saía torta.)
const MASCARA_EQ = `url("data:image/svg+xml,${encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' width='100%' height='100%'>"
  + "<rect x='0' y='26.9%' width='100%' height='10.65%'/><rect x='0' y='62.4%' width='100%' height='10.65%'/>"
  + "<svg width='100%' height='100%' viewBox='0 0 62 62' preserveAspectRatio='xMaxYMid meet' overflow='visible'><path d='M62 20L37 5.5' stroke='#000' stroke-width='6.6' stroke-linecap='round' fill='none'/></svg>"
  + "<svg width='100%' height='100%' viewBox='0 0 62 62' preserveAspectRatio='xMinYMid meet' overflow='visible'><path d='M0 42L25 56.5' stroke='#000' stroke-width='6.6' stroke-linecap='round' fill='none'/></svg>"
  + "</svg>")}") 0 0/100% 100% no-repeat`;
const LINHA_TAB = "max(1px,.05em) solid";
const CORES = new Set(["ouro", "certo", "errado", "info", "roxo", "aviso", "mudo"]);
const TEXTO = new Set(["text", "textrm", "textbf", "textit", "mbox", "textup", "textnormal"]);
const CRUS = new Set([...TEXTO, "ce", "pu"]);
// letras de \mathbf, \boldsymbol, \mathbb, \mathcal: os caracteres matemáticos do Unicode (a Cambria Math tem todos)
const ALFA = { bf: [0x1D400, 0x1D41A, 0x1D7CE, 0x1D6A8, 0x1D6C2], bi: [0x1D468, 0x1D482, 0x1D7CE, 0x1D71C, 0x1D736],
  bb: [0x1D538, 0x1D552, 0x1D7D8], cal: [0x1D49C, 0x1D4B6], sf: [0x1D5A0, 0x1D5BA, 0x1D7E2] };
const BURACOS = { bb: { C: "ℂ", H: "ℍ", N: "ℕ", P: "ℙ", Q: "ℚ", R: "ℝ", Z: "ℤ" },
  cal: { B: "ℬ", E: "ℰ", F: "ℱ", H: "ℋ", I: "ℐ", L: "ℒ", M: "ℳ", R: "ℛ", e: "ℯ", g: "ℊ", o: "ℴ" } };
const VARIANTES = { mathrm: "rm", mathup: "rm", textup: "rm", mathbf: "bf", boldsymbol: "bi", bm: "bi", mathbb: "bb",
  mathcal: "cal", mathscr: "cal", mathsf: "sf", mathit: "it", mathtt: "rm" };

function no(tag, filhos = [], attrs = {}) {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) if (v != null) e.setAttribute(k, v);
  for (const f of [].concat(filhos)) if (f != null) e.append(f);
  return e;
}
const linha = (nos) => (nos.length === 1 ? nos[0] : no("mrow", nos));
const espaco = (w) => no("mspace", [], { width: w });
/** Operador com espaço próprio (as cercas não esticam: esticadas, a Cambria Math as alarga e
 *  f(x) vira "f ( x )"; quem precisa crescer usa \left … \right). */
function op(c, l, r) {
  const a = {};
  if (c.length === 1 && NAO_ESTICA.includes(c)) a.stretchy = "false";
  if (l != null) { a.lspace = l; a.rspace = r ?? l; } else if (ESP[c]) { a.lspace = ESP[c][0]; a.rspace = ESP[c][1]; }
  return no("mo", c, a);
}
function alfa(c, v) {
  const t = ALFA[v];
  if (!t) return null;
  if (BURACOS[v]?.[c]) return BURACOS[v][c];
  const p = c.codePointAt(0);
  const de = (ini, base) => (ini ? String.fromCodePoint(ini + p - base) : null);
  if (c >= "A" && c <= "Z") return de(t[0], 65);
  if (c >= "a" && c <= "z") return de(t[1], 97);
  if (c >= "0" && c <= "9") return de(t[2], 48);
  if (p >= 0x391 && p <= 0x3A9) return de(t[3], 0x391);
  if (p >= 0x3B1 && p <= 0x3C9) return de(t[4], 0x3B1);
  return null;
}

function tokens(s) {
  s = s.replace(/(\d)\{([.,])\}(?=\d)/g, "$1$2"); // 6{,}02 → 6,02 (vírgula decimal escrita do jeito do LaTeX)
  const t = [];
  let i = 0;
  while (i < s.length) {
    const c = s[i];
    if (/\s/.test(c)) { i++; continue; }
    if (c === "\\") {
      const m = /^[A-Za-z]+/.exec(s.slice(i + 1));
      if (!m) { t.push({ t: "cmd", v: s[i + 1] ?? "" }); i += 2; continue; }
      const nome = m[0];
      i += 1 + nome.length;
      if (CRUS.has(nome)) { // \text{...} e \ce{...}: lidos crus, com os espaços
        let j = i;
        while (s[j] === " ") j++;
        if (s[j] === "{") {
          let p = 1, f = j + 1;
          while (f < s.length && p) { if (s[f] === "\\") { f += 2; continue; } if (s[f] === "{") p++; else if (s[f] === "}") p--; f++; }
          t.push({ t: TEXTO.has(nome) ? "texto" : nome, v: s.slice(j + 1, f - 1), estilo: nome });
          i = f;
          continue;
        }
      }
      t.push({ t: "cmd", v: nome });
      continue;
    }
    const n = /^\d+(?:[.,]\d+)*/.exec(s.slice(i));
    if (n) { t.push({ t: "num", v: n[0] }); i += n[0].length; continue; }
    if ("{}^_".includes(c)) { t.push({ t: c }); i++; continue; }
    const cp = s.codePointAt(i), ch = String.fromCodePoint(cp);
    if (/\p{L}/u.test(ch)) { t.push({ t: "id", v: ch }); i += ch.length; continue; }
    t.push({ t: "op", v: ch });
    i += ch.length;
  }
  return t;
}

const tag = (e) => e?.tagName;
const COM_INDICE = /^m(sub|sup|subsup|under|over|underover)$/;
/** Classe do átomo para o espaçamento do TeX: "op" (sen, log, lim), "grupo" (… entre cercas),
 *  "mo" (operador), "espaco" ou "ord" (letra, número, fração…). */
function classe(e) {
  if (!e || e.nodeType !== 1) return "espaco";
  if (e.hasAttribute("data-func")) return "op";
  const t = tag(e);
  if (COM_INDICE.test(t)) { const c = classe(e.firstElementChild); return c === "op" || c === "mo" ? c : "ord"; }
  if (t === "mo") return "mo";
  if (t === "mspace") return "espaco";
  if (t === "mrow") {
    const f = e.firstElementChild;
    if (!f) return "espaco";
    if (!e.hasAttribute("style") && tag(f) === "mo" && f.getAttribute("stretchy") === "false" && CERCAS.includes(f.textContent)) return "grupo";
  }
  return "ord";
}

/** Acabamento de uma lista de átomos, na ordem: letras de \mathrm grudadas numa palavra (kJ, NaCl),
 *  índices antes da letra (isótopo ¹⁴₆C), sinal unário sem folga (= −3) e o espaço fino do nome de
 *  função (sen x, 2 log x; colado em "(": sen(x)). */
function acabamento(nos) {
  const a = [];
  for (const n of nos) {
    const p = a[a.length - 1];
    if (n._rm && p?._rm && tag(n) === "mi" && tag(p) === "mi") { p.textContent += n.textContent; continue; }
    a.push(n);
  }
  for (let i = 0; i < a.length - 1; i++) {
    const n = a[i];
    if (!/^msub|^msup/.test(tag(n)) || tag(n.firstElementChild) !== "mrow" || n.firstElementChild.childNodes.length) continue;
    const pares = (e) => { const [, x, y] = e.children; return tag(e) === "msub" ? [x, no("none")] : tag(e) === "msup" ? [no("none"), x] : [x, y]; };
    let b = a[i + 1], pos = [];
    if (classe(b) !== "ord") continue;
    const pre = pares(n);
    if (/^m(sub|sup|subsup)$/.test(tag(b))) { pos = pares(b); b = b.firstElementChild; }
    a.splice(i, 2, no("mmultiscripts", [b, ...pos, no("mprescripts"), ...pre]));
  }
  for (let i = 0; i < a.length; i++) {
    const n = a[i];
    if (tag(n) !== "mo" || n.textContent.length !== 1 || !"+−±∓".includes(n.textContent) || n.hasAttribute("lspace")) continue;
    let j = i - 1;
    while (j >= 0 && tag(a[j]) === "mspace") j--;
    const p = a[j], nucleo = tag(p) === "mo" ? p : classe(p) === "mo" ? p.firstElementChild : null; // nucleo: o operador antes (=, +, seta)
    if (!p || (nucleo && !FECHA.has(nucleo.textContent))) { n.setAttribute("lspace", "0"); n.setAttribute("rspace", "0"); }
  }
  const out = [];
  for (let i = 0; i < a.length; i++) {
    const n = a[i];
    if (classe(n) === "op") {
      if (["ord", "grupo"].includes(classe(out[out.length - 1])) && out.length) out.push(espaco(".1667em"));
      out.push(n);
      if (["ord", "op"].includes(classe(a[i + 1])) && a[i + 1]) out.push(espaco(".1667em"));
    } else out.push(n);
  }
  return out;
}

/** Índices em estilo de índice: sem a folga de operação (x_{i+1}, lim_{x→0}), como no TeX. */
function apertar(e) {
  for (const o of tag(e) === "mo" ? [e] : e.querySelectorAll("mo")) {
    if (o.hasAttribute("lspace") || o.hasAttribute("largeop")) continue;
    o.setAttribute("lspace", "0");
    o.setAttribute("rspace", "0");
  }
  return e;
}

const vazio = (e) => !e || (tag(e) === "mrow" && !e.childNodes.length);
function alto(n) {
  return n.nodeType === 1 && (n.matches("mfrac,mtable,mo[largeop]") || !!n.querySelector("mfrac,mtable,mo[largeop]"));
}

/** Seta com o que vai em cima e embaixo (\xrightarrow[embaixo]{em cima}, setas do \ce). */
function setaX(seta, cima, baixo) {
  const rot = (e) => no("mrow", [espaco(".4em"), no("mstyle", [e], { scriptlevel: "1" }), espaco(".4em")]);
  if (seta === "⇌") return equilibrio(cima, baixo);
  const estica = seta !== "⇄";
  const sob = vazio(baixo) ? (estica ? espaco("1.8em") : null) : rot(baixo);
  const sobre = vazio(cima) ? null : rot(cima);
  const o = no("mo", seta, estica ? { stretchy: "true" } : {});
  if (!sob && !sobre) return o;
  return sobre ? no(sob ? "munderover" : "mover", [o, sob, sobre]) : no("munder", [o, sob]);
}
/** ⇌ desenhada: tabela de uma coluna (rótulo em cima, seta, rótulo embaixo); a largura é a do maior
 *  rótulo e a seta, pintada na célula do meio, cobre tudo. O rótulo de cada lado leva um fantasma
 *  do outro, para a seta cair no eixo da fórmula (onde ficam o "+" e o "="). */
function equilibrio(cima, baixo) {
  const fantasma = (e) => (vazio(e) ? null : no("mpadded", [no("mphantom", [e.cloneNode(true)])], { width: "0" }));
  const rot = (e, outro, pad) => no("mtd", [no("mstyle", [vazio(e) ? null : e, fantasma(outro)], { scriptlevel: "1" })], { style: "padding:" + pad });
  const seta = no("mtd", [no("mspace", [], { width: "1.8em", height: ".31em", depth: ".31em" })],
    { style: `padding:0;background:currentColor;-webkit-mask:${MASCARA_EQ};mask:${MASCARA_EQ};${IMPRIME}` });
  const tab = no("mtable", [no("mtr", rot(cima, baixo, "0 .4em .1em")), no("mtr", seta), no("mtr", rot(baixo, cima, ".1em .4em 0"))], { class: "seta-eq" });
  return no("mrow", [espaco(".2778em"), tab, espaco(".2778em")]);
}

/** Célula de conta alinhada: colunas pares encostam no & pela direita, ímpares pela esquerda
 *  (como o aligned do LaTeX). O Chromium/WebView2 ignora text-align:right e columnalign dentro da
 *  tabela de MathML: a célula em rtl empurra o conteúdo para a direita e o mrow ltr de dentro
 *  devolve a ordem normal. O columnalign fica para os navegadores que o leem (Firefox). */
const celulaConta = (n, j) => j % 2
  ? no("mtd", [n], { class: "esq", columnalign: "left", displaystyle: "true" })
  : no("mtd", [no("mrow", [n], { dir: "ltr" })], { class: "dir", columnalign: "right", dir: "rtl", displaystyle: "true" });
/** Célula alinhada à esquerda, à direita ou centrada (cases, array). text-align:left funciona;
 *  à direita só com o truque do rtl (acima). */
function celulaAl(n, al, estilo = "") {
  if (al === "r") return no("mtd", [no("mrow", [n], { dir: "ltr" })], { dir: "rtl", columnalign: "right", style: "text-align:right;" + estilo });
  return no("mtd", [n], { columnalign: al === "l" ? "left" : null, style: (al === "l" ? "text-align:left;" : "") + estilo || null });
}

const CONTAS = new Set(["aligned", "align", "align*", "split", "eqnarray", "eqnarray*", "alignat", "alignat*", "alignedat", "flalign", "flalign*"]);
const DELIMS = { pmatrix: ["(", ")"], bmatrix: ["[", "]"], Bmatrix: ["{", "}"], vmatrix: ["|", "|"], Vmatrix: ["‖", "‖"],
  cases: ["{", null], dcases: ["{", null], rcases: [null, "}"] };
function montarAmbiente(nome, spec, linhas) {
  if (CONTAS.has(nome)) return no("mtable", linhas.map((l) => no("mtr", l.celulas.map(celulaConta))), { class: "contas" });
  if (/^(gathered|gather\*?|multline\*?)$/.test(nome)) return no("mtable", linhas.map((l) => no("mtr", no("mtd", l.celulas, { displaystyle: "true" }))));
  if (/^(equation\*?|displaymath)$/.test(nome)) return linha(linhas.flatMap((l) => l.celulas));
  const [abre, fecha] = DELIMS[nome] || [null, null];
  let tab;
  if (/cases$/.test(nome)) {
    const ds = nome === "dcases" ? "true" : null;
    tab = no("mtable", linhas.map((l) => no("mtr", l.celulas.map((c, j) => {
      const td = celulaAl(c, "l", j ? "padding-left:.6em" : "padding-left:.15em"); // 1em entre as colunas, como no TeX
      if (ds) td.setAttribute("displaystyle", ds);
      return td;
    }))));
  } else {
    const cols = [];
    let antes = false; // traço antes da 1ª coluna
    for (const ch of spec.replace(/[@p!]\{[^}]*\}/g, "")) {
      if (ch === "|") { if (cols.length) cols[cols.length - 1].traco = true; else antes = true; }
      else if ("lcr".includes(ch)) cols.push({ al: ch, traco: false });
    }
    tab = no("mtable", linhas.map((l, i) => no("mtr", l.celulas.map((c, j) => {
      const col = cols[j] || { al: "c" };
      let st = "";
      if (col.traco) st += `border-right:${LINHA_TAB};`;
      if (j === 0 && antes) st += `border-left:${LINHA_TAB};`;
      if (l.traco) st += `border-top:${LINHA_TAB};`;
      if (l.tracoAbaixo) st += `border-bottom:${LINHA_TAB};`;
      return celulaAl(c, col.al, st);
    }))));
    if (nome === "smallmatrix") tab = no("mstyle", [tab], { scriptlevel: "1" });
  }
  const cerca = (c) => (c ? no("mo", c, { stretchy: "true", fence: "true" }) : null);
  return abre || fecha ? no("mrow", [cerca(abre), tab, cerca(fecha)]) : tab;
}

function analisar(toks) {
  let k = 0;
  let variante = null; // letras de \mathrm (rm), \mathbf (bf), \boldsymbol (bi), \mathbb (bb), \mathcal (cal)
  const ehFimCelula = (t) => t && ((t.t === "op" && t.v === "&") || (t.t === "cmd" && (t.v === "\\" || t.v === "end")));
  const lista = (para) => {
    const nos = [];
    while (k < toks.length) {
      const t = toks[k];
      if (t.t === "}") { k++; if (para === "}") break; continue; }
      if (para === "right" && t.t === "cmd" && t.v === "right") break;
      if (para === "celula" && ehFimCelula(t)) break;
      if (t.t === "cmd" && ESTILOS[t.v]) { k++; nos.push(no("mstyle", lista(para), ESTILOS[t.v])); break; } // \displaystyle vale até o fim do grupo
      const a = atomo();
      if (a) nos.push(a);
    }
    return acabamento(nos);
  };
  const cru = () => { // conteúdo de {…} como texto simples (nomes de cor, de ambiente)
    if (toks[k]?.t !== "{") return "";
    k++;
    let s = "";
    while (k < toks.length && toks[k].t !== "}") s += toks[k++].v ?? "";
    k++;
    return s;
  };
  const argumento = () => {
    const t = toks[k];
    if (!t) return no("mrow");
    if (t.t === "{") { k++; return linha(lista("}")); }
    return base() || no("mrow");
  };
  const indice = () => apertar(argumento());
  const comVariante = (v, f) => { const antes = variante; variante = v; try { return f(); } finally { variante = antes; } };
  const opcional = () => { // [ … ] logo depois do comando (\sqrt[3], \xrightarrow[embaixo])
    if (toks[k]?.t !== "op" || toks[k].v !== "[") return null;
    k++;
    const nos = [];
    while (k < toks.length && !(toks[k].t === "op" && toks[k].v === "]")) { const a = atomo(); if (a) nos.push(a); }
    k++;
    return linha(acabamento(nos));
  };
  // índices antes da letra (^{14}_{6}C): base vazia, juntada à letra seguinte no acabamento
  const atomo = () => {
    if (toks[k].t === "^" || toks[k].t === "_") return scripts(no("mrow"));
    const b = base();
    return b ? scripts(b) : null;
  };
  const scripts = (b) => {
    // "\to ^{234}_{90}Th", "+ ^{4}_{2}\alpha": índice logo depois de uma relação ou de um "+" é do
    // isótopo seguinte, não do operador (no TeX puro iria para a seta; ninguém quer isso)
    if (tag(b) === "mo" && !b.hasAttribute("largeop") && !b.hasAttribute("data-limites") && !FECHA.has(b.textContent)
      && (toks[k]?.t === "^" || toks[k]?.t === "_")) return b;
    let sub = null, sup = null, linhas = 0, lim = b.getAttribute("data-limites") === "1";
    while (k < toks.length) {
      const t = toks[k];
      if (t.t === "cmd" && (t.v === "limits" || t.v === "nolimits")) { k++; lim = t.v === "limits"; }
      else if (t.t === "_" && !sub) { k++; sub = indice(); }
      else if (t.t === "^" && !sup) { k++; sup = indice(); }
      else if (t.t === "op" && t.v === "'" && !sup) { k++; linhas++; }
      else break;
    }
    let grau = null;
    if (tag(sup) === "mo" && /^[∘°]$/.test(sup.textContent)) { grau = op("°"); sup = null; } // 30^\circ → 30°
    if (tag(sup) === "mo" && sup.textContent === "′" && !linhas) { linhas = 1; sup = null; }
    if (tag(sup) === "mi" && sup.textContent === "′") { linhas++; sup = null; }
    let r = b;
    if (sub || sup) {
      const nome = lim ? (sub && sup ? "munderover" : sub ? "munder" : "mover") : (sub && sup ? "msubsup" : sub ? "msub" : "msup");
      r = no(nome, [b, sub, sup]);
    }
    // f'(x): a linha da Cambria Math já é alta; em expoente sobe demais e fica pequena
    if (linhas || grau) r = no("mrow", [r, linhas ? op("′″‴⁗"[Math.min(linhas, 4) - 1]) : null, grau]);
    return r;
  };
  const letra = (c) => {
    if (variante === "rm") { const e = no("mi", c, { mathvariant: "normal" }); e._rm = true; return e; }
    if (variante && variante !== "it") { const u = alfa(c, variante); if (u) return no("mi", u); }
    return no("mi", c, variante === "bf" || variante === "bi" ? { class: "negrito" } : {});
  };
  const grupo = (abre, ehFecho, fecha) => { // (…) vira um grupo: o expoente de (1+i)^n abraça o parêntese inteiro
    const nos = [op(abre)];
    while (k < toks.length) {
      const u = toks[k];
      if (ehFecho(u)) { k++; nos.push(op(fecha)); break; }
      if (u.t === "}" || (u.t === "cmd" && u.v === "right") || ehFimCelula(u)) break;
      const a = atomo();
      if (a) nos.push(a);
    }
    return no("mrow", acabamento(nos));
  };
  const barras = (c, ehFecho) => { // |x| e \|v\|: par de barras; sem par (P(A|B)) fica a barra solta
    const ini = k, nos = [op(c)];
    while (k < toks.length) {
      const u = toks[k];
      if (ehFecho(u)) { k++; nos.push(op(c)); return no("mrow", acabamento(nos)); }
      if (u.t === "}" || (u.t === "op" && (u.v === ")" || u.v === "]")) || (u.t === "cmd" && u.v === "right") || ehFimCelula(u)) break;
      const a = atomo();
      if (a) nos.push(a);
    }
    k = ini;
    return op(c);
  };
  const base = () => {
    const t = toks[k++];
    if (!t) return null;
    switch (t.t) {
      case "num": return no("mn", variante && variante !== "rm" && variante !== "it" ? [...t.v].map((d) => alfa(d, variante) || d).join("") : t.v);
      case "id": return letra(t.v);
      case "texto": return no("mtext", t.v.replace(/\\([$%&_{}#])/g, "$1").replace(/^ | $/g, " "), t.estilo === "textbf" ? { class: "negrito" } : {});
      case "ce": return linha(analisar(tokens(quimica(t.v))));
      case "pu": return linha(analisar(tokens(unidades(t.v))));
      case "{": return linha(lista("}"));
      case "op": {
        const v = t.v;
        if (v === "(") return grupo("(", (u) => u.t === "op" && u.v === ")", ")");
        if (v === "[") return grupo("[", (u) => u.t === "op" && u.v === "]", "]");
        if (v === "|") return barras("|", (u) => u.t === "op" && u.v === "|");
        if (v === "'") return op("′");
        if (v === "~") return espaco(".25em");
        return op({ "-": "−", "*": "·" }[v] || v);
      }
      case "cmd": return comando(t.v);
      default: return null; // } solto
    }
  };
  const delim = () => {
    const t = toks[k++];
    if (!t) return null;
    const c = t.t === "cmd" ? (OPS[t.v] ?? "") : t.v;
    if (!c || c === ".") return null;
    return no("mo", c, { stretchy: "true", fence: "true" });
  };
  const comando = (v) => {
    if (v in GREGO) {
      const c = GREGO[v];
      if (variante && variante !== "rm" && variante !== "it") { const u = alfa(c, variante); if (u) return no("mi", u); }
      return no("mi", c, /[A-Z]/.test(v[0]) || variante === "rm" ? { mathvariant: "normal" } : {});
    }
    if (v in ESPACOS) return espaco(ESPACOS[v]);
    if (v in SIMBOLOS) return no("mi", SIMBOLOS[v], { mathvariant: "normal" });
    if (v in FECHOS) { const [a, f, c] = FECHOS[v]; return grupo(a, (u) => u.t === "cmd" && u.v === f, c); }
    if (v === "|" || v === "Vert") return barras("‖", (u) => u.t === "cmd" && u.v === v);
    if (v === "vert") return barras("|", (u) => u.t === "cmd" && u.v === "vert");
    if (v in OPS) return op(OPS[v]);
    if (FUNCS.has(v)) return no("mi", v, { "data-func": "1" });
    if (v in LIMS) return no("mo", LIMS[v], { movablelimits: "true", "data-limites": "1", "data-func": "1", lspace: "0", rspace: "0" });
    if (v in GRANDES) { const [c, lim] = GRANDES[v]; return no("mo", c, lim ? { largeop: "true", movablelimits: "true", "data-limites": "1" } : { largeop: "true" }); }
    if (v in SETAS_X) { const baixo = opcional(), cima = argumento(); return setaX(SETAS_X[v], cima, baixo); }
    if (v in VARIANTES) return comVariante(VARIANTES[v], argumento);
    if (v in BIG) { const d = delim(); if (d) for (const a of ["minsize", "maxsize"]) d.setAttribute(a, BIG[v]); return d; }
    if (v in ACENTOS) {
      const [c, estica] = ACENTOS[v];
      return no("mover", [argumento(), no("mo", c, estica ? { stretchy: "true" } : { stretchy: "false" })], { accent: "true" });
    }
    if (v in RISCO) return no("mrow", [argumento()], { style: `background:${RISCO[v]};padding:0 .08em;${IMPRIME}` });
    switch (v) {
      case "frac": case "dfrac": case "tfrac": case "cfrac": {
        const a = argumento(), b = argumento();
        return no("mfrac", [a, b], v === "tfrac" ? { displaystyle: "false" } : v === "frac" ? {} : { displaystyle: "true" });
      }
      case "binom": case "dbinom": case "tbinom": {
        const a = argumento(), b = argumento();
        const f = no("mfrac", [a, b], { linethickness: "0", displaystyle: v === "dbinom" ? "true" : v === "tbinom" ? "false" : null });
        return no("mrow", [no("mo", "(", { stretchy: "true" }), f, no("mo", ")", { stretchy: "true" })]);
      }
      case "sqrt": {
        const ind = opcional();
        const r = argumento();
        return ind ? no("mroot", [r, ind]) : no("msqrt", [r]);
      }
      case "left": {
        const abre = delim(), dentro = lista("right");
        k++; // \right
        const fecha = delim();
        if (!dentro.some(alto)) for (const d of [abre, fecha, ...dentro.filter((n) => n.hasAttribute?.("data-meio"))]) d?.setAttribute("stretchy", "false");
        return no("mrow", [abre, ...dentro, fecha]);
      }
      case "middle": { const d = delim(); d?.setAttribute("data-meio", "1"); return d; }
      case "underbrace": return no("munder", [argumento(), no("mo", "⏟", { stretchy: "true" })], { "data-limites": "1" });
      case "overbrace": return no("mover", [argumento(), no("mo", "⏞", { stretchy: "true" })], { "data-limites": "1" });
      case "boxed": case "fbox": return no("mrow", [argumento()], { class: "caixa" });
      case "overline": case "bar": return no("mrow", [argumento()], { class: "sobrelinha", style: BARRA }); // não "barra": é a barra de progresso das telas
      case "underline": return no("mrow", [argumento()], { style: SUBLINHA });
      case "overset": case "stackrel": { const a = indice(), b = argumento(); return no("mover", [b, a]); }
      case "underset": { const a = indice(), b = argumento(); return no("munder", [b, a]); }
      case "phantom": return no("mphantom", [argumento()]);
      case "hphantom": return no("mpadded", [no("mphantom", [argumento()])], { height: "0", depth: "0" });
      case "vphantom": return no("mpadded", [no("mphantom", [argumento()])], { width: "0" });
      case "color": case "textcolor": {
        const cor = cru().trim();
        const css = CORES.has(cor) ? `var(--${cor})` : /^#?[A-Za-z0-9]+$/.test(cor) ? cor : "inherit";
        return no("mrow", [argumento()], { style: "color:" + css });
      }
      case "operatorname": {
        const estrela = toks[k]?.t === "op" && toks[k].v === "*";
        if (estrela) k++;
        const n = linha([comVariante("rm", argumento)]);
        n.setAttribute("data-func", "1");
        if (estrela) n.setAttribute("data-limites", "1");
        return n;
      }
      case "not": {
        const t = toks[k];
        const c = t && (t.t === "op" ? t.v : t.t === "cmd" ? t.v : null);
        if (c != null && NEGA[c]) { k++; return op(NEGA[c]); }
        return op("̸");
      }
      case "bmod": return op("mod", ".2222em", ".2222em");
      case "pmod": { const a = argumento(); return no("mrow", [espaco(".8em"), op("("), no("mi", "mod"), espaco(".3333em"), a, op(")")]); }
      case "colon": return op(":", "0", ".1667em");
      case "hspace": { const w = cru().trim(); return espaco(/^[\d.]+(em|ex|pt|px|mm)$/.test(w) ? w : ".25em"); }
      case "cebond": return op({ 1: "−", 2: "=", 3: "≡" }[cru()] || "−", ".07em", ".07em"); // ligação no \ce (CH3-CH3, CH2=CH2, HC#CH)
      case "begin": return ambiente();
      case "end": cru(); return null;
      case "right": case "\\": case "hline": case "hdashline": case "nonumber": case "notag": return null;
    }
    return no("mtext", "\\" + v, { class: "tex-erro" }); // comando desconhecido: aparece, não some
  };
  const ambiente = () => {
    const nome = cru().trim();
    const spec = /^(array|subarray)$/.test(nome) ? cru() : /^(alignat|alignedat)/.test(nome) ? (cru(), "") : "";
    const linhas = [];
    for (let acabou = false; !acabou;) {
      let traco = false;
      while (toks[k]?.t === "cmd" && (toks[k].v === "hline" || toks[k].v === "hdashline")) { traco = true; k++; }
      const celulas = [];
      for (;;) {
        celulas.push(linha(lista("celula")));
        const t = toks[k];
        if (t?.t === "op" && t.v === "&") { k++; continue; }
        if (t?.t === "cmd" && t.v === "\\") { k++; if (toks[k]?.t === "op" && toks[k].v === "[") opcional(); break; }
        if (t?.t === "cmd" && t.v === "end") { k++; cru(); }
        acabou = true;
        break;
      }
      linhas.push({ celulas, traco });
    }
    const ult = linhas[linhas.length - 1];
    if (linhas.length > 1 && ult.celulas.length === 1 && vazio(ult.celulas[0])) { // \\ antes do \end
      linhas.pop();
      if (ult.traco) linhas[linhas.length - 1].tracoAbaixo = true;
    }
    return montarAmbiente(nome, spec, linhas);
  };
  return lista();
}

/** \ce{…}, no jeito do mhchem: fórmula ou equação química → LaTeX que o analisar desenha.
 *  2H2O (coeficiente e índice) · SO4^2- e Fe^{3+} (carga com ^; no fim sem ^ só o sinal: NH4+, Cl-, e-)
 *  (aq) (s) (l) (g) · -> <- <-> <=> com [em cima][embaixo] · v (precipitado) ^ (gás) · ^{14}_{6}C
 *  CuSO4.5H2O · ligações CH3-CH3 CH2=CH2 HC#CH · $…$ é matemática · \Delta, \alpha passam direto. */
function quimica(fonte) {
  const mats = [];
  const s0 = String(fonte).replace(/\$([^$]*)\$/g, (_, m) => `\u0001${mats.push(m) - 1}\u0001`);
  const devolver = (x) => x.replace(/\u0001(\d+)\u0001/g, (_, i) => `{${mats[i]}}`);
  const SETAS = { "->": "xrightarrow", "<-": "xleftarrow", "<->": "xleftrightarrow", "<-->": "xrightleftarrows",
    "<=>": "xrightleftharpoons", "<=>>": "xrightleftharpoons", "<<=>": "xrightleftharpoons" };
  const equacao = (s) => {
    const pecas = [];
    let ult = 0;
    for (const m of s.matchAll(/(<=>>|<<=>|<-->|<=>|<->|->|<-)(?:\[([^\]]*)\])?(?:\[([^\]]*)\])?/g)) {
      pecas.push(...trechos(s.slice(ult, m.index)));
      pecas.push(`\\${SETAS[m[1]]}[${m[3] ? equacao(m[3]) : ""}]{${m[2] ? equacao(m[2]) : ""}}`);
      ult = m.index + m[0].length;
    }
    pecas.push(...trechos(s.slice(ult)));
    return pecas.join(" ");
  };
  const PALAVRA = /^\\text\{[^{}]*\}$/;
  const trechos = (s) => s.split(/\s+/).filter(Boolean).map(parte).reduce((a, x) => { // "luz solar": um texto só
    const p = a[a.length - 1];
    if (p && PALAVRA.test(p) && PALAVRA.test(x)) a[a.length - 1] = p.slice(0, -1) + " " + x.slice(6);
    else a.push(x);
    return a;
  }, []);
  const parte = (p) => {
    if (p === "+") return "+";
    if (p === "v") return "\\downarrow";
    if (p === "^") return "\\uparrow";
    if (p === "=") return "=";
    if (p === "." || p === "*") return "\\cdot";
    if (/^\d+(?:[.,]\d+)?$/.test(p)) return p + "\\,"; // coeficiente separado: 2 H2O
    if (/^\\[A-Za-z]+$/.test(p) || /^\u0001\d+\u0001$/.test(p)) return devolver(p);
    // palavra (calor, luz, catalisador, energia): texto, não fórmula
    if (/^[A-Za-zÀ-ÿ]+$/.test(p) && (/^[a-zà-ÿ]{2,}$/.test(p) || /[a-zà-ÿ]{3,}/.test(p))) return `\\text{${p}}`;
    return formula(p);
  };
  const formula = (p) => {
    let o = "", i = 0, antes = "", m;
    if ((m = /^(?:\^(\{[^}]*\}|-?\d+)|_(\{[^}]*\}|-?\d+)){1,2}/.exec(p))) { // isótopo: ^{14}_{6}C
      const sup = /\^(\{[^}]*\}|-?\d+)/.exec(m[0]), sub = /_(\{[^}]*\}|-?\d+)/.exec(m[0]);
      const tira = (x) => x.replace(/^\{|\}$/g, "");
      o += `{}${sup ? `^{${tira(sup[1])}}` : ""}${sub ? `_{${tira(sub[1])}}` : ""}`;
      i = m[0].length;
    } else if ((m = /^(\d+)\/(\d+)(?=\D)/.exec(p))) { o += `\\tfrac{${m[1]}}{${m[2]}}`; i = m[0].length; }
    else if ((m = /^\d+(?:[.,]\d+)?(?=\D)/.exec(p))) { o += m[0]; i = m[0].length; }
    while (i < p.length) {
      const r = p.slice(i);
      if ((m = /^\u0001\d+\u0001/.exec(r))) { o += devolver(m[0]); i += m[0].length; antes = "letra"; continue; }
      if ((m = /^\\[A-Za-z]+/.exec(r))) { o += m[0] + " "; i += m[0].length; antes = "letra"; continue; }
      if ((m = /^\((s|l|g|aq|v|sol|cr|ppt)\)/.exec(r))) { o += `\\mathrm{(${m[1]})}`; i += m[0].length; antes = "estado"; continue; }
      if ((m = /^[A-Z][a-z]{0,2}/.exec(r))) { o += `\\mathrm{${m[0]}}`; i += m[0].length; antes = "letra"; continue; }
      if ((m = /^[a-z]/.exec(r))) {
        if (antes === "fecha") { o += `_{${m[0]}}`; antes = "indice"; } // (C2H4)n
        else { o += `\\mathrm{${m[0]}}`; antes = "letra"; }
        i++;
        continue;
      }
      if ((m = /^\d+/.exec(r))) {
        o += antes === "letra" || antes === "fecha" ? `_{${m[0]}}` : m[0]; // depois de "·": coeficiente (5H2O)
        i += m[0].length;
        antes = antes === "letra" || antes === "fecha" ? "indice" : "coef";
        continue;
      }
      if ((m = /^\^(\{[^}]*\}|[0-9]*[+-]+|[0-9]+|[IVX]+)/.exec(r))) {
        const c = m[1].replace(/^\{|\}$/g, "");
        o += `^{${/^[IVX]+$/.test(c) ? `\\mathrm{${c}}` : c}}`;
        i += m[0].length;
        antes = "carga";
        continue;
      }
      if ((m = /^_(\{[^}]*\}|\d+)/.exec(r))) { o += `_{${m[1].replace(/^\{|\}$/g, "")}}`; i += m[0].length; antes = "indice"; continue; }
      if ((m = /^[+-]+(?=\(|$)/.exec(r)) && antes) { o += `^{${m[0]}}`; i += m[0].length; antes = "carga"; continue; } // NH4+, Cl-, e-
      if (r[0] === "-" && /^-[A-Za-z(\[\\]/.test(r)) { o += "\\cebond{1}"; i++; antes = "liga"; continue; }
      if (r[0] === "=") { o += "\\cebond{2}"; i++; antes = "liga"; continue; }
      if (r[0] === "#") { o += "\\cebond{3}"; i++; antes = "liga"; continue; }
      if (r[0] === "+") { o += " + "; i++; antes = ""; continue; }
      if (r[0] === "." || r[0] === "*") { o += "\\cdot "; i++; antes = "ponto"; continue; }
      if (r[0] === "(" || r[0] === "[") { o += r[0]; i++; antes = "abre"; continue; }
      if (r[0] === ")" || r[0] === "]") { o += r[0]; i++; antes = "fecha"; continue; }
      o += r[0];
      i++;
      antes = "";
    }
    return o;
  };
  return equacao(s0.trim());
}

/** \pu{…} (grandeza física do mhchem): 9,8 m/s^2 · 1,6e-19 C · 286 kJ.mol^-1 → número, espaço fino e unidade de pé. */
function unidades(s) {
  const [, num = "", resto = ""] = /^\s*([-+]?\d[\d.,]*(?:[eE][-+]?\d+)?)?\s*([\s\S]*)$/.exec(s);
  const n = num.replace(/[eE]([-+]?\d+)$/, "\\times10^{$1}");
  const u = resto.trim().replace(/\s*[.*·]\s*/g, "⋅").replace(/\^(-?\d+)/g, "^{$1}").replace(/\s+/g, "\\,");
  return n + (n && u ? "\\," : "") + (u ? `\\mathrm{${u}}` : "");
}

/** Divide no nível de fora (fora de {…} e de \begin…\end): por "\\" (linhas) ou "&" (colunas). */
function dividir(s, sep) {
  const partes = [];
  let p = 0, amb = 0, ini = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === "\\") {
      if (s.startsWith("begin", i + 1)) { amb++; i += 5; continue; }
      if (s.startsWith("end", i + 1) && !/[A-Za-z]/.test(s[i + 4] ?? "")) { amb--; i += 3; continue; }
      if (sep === "\\\\" && s[i + 1] === "\\" && p === 0 && amb === 0) { partes.push(s.slice(ini, i)); i++; ini = i + 1; }
      else i++;
      continue;
    }
    if (c === "{") p++;
    else if (c === "}") p--;
    else if (sep === "&" && c === "&" && p === 0 && amb === 0) { partes.push(s.slice(ini, i)); ini = i + 1; }
  }
  partes.push(s.slice(ini));
  return partes;
}

const celula = (s) => linha(analisar(tokens(s)));

/** Fórmula em LaTeX → elemento <math> (ou <span class="tex-erro"> com o texto cru). */
export function tex(fonte, bloco = false) {
  try {
    const s = String(fonte).trim();
    const m = no("math", [], bloco ? { display: "block" } : {});
    const linhas = dividir(s, "\\\\").filter((l) => l.trim());
    if (linhas.length > 1 || dividir(s, "&").length > 1) {
      const tab = no("mtable", [], { class: "contas" });
      for (const l of linhas) tab.append(no("mtr", dividir(l, "&").map((c, j) => celulaConta(celula(c), j))));
      m.append(tab);
    } else m.append(celula(s));
    return m;
  } catch {
    const sp = document.createElement("span");
    sp.className = "tex-erro";
    sp.title = "Fórmula com erro de escrita";
    sp.textContent = fonte;
    return sp;
  }
}

const RE = /\\\[([\s\S]+?)\\\]|\\\(([\s\S]+?)\\\)/g;

/** Corta um texto em pedaços: {tipo: "texto"|"linha"|"bloco", v}. */
export function pedacos(txt) {
  const out = [];
  let ult = 0;
  for (const m of String(txt).matchAll(RE)) {
    if (m.index > ult) out.push({ tipo: "texto", v: txt.slice(ult, m.index) });
    out.push(m[1] != null ? { tipo: "bloco", v: m[1] } : { tipo: "linha", v: m[2] });
    ult = m.index + m[0].length;
  }
  if (ult < txt.length) out.push({ tipo: "texto", v: txt.slice(ult) });
  return out;
}

/** Prévia de uma linha (listas): tira os delimitadores e os comandos, \frac{a}{b} vira a/b. */
export function semTex(txt) {
  return String(txt).replace(/\[\[mol:([^\]]*)\]\]/g, (_, m) => { const p = m.split("|"); const modos = /^(\s|lewis|plana|condensada|linha|bast[aã]o|molecular|liga[cç][oõ]es|todas|cores|kekule|limpa|mono|carbonos)*$/i; return `[${(p[2] || (p[1] && !modos.test(p[1]) ? p[1] : "") || "estrutura").trim()}]`; })
    .replace(RE, (_, b, l) => " " + (b ?? l)
    .replace(/\\ce\{([^{}]*)\}/g, (_, c) => c.replace(/<=>/g, "⇌").replace(/->/g, "→").replace(/<-/g, "←"))
    .replace(/\\(?:d|t)?frac\{([^{}]*)\}\{([^{}]*)\}/g, "$1/$2")
    .replace(/\\(?:text|textbf|mathrm|boxed|operatorname|mathbf)\{([^{}]*)\}/g, "$1")
    .replace(/\\(cdot|times)/g, "·").replace(/\\div/g, "÷").replace(/\\le(q)?\b/g, "≤").replace(/\\ge(q)?\b/g, "≥")
    .replace(/\\([%$&_#{}])/g, "$1").replace(/\\(begin|end)\{\w+\*?\}|\\\\|&|\\[a-zA-Z]+|[{}]/g, " ")
    .replace(/\s+/g, " ").trim() + " ").replace(/ {2,}/g, " ");
}

/** O bloco inteiro é uma fórmula em destaque? Devolve o LaTeX dela (ou null). */
export function soFormula(bloco) {
  const m = /^\s*\\\[([\s\S]+)\\\]\s*$/.exec(bloco);
  return m && !m[1].includes("\\]") ? m[1] : null;
}
