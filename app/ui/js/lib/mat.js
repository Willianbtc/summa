// MATEMÁTICA BONITA, sem biblioteca e sem internet.
//
// Escrita (subconjunto de LaTeX), igual em questão, comentário e aula:
//   \( ... \)  fórmula dentro da frase        \[ ... \]  fórmula em destaque, na sua linha
//   \frac{a}{b}  a^{2}  x_{1}  \sqrt{x}  \sqrt[3]{x}  \cdot \times \div \pm \le \ge \neq \approx
//   \Rightarrow \to  \text{palavras}  \left( ... \right)  \boxed{...}  \color{ouro}{...}
//   \underbrace{a}_{\text{nome}}  \overline{x}  \sum_{k=1}^{n}  letras gregas (\alpha \Delta ...)
//   Contas alinhadas: linhas separadas por \\ e o ponto de alinhamento marcado com & (antes do =).
//
// Vira MathML, que o WebView2/Edge/Chrome/Firefox desenham nativamente (frações empilhadas,
// expoentes, raízes) com a Cambria Math do Windows. Números no jeito brasileiro (8.820,00 e
// 1,05) ficam inteiros. Fórmula com erro aparece crua, nunca some.
//
// A MESMA função vai embutida no modelo de aula
// (modelos/pasta-do-atleta/.claude/skills/summa-aula/modelo.html): mudou aqui, mude lá.

const NS = "http://www.w3.org/1998/Math/MathML";

const GREGO = {
  alpha: "α", beta: "β", gamma: "γ", delta: "δ", epsilon: "ε", varepsilon: "ε", zeta: "ζ", eta: "η",
  theta: "θ", kappa: "κ", lambda: "λ", mu: "μ", nu: "ν", xi: "ξ", pi: "π", rho: "ρ", sigma: "σ",
  tau: "τ", phi: "φ", varphi: "φ", chi: "χ", psi: "ψ", omega: "ω",
  Gamma: "Γ", Delta: "Δ", Theta: "Θ", Lambda: "Λ", Xi: "Ξ", Pi: "Π", Sigma: "Σ", Phi: "Φ", Psi: "Ψ", Omega: "Ω",
};
const OPS = {
  cdot: "·", times: "×", div: "÷", pm: "±", mp: "∓", le: "≤", leq: "≤", ge: "≥", geq: "≥", neq: "≠", ne: "≠",
  approx: "≈", equiv: "≡", sim: "∼", propto: "∝", to: "→", rightarrow: "→", leftarrow: "←", Rightarrow: "⇒",
  implies: "⇒", Leftrightarrow: "⇔", iff: "⇔", infty: "∞", ldots: "…", dots: "…", cdots: "⋯", in: "∈",
  notin: "∉", subset: "⊂", subseteq: "⊆", cup: "∪", cap: "∩", forall: "∀", exists: "∃", neg: "¬", land: "∧",
  lor: "∨", circ: "∘", degree: "°", therefore: "∴", partial: "∂", angle: "∠", perp: "⊥", parallel: "∥",
  emptyset: "∅", percent: "%", "%": "%", "{": "{", "}": "}", $: "$", "#": "#", "&": "&", _: "_", "|": "‖",
  langle: "⟨", rangle: "⟩",
};
const FUNCS = new Set(["log", "ln", "exp", "sin", "cos", "tan", "sen", "tg", "max", "min", "mod", "det", "mdc", "mmc"]);
const ESPACOS = { ",": ".17em", ":": ".22em", ";": ".28em", " ": ".25em", "!": "0", quad: "1em", qquad: "2em" };
const ACENTOS = { overline: "‾", bar: "‾", hat: "^", widehat: "^", vec: "→", overrightarrow: "→", tilde: "~" };
const CORES = new Set(["ouro", "certo", "errado", "info", "roxo", "aviso", "mudo"]);
const TEXTO = new Set(["text", "textrm", "textbf", "textit", "mbox"]);

function no(tag, filhos = [], attrs = {}) {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  for (const f of [].concat(filhos)) if (f != null) e.append(f);
  return e;
}
const linha = (nos) => (nos.length === 1 ? nos[0] : no("mrow", nos));

