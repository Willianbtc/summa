// Base das telas: DOM, formatação, avisos, janelas, ícones. Sem framework e sem build.

/** h("div.classe#id", {atributos, on: {click}}, ...filhos) */
export function h(sel, attrs, ...filhos) {
  if (attrs == null || typeof attrs !== "object" || attrs instanceof Node || Array.isArray(attrs)) {
    if (attrs != null) filhos.unshift(attrs);
    attrs = {};
  }
  const [tag, ...resto] = sel.split(/(?=[.#])/);
  const el = document.createElement(tag || "div");
  for (const r of resto) {
    if (r[0] === ".") el.classList.add(r.slice(1));
    else if (r[0] === "#") el.id = r.slice(1);
  }
  for (const [k, v] of Object.entries(attrs)) {
    if (v == null || v === false) continue;
    if (k === "on") for (const [ev, fn] of Object.entries(v)) el.addEventListener(ev, fn);
    else if (k === "style" && typeof v === "object") { for (const [p, x] of Object.entries(v)) if (x != null) p.startsWith("--") ? el.style.setProperty(p, x) : (el.style[p] = x); }
    else if (k === "html") el.innerHTML = v;
    else if (k in el && typeof v !== "string") el[k] = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  juntar(el, filhos);
  return el;
}
function juntar(el, filhos) {
  for (const f of filhos.flat(Infinity)) {
    if (f == null || f === false) continue;
    el.append(f instanceof Node ? f : document.createTextNode(String(f)));
  }
}
export function limpar(el, ...filhos) {
  el.replaceChildren();
  juntar(el, filhos);
  return el;
}
export function svg(html) {
  const t = document.createElement("template");
  t.innerHTML = html.trim();
  return t.content.firstChild;
}
export const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

// ---------------------------------------------------------------- formatação (pt-BR)

export const num = (x, d = 0) => (x == null || !isFinite(x) ? "–" : Number(x).toLocaleString("pt-BR", { minimumFractionDigits: d, maximumFractionDigits: d }));
export const pct = (x, d = 0) => (x == null || !isFinite(x) ? "–" : num(x * 100, d) + "%");
/** Chance em texto honesto: nunca "0%" nem "100%" quando é só improvável/provável. */
export function chance(p) {
  if (p == null || !isFinite(p)) return "–";
  if (p < 0.005) return "< 1%";
  if (p > 0.995) return "> 99%";
  return pct(p);
}
export function duracao(ms) {
  const s = Math.max(0, Math.round(ms / 1000));
  const hh = Math.floor(s / 3600), mm = Math.floor((s % 3600) / 60), ss = s % 60;
  return (hh ? hh + ":" + String(mm).padStart(2, "0") : String(mm)) + ":" + String(ss).padStart(2, "0");
}
export const data = (ms) => new Date(ms).toLocaleDateString("pt-BR", { day: "2-digit", month: "2-digit", year: "numeric" });
export const dataCurta = (ms) => new Date(ms).toLocaleDateString("pt-BR", { day: "2-digit", month: "short" }).replace(".", "");
/** "13/12": para rótulos estreitos. */
export const diaMes = (ms) => new Date(ms).toLocaleDateString("pt-BR", { day: "2-digit", month: "2-digit" });
/** Dia no formato do motor (AAAAMMDD) → ms ao meio-dia local. */
export const diaParaMs = (n) => new Date(Math.floor(n / 10000), (Math.floor(n / 100) % 100) - 1, n % 100, 12).getTime();
export const minutos = (m) => (m < 1 ? `${Math.round(m * 60)} s` : `${num(m, m < 10 ? 1 : 0)} min`);

/** Alternativas como [[letra, texto]] (o corpo pode trazer objeto {A: …} ou lista). */
export function alternativasDe(q, corpo) {
  if (q.tp === "ce") return [["C", "Certo"], ["E", "Errado"]];
  const a = corpo?.alt;
  if (Array.isArray(a)) return a.map((t, i) => [String.fromCharCode(65 + i), t]);
  return Object.entries(a || {}).sort((x, y) => (x[0] < y[0] ? -1 : 1));
}
export const nomeResposta = (q, letra) => (letra == null ? "em branco" : q.tp === "ce" ? (letra === "C" ? "Certo" : "Errado") : letra);

// ---------------------------------------------------------------- avisos e janelas

export function toast(msg, tipo = "") {
  let area = document.querySelector(".toasts");
  if (!area) document.body.append((area = h("div.toasts", { role: "status", "aria-live": "polite" })));
  const t = h("div.toast" + (tipo ? "." + tipo : ""), msg);
  area.append(t);
  setTimeout(() => t.classList.add("sai"), tipo === "erro" ? 6500 : 3200);
  setTimeout(() => t.remove(), tipo === "erro" ? 7000 : 3700);
}
export function erro(e) {
  console.error(e);
  toast(String(e?.message || e), "erro");
}

/** Janela modal. Devolve {fechar}. */
export function modal(conteudo, { fechavel = true, classe = "" } = {}) {
  const fundo = h("div.modal-fundo");
  const caixa = h("div.modal" + (classe ? "." + classe : ""), { role: "dialog", "aria-modal": "true" }, conteudo);
  fundo.append(caixa);
  const fechar = () => { fundo.remove(); document.removeEventListener("keydown", tecla, true); };
  const tecla = (e) => { if (e.key === "Escape" && fechavel) { e.stopPropagation(); fechar(); } };
  if (fechavel) fundo.addEventListener("click", (e) => { if (e.target === fundo) fechar(); });
  document.addEventListener("keydown", tecla, true);
  document.body.append(fundo);
  setTimeout(() => caixa.querySelector("button.primario, input, textarea, button")?.focus(), 30);
  return { fechar, caixa };
}

export function confirmar(titulo, texto, ok = "Confirmar", { perigo = false } = {}) {
  return new Promise((res) => {
    let m;
    const fim = (v) => { m.fechar(); res(v); };
    m = modal([
      h("h2", titulo),
      texto ? h("p.mudo", texto) : null,
      h("div.acoes", h("button.botao", { on: { click: () => fim(false) } }, "Cancelar"),
        h("button.botao.primario" + (perigo ? ".perigo" : ""), { on: { click: () => fim(true) } }, ok)),
    ]);
  });
}

/** Confirmação forte: digitar uma palavra (para apagar perfil). */
export function confirmarDigitando(titulo, texto, palavra, ok) {
  return new Promise((res) => {
    let m;
    const campo = h("input.campo", { placeholder: palavra, autocomplete: "off" });
    const botao = h("button.botao.primario.perigo", { disabled: true, on: { click: () => { m.fechar(); res(true); } } }, ok);
    campo.addEventListener("input", () => (botao.disabled = campo.value.trim().toLowerCase() !== palavra.toLowerCase()));
    m = modal([h("h2", titulo), h("p.mudo", texto), h("p", "Digite ", h("b", palavra), " para confirmar:"), campo,
      h("div.acoes", h("button.botao", { on: { click: () => { m.fechar(); res(false); } } }, "Cancelar"), botao)]);
  });
}

/** Copia para a área de transferência (ou abre o compartilhar do celular). */
export async function copiar(texto, aviso = "Copiado. Cole na sua IA.") {
  try {
    await navigator.clipboard.writeText(texto);
    toast(aviso);
    return true;
  } catch {
    const t = h("textarea.campo", { readOnly: true, rows: 10 }, texto);
    modal([h("h2", "Copie o texto"), h("p.mudo", "O navegador não deixou copiar sozinho. Selecione tudo e copie:"), t]);
    setTimeout(() => t.select(), 50);
    return false;
  }
}
export const podeCompartilhar = () => typeof navigator.share === "function" && matchMedia("(pointer: coarse)").matches;
export async function compartilhar(texto) {
  try { await navigator.share({ text: texto }); } catch { /* cancelado */ }
}

// ---------------------------------------------------------------- ícones (traço 1,8, 24×24)

const P = {
  hoje: '<path d="M4 11l8-7 8 7v9a1 1 0 0 1-1 1h-5v-6h-4v6H5a1 1 0 0 1-1-1z"/>',
  dossie: '<path d="M4 20V4"/><path d="M4 20h16"/><path d="M8 16v-5M12 16V8M16 16v-3M20 16V6"/>',
  mapa: '<path d="M9 4L3 6v14l6-2 6 2 6-2V4l-6 2z"/><path d="M9 4v14M15 6v14"/>',
  ajustes: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>',
  jogar: '<path d="M7 4l12 8-12 8z"/>',
  prova: '<path d="M8 3h8l4 4v14H4V3z"/><path d="M8 11h8M8 15h8M8 7h4"/>',
  caneta: '<path d="M4 20l4-1 11-11-3-3L5 16z"/><path d="M14 6l3 3"/>',
  ia: '<path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1"/><circle cx="12" cy="12" r="3.5"/>',
  copiar: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/>',
  voltar: '<path d="M19 12H5M11 6l-6 6 6 6"/>',
  seta: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  fechar: '<path d="M6 6l12 12M18 6L6 18"/>',
  desfazer: '<path d="M9 14L4 9l5-5"/><path d="M4 9h10a6 6 0 0 1 0 12h-3"/>',
  bandeira: '<path d="M5 21V4"/><path d="M5 4h11l-2 4 2 4H5"/>',
  relogio: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  alvo: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="5"/><circle cx="12" cy="12" r="1"/>',
  baixar: '<path d="M12 4v11M7 10l5 5 5-5"/><path d="M4 20h16"/>',
  subir: '<path d="M12 20V9M7 14l5-5 5 5"/><path d="M4 4h16"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
  foco: '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/>',
  usuario: '<circle cx="12" cy="8" r="4"/><path d="M4 21c0-4 3.6-7 8-7s8 3 8 7"/>',
  compartilhar: '<circle cx="18" cy="5" r="2.5"/><circle cx="6" cy="12" r="2.5"/><circle cx="18" cy="19" r="2.5"/><path d="M8.2 10.8l7.6-4.4M8.2 13.2l7.6 4.4"/>',
  livro: '<path d="M4 4h6a3 3 0 0 1 3 3v13a2 2 0 0 0-2-2H4zM20 4h-6a3 3 0 0 0-3 3v13a2 2 0 0 1 2-2h7z"/>',
  certo: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  errado: '<path d="M7 7l10 10M17 7L7 17"/>',
  trofeu: '<path d="M8 4h8v5a4 4 0 0 1-8 0z"/><path d="M8 6H5v1a3 3 0 0 0 3 3M16 6h3v1a3 3 0 0 1-3 3"/><path d="M12 13v4M8.5 20h7M10 17h4"/>',
  degraus: '<path d="M4 20h4v-4h4v-4h4V8h4"/><path d="M4 20h16"/>',
  tendencia: '<path d="M4 16l5-5 4 4 7-7"/><path d="M15 8h5v5"/>',
  raio: '<path d="M13 3L5 13h6l-1 8 8-10h-6z"/>',
};
export function icone(nome, classe = "ic") {
  return svg(`<svg class="${classe}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${P[nome] || ""}</svg>`);
}

/** Símbolo da marca (Σ com o losango de ouro). */
export function simbolo(tam = 28) {
  return svg(`<svg width="${tam}" height="${tam}" viewBox="96 80 320 352" aria-hidden="true"><path d="M120 104 H392 L372 160 H209 L305 256 L209 352 H372 L392 408 H120 V362 L226 256 L120 150 Z" fill="#F2EFE8"/><path d="M362 222 L396 256 L362 290 L328 256 Z" fill="#D9A441"/></svg>`);
}

// ---------------------------------------------------------------- preferências do aparelho

export const prefs = {
  ler(k, padrao = null) { try { const v = localStorage.getItem("summa2:pref:" + k); return v == null ? padrao : JSON.parse(v); } catch { return padrao; } },
  gravar(k, v) { try { localStorage.setItem("summa2:pref:" + k, JSON.stringify(v)); } catch { /* sem armazenamento */ } },
};