function tokens(s) {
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
      if (TEXTO.has(nome)) { // \text{...}: lido cru, com os espaços
        while (s[i] === " ") i++;
        if (s[i] === "{") {
          let p = 1, j = i + 1;
          while (j < s.length && p) { if (s[j] === "{") p++; else if (s[j] === "}") p--; j++; }
          t.push({ t: "texto", v: s.slice(i + 1, j - 1), estilo: nome });
          i = j;
        }
        continue;
      }
      t.push({ t: "cmd", v: nome });
      continue;
    }
    const n = /^\d+(?:[.,]\d+)*/.exec(s.slice(i));
    if (n) { t.push({ t: "num", v: n[0] }); i += n[0].length; continue; }
    if ("{}^_".includes(c)) { t.push({ t: c }); i++; continue; }
    if (/\p{L}/u.test(c)) { t.push({ t: "id", v: c }); i++; continue; }
    t.push({ t: "op", v: c });
    i++;
  }
  return t;
}

function analisar(toks) {
  let k = 0;
  const lista = (para) => {
    const nos = [];
    while (k < toks.length) {
      const t = toks[k];
      if (t.t === "}") { k++; if (para === "}") return nos; continue; }
      if (para === "right" && t.t === "cmd" && t.v === "right") return nos;
      const a = atomo();
      if (a) nos.push(a);
    }
    return nos;
  };
  const cru = () => { // conteúdo de {…} como texto simples (nomes de cor, \mathrm{…})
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
  const atomo = () => { const b = base(); return b ? scripts(b) : null; };
  const scripts = (b) => {
    let sub = null, sup = null;
    while (k < toks.length) {
      const t = toks[k];
      if (t.t === "_" && !sub) { k++; sub = argumento(); }
      else if (t.t === "^" && !sup) { k++; sup = argumento(); }
      else if (t.t === "op" && t.v === "'" && !sup) { k++; sup = no("mo", "′"); }
      else break;
    }
    if (!sub && !sup) return b;
    const lim = b.getAttribute("data-limites") === "1";
    if (sub && sup) return no(lim ? "munderover" : "msubsup", [b, sub, sup]);
    if (sub) return no(lim ? "munder" : "msub", [b, sub]);
    return no(lim ? "mover" : "msup", [b, sup]);
  };
  const delim = () => {
    const t = toks[k++];
    if (!t) return null;
    const c = t.t === "cmd" ? (OPS[t.v] ?? "") : t.v;
    if (!c || c === ".") return null;
    return no("mo", c, { stretchy: "true", fence: "true" });
  };
  const base = () => {
    const t = toks[k++];
    if (!t) return null;
    switch (t.t) {
      case "num": return no("mn", t.v);
      case "id": return no("mi", t.v);
      case "texto": return no("mtext", t.v.replace(/\\([$%&_{}#])/g, "$1").replace(/^ | $/g, " "), t.estilo === "textbf" ? { class: "negrito" } : {});
      case "{": return linha(lista("}"));
      case "op": {
        if (t.v === "(" || t.v === "[") { // (…) vira um grupo: o expoente de (1+i)^n abraça o parêntese inteiro
          const fecha = t.v === "(" ? ")" : "]", nos = [no("mo", t.v)];
          while (k < toks.length) {
            const u = toks[k];
            if (u.t === "op" && u.v === fecha) { k++; nos.push(no("mo", fecha)); break; }
            if (u.t === "}" || (u.t === "cmd" && u.v === "right")) break;
            const a = atomo();
            if (a) nos.push(a);
          }
          return no("mrow", nos);
        }
        return no("mo", { "-": "−", "*": "·" }[t.v] || t.v);
      }
      case "cmd": return comando(t.v);
      default: return null; // ^ _ } soltos
    }
  };
  const comando = (v) => {
    if (v in GREGO) return no("mi", GREGO[v], /[A-Z]/.test(v[0]) ? { mathvariant: "normal" } : {});
    if (v in ESPACOS) return no("mspace", [], { width: ESPACOS[v] });
    if (v in OPS) return no("mo", OPS[v]);
    if (FUNCS.has(v)) return no("mi", v);
    switch (v) {
      case "frac": case "dfrac": case "tfrac": case "cfrac": {
        const a = argumento(), b = argumento();
        return no("mfrac", [a, b], v === "tfrac" ? { displaystyle: "false" } : v === "frac" ? {} : { displaystyle: "true" });
      }
      case "sqrt": {
        if (toks[k]?.t === "op" && toks[k].v === "[") {
          k++;
          const ind = [];
          while (k < toks.length && !(toks[k].t === "op" && toks[k].v === "]")) { const a = atomo(); if (a) ind.push(a); }
          k++;
          const r = argumento();
          return no("mroot", [r, linha(ind)]);
        }
        return no("msqrt", [argumento()]);
      }
      case "left": {
        const abre = delim(), dentro = lista("right");
        k++; // \right
        const fecha = delim();
        return no("mrow", [abre, ...dentro, fecha]);
      }
      case "underbrace": return no("munder", [argumento(), no("mo", "⏟", { stretchy: "true" })], { "data-limites": "1" });
      case "overbrace": return no("mover", [argumento(), no("mo", "⏞", { stretchy: "true" })], { "data-limites": "1" });
      case "boxed": return no("mrow", [argumento()], { class: "caixa" });
      case "color": case "textcolor": {
        const cor = cru().trim();
        const css = CORES.has(cor) ? `var(--${cor})` : /^#?[A-Za-z0-9]+$/.test(cor) ? cor : "inherit";
        return no("mrow", [argumento()], { style: "color:" + css });
      }
      case "mathrm": case "operatorname": return no("mi", cru(), { mathvariant: "normal" });
      case "mathbf": return no("mrow", [argumento()], { class: "negrito" });
      case "sum": case "prod": return no("mo", v === "sum" ? "∑" : "∏", { largeop: "true", movablelimits: "true", "data-limites": "1" });
      case "int": return no("mo", "∫", { largeop: "true" });
      case "lim": return no("mi", "lim", { "data-limites": "1" });
      case "right": case "\\": return null;
    }
    if (v in ACENTOS) return no("mover", [argumento(), no("mo", ACENTOS[v], { stretchy: "true" })], { accent: "true" });
    return no("mtext", "\\" + v, { class: "tex-erro" }); // comando desconhecido: aparece, não some
  };
  return lista();
}

/** Divide no nível de fora (fora de {…}): por "\\" (linhas) ou "&" (colunas). */
function dividir(s, sep) {
  const partes = [];
  let p = 0, ini = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === "\\") {
      if (sep === "\\\\" && s[i + 1] === "\\" && p === 0) { partes.push(s.slice(ini, i)); i++; ini = i + 1; }
      else i++;
      continue;
    }
    if (c === "{") p++;
    else if (c === "}") p--;
    else if (sep === "&" && c === "&" && p === 0) { partes.push(s.slice(ini, i)); ini = i + 1; }
  }
  partes.push(s.slice(ini));
  return partes;
}

const celula = (s) => linha(analisar(tokens(s)));

/** Fórmula em LaTeX → elemento <math> (ou <span class="tex-erro"> com o texto cru). */
export function tex(fonte, bloco = false) {
  try {
    const s = String(fonte).replace(/\\(begin|end)\{[A-Za-z*]+\}/g, "").trim();
    const m = no("math", [], bloco ? { display: "block" } : {});
    const linhas = dividir(s, "\\\\").filter((l) => l.trim());
    if (linhas.length > 1 || dividir(s, "&").length > 1) {
      const tab = no("mtable", [], { class: "contas" });
      for (const l of linhas) tab.append(no("mtr", dividir(l, "&").map((c, j) => no("mtd", [celula(c)], { class: j % 2 ? "esq" : "dir", displaystyle: "true" }))));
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
  return String(txt).replace(RE, (_, b, l) => " " + (b ?? l)
    .replace(/\\(?:d|t)?frac\{([^{}]*)\}\{([^{}]*)\}/g, "$1/$2")
    .replace(/\\(?:text|textbf|mathrm|boxed|operatorname)\{([^{}]*)\}/g, "$1")
    .replace(/\\(cdot|times)/g, "·").replace(/\\div/g, "÷").replace(/\\le(q)?\b/g, "≤").replace(/\\ge(q)?\b/g, "≥")
    .replace(/\\([%$&_#{}])/g, "$1").replace(/\\(begin|end)\{\w+\*?\}|\\\\|&|\\[a-zA-Z]+|[{}]/g, " ")
    .replace(/\s+/g, " ").trim() + " ").replace(/ {2,}/g, " ");
}

/** O bloco inteiro é uma fórmula em destaque? Devolve o LaTeX dela (ou null). */
export function soFormula(bloco) {
  const m = /^\s*\\\[([\s\S]+)\\\]\s*$/.exec(bloco);
  return m && !m[1].includes("\\]") ? m[1] : null;
}
