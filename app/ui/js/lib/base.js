// Base das telas: chamada ao núcleo, DOM, formatação, ícones, avisos.
// Sem framework e sem build: ES modules nativos. Qualquer pessoa (ou IA) lê e muda.

import { tex, pedacos, soFormula } from "./mat.js";
import { figuraMolecula } from "./mol.js";

const T = window.__TAURI__;

/** Chama o núcleo do Summa (no app: Tauri; no navegador de testes: `summa servir`). */
export async function api(acao, args = {}) {
  if (T) return T.core.invoke("summa", { acao, args });
  const r = await fetch("/api", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ acao, args }) });
  const j = await r.json();
  if (j.erro) throw new Error(j.erro);
  return j.ok;
}

/** Recursos do sistema (janela, pastas). No navegador, alternativas simples. */
export const nativo = {
  temApp: !!T,
  async escolherPasta() {
    if (T) return T.core.invoke("escolher_pasta");
    return prompt("Caminho da pasta do atleta:");
  },
  async escolherArquivo() {
    if (T) return T.core.invoke("escolher_arquivo");
    return prompt("Caminho do arquivo .json:");
  },
  async telaCheia(ativo) {
    if (T) return T.core.invoke("tela_cheia", { ativo });
    if (document.fullscreenElement) { await document.exitFullscreen(); return false; }
    await document.documentElement.requestFullscreen?.();
    return true;
  },
  async abrir(caminho) {
    if (T) return T.core.invoke("abrir_no_explorer", { caminho });
  },
  /** Versão nova no GitHub? {versao, atual, notas} ou null (fora do app: sempre null). */
  async verificarAtualizacao() {
    if (T) return T.core.invoke("verificar_atualizacao");
    return null;
  },
  /** Baixa, confere a assinatura, instala e reabre o app. */
  async instalarAtualizacao() {
    if (T) return T.core.invoke("instalar_atualizacao");
  },
};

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
    else if (k === "style" && typeof v === "object") Object.assign(el.style, v);
    else if (k === "html") el.innerHTML = v;
    else if (k in el && k !== "list" && typeof v !== "string") el[k] = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  adicionar(el, filhos);
  return el;
}
function adicionar(el, filhos) {
  for (const f of filhos.flat(Infinity)) {
    if (f == null || f === false) continue;
    el.append(f instanceof Node ? f : document.createTextNode(String(f)));
  }
}
export function svgEl(html) {
  const t = document.createElement("template");
  t.innerHTML = html.trim();
  return t.content.firstChild;
}
export function limpar(el, ...filhos) {
  el.replaceChildren();
  adicionar(el, filhos);
  return el;
}

export const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

// ---------------- formatação ----------------
export const pct = (x, d = 0) => (x == null || isNaN(x) ? "—" : (x * 100).toFixed(d).replace(".", ",") + "%");
export const num = (x, d = 0) => (x == null || isNaN(x) ? "—" : Number(x).toLocaleString("pt-BR", { minimumFractionDigits: d, maximumFractionDigits: d }));
export const sinal = (x, d = 0) => (x > 0 ? "+" : x < 0 ? "−" : "±") + num(Math.abs(x), d);
export function duracao(ms) {
  const s = Math.max(0, Math.round(ms / 1000));
  const hh = Math.floor(s / 3600), mm = Math.floor((s % 3600) / 60), ss = s % 60;
  return (hh ? hh + ":" + String(mm).padStart(2, "0") : String(mm)) + ":" + String(ss).padStart(2, "0");
}
export function data(ms) {
  return new Date(ms).toLocaleDateString("pt-BR", { day: "2-digit", month: "2-digit", year: "numeric" });
}
export function dataHora(ms) {
  return new Date(ms).toLocaleString("pt-BR", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
}

// ---------------- avisos ----------------
export function toast(msg, tipo = "") {
  let area = document.querySelector(".toast-area");
  if (!area) document.body.append((area = h("div.toast-area")));
  const t = h("div.toast" + (tipo ? "." + tipo : ""), msg);
  area.append(t);
  setTimeout(() => t.remove(), tipo === "erro" ? 7000 : 3500);
}
export function erro(e) {
  console.error(e);
  toast(String(e?.message || e), "erro");
}
export async function copiar(texto, aviso = "Copiado. Cole na sua IA.") {
  try {
    await navigator.clipboard.writeText(texto);
    toast(aviso);
  } catch {
    const ta = h("textarea", { style: { position: "fixed", opacity: 0 } }, texto);
    document.body.append(ta);
    ta.select();
    document.execCommand("copy");
    ta.remove();
    toast(aviso);
  }
}
export function modal(conteudo, { fechar = true } = {}) {
  const fundo = h("div.modal-fundo");
  const caixa = h("div.modal", conteudo);
  fundo.append(caixa);
  const sair = () => fundo.remove();
  if (fechar) fundo.addEventListener("click", (e) => e.target === fundo && sair());
  document.body.append(fundo);
  return { fechar: sair, caixa };
}
export function confirmar(titulo, texto, ok = "Confirmar") {
  return new Promise((res) => {
    const m = modal([
      h("h2", titulo),
      h("p.mudo", texto),
      h("div.linha", { style: { justifyContent: "flex-end", marginTop: "16px" } },
        h("button.btn.fantasma", { on: { click: () => { m.fechar(); res(false); } } }, "Cancelar"),
        h("button.btn.prim", { on: { click: () => { m.fechar(); res(true); } } }, ok)),
    ]);
  });
}
/** Confirmação com uma caixinha de opção. Devolve null (cancelou) ou { opcao: true/false }. */
export function confirmarOpcao(titulo, texto, ok, rotuloOpcao, marcada = false) {
  return new Promise((res) => {
    const caixa = h("input", { type: "checkbox", checked: marcada });
    const m = modal([
      h("h2", titulo),
      h("p.mudo", texto),
      rotuloOpcao ? h("label.linha", { style: { fontSize: "13.5px", color: "var(--texto-2)", alignItems: "flex-start", gap: "8px" } }, caixa, h("span", rotuloOpcao)) : null,
      h("div.linha", { style: { justifyContent: "flex-end", marginTop: "16px" } },
        h("button.btn.fantasma", { on: { click: () => { m.fechar(); res(null); } } }, "Cancelar"),
        h("button.btn.prim", { on: { click: () => { m.fechar(); res({ opcao: caixa.checked }); } } }, ok)),
    ], { fechar: false });
  });
}
/** Confirmação de algo que não tem volta: só libera o botão com a palavra digitada. */
export function confirmarDigitando(titulo, texto, palavra, ok) {
  return new Promise((res) => {
    const campo = h("input", { type: "text", placeholder: palavra, style: { width: "100%" } });
    const botao = h("button.btn.perigo", { disabled: true, on: { click: () => { m.fechar(); res(true); } } }, ok);
    campo.addEventListener("input", () => { botao.disabled = campo.value.trim() !== palavra.trim(); });
    const m = modal([
      h("h2", titulo),
      h("p.mudo", texto),
      h("div.mudo", { style: { fontSize: "13px", margin: "12px 0 6px" } }, "Para confirmar, digite ", h("b", { style: { color: "var(--texto)" } }, palavra), ":"),
      campo,
      h("div.linha", { style: { justifyContent: "flex-end", marginTop: "16px" } },
        h("button.btn.fantasma", { on: { click: () => { m.fechar(); res(false); } } }, "Cancelar"),
        botao),
    ], { fechar: false });
    setTimeout(() => campo.focus(), 50);
  });
}

// ---------------- armazenamento local (conveniência) ----------------
export const local = {
  ler(k, padrao = null) { try { const v = localStorage.getItem("summa:" + k); return v == null ? padrao : JSON.parse(v); } catch { return padrao; } },
  gravar(k, v) { try { localStorage.setItem("summa:" + k, JSON.stringify(v)); } catch { /* sem armazenamento: tudo bem */ } },
};

// ---------------- ícones (traço 1.8, 24×24) ----------------
const P = {
  painel: '<path d="M4 13h6V4H4zM14 20h6v-9h-6zM4 20h6v-3H4zM14 7h6V4h-6z"/>',
  jogar: '<path d="M7 4l12 8-12 8z"/>',
  ranqueado: '<path d="M12 3l3 6 6 .9-4.5 4.3 1 6.3L12 17.6 6.5 20.5l1-6.3L3 9.9 9 9z"/>',
  revisao: '<path d="M4 12a8 8 0 1 0 2.4-5.7"/><path d="M4 4v4h4"/><path d="M12 8v4l3 2"/>',
  banco: '<path d="M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3z"/><path d="M4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6"/><path d="M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"/>',
  foco: '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/>',
  ia: '<path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1"/><circle cx="12" cy="12" r="3.5"/>',
  config: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  alvo: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="5"/><circle cx="12" cy="12" r="1"/>',
  prova: '<path d="M8 3h8l4 4v14H4V3z"/><path d="M8 11h8M8 15h8M8 7h4"/>',
  raio: '<path d="M13 2L4 14h7l-1 8 9-12h-7z"/>',
  filtro: '<path d="M3 5h18l-7 8v6l-4 2v-8z"/>',
  cheia: '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
  copiar: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/>',
  pasta: '<path d="M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  caderno: '<path d="M5 3h12a2 2 0 0 1 2 2v16H7a2 2 0 0 1-2-2z"/><path d="M5 17a2 2 0 0 1 2-2h12"/>',
  sair: '<path d="M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10"/>',
  seta: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  voltar: '<path d="M19 12H5M11 6l-6 6 6 6"/>',
  livro: '<path d="M4 4h6a3 3 0 0 1 3 3v13a2 2 0 0 0-2-2H4zM20 4h-6a3 3 0 0 0-3 3v13a2 2 0 0 1 2-2h7z"/>',
  pausa: '<path d="M8 5v14M16 5v14"/>',
  recomecar: '<path d="M4 12a8 8 0 1 0 2.4-5.7"/><path d="M4 4v4h4"/>',
  pular: '<path d="M6 5l9 7-9 7z"/><path d="M18 5v14"/>',
  som: '<path d="M4 9v6h4l5 4V5L8 9z"/><path d="M16.5 8.5a5 5 0 0 1 0 7M19 6a8.5 8.5 0 0 1 0 12"/>',
  mudo: '<path d="M4 9v6h4l5 4V5L8 9z"/><path d="M17 9l5 6M22 9l-5 6"/>',
  ajustar: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>',
  respirar: '<path d="M12 21c-4.4 0-8-3.1-8-7 0-3 2-5 4-6 0 2 1.5 3 3 3 0-3 1-6 4-8 0 3 1 4 2.5 5.5S20 11.5 20 14c0 3.9-3.6 7-8 7z"/>',
  usuario: '<circle cx="12" cy="8" r="4"/><path d="M4 21c0-4 3.6-7 8-7s8 3 8 7"/>',
  arvore: '<path d="M12 22v-7"/><path d="M12 15c-4 0-7-2.6-7-6 0-2.6 2-4.7 4.3-5.4A4 4 0 0 1 12 2a4 4 0 0 1 2.7 1.6C17 4.3 19 6.4 19 9c0 3.4-3 6-7 6z"/><path d="M12 15l-3-3M12 13l3-3"/>',
  grafico: '<path d="M4 20V4"/><path d="M4 20h16"/><path d="M8 16v-4M12 16V8M16 16v-6M20 16V6"/>',
  mais: '<path d="M12 5v14M5 12h14"/>',
  bandeira: '<path d="M5 21V4"/><path d="M5 4h11l-2 4 2 4H5"/>',
  distracao: '<circle cx="12" cy="12" r="9"/><path d="M8 9.5h.01M16 9.5h.01"/><path d="M8.5 15.5c1-1 2.2-1.5 3.5-1.5s2.5.5 3.5 1.5"/>',
};
export function icone(nome) {
  return svgEl(`<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${P[nome] || ""}</svg>`);
}

/** Texto da questão ou do comentário: parágrafos, **negrito**, tabelas com "|", imagens [[img:...]],
 *  estruturas químicas [[mol:SMILES|modos|legenda]] e fórmulas \( … \) / \[ … \] desenhadas de verdade (frações empilhadas, expoentes, raízes). */
export function texto(conteudo, { numerar = false } = {}) {
  const frag = document.createDocumentFragment();
  const blocos = String(conteudo || "").replace(/\r/g, "").split(/\n\s*\n/);
  let n = 0;
  for (const bloco of blocos) {
    const linhas = bloco.split("\n");
    if (linhas[0].startsWith("[[img:")) {
      const caminho = linhas[0].slice(6, linhas[0].indexOf("]]"));
      const img = h("img", { alt: linhas.slice(1).join(" ").slice(0, 300) || "figura da questão", loading: "lazy" });
      api("midia", { caminho }).then((r) => (img.src = r.url)).catch(() => img.replaceWith(h("div.aviso", "Imagem não encontrada: " + caminho)));
      frag.append(img); // as linhas seguintes do bloco são só texto alternativo da imagem
      continue;
    }
    if (linhas[0].trimStart().startsWith("[[mol:")) { // estrutura química: [[mol:SMILES|modos|legenda]] (lib/mol.js)
      const l0 = linhas[0].trim(), fim = l0.lastIndexOf("]]");
      const caixa = h("div");
      caixa.innerHTML = figuraMolecula(l0.slice(6, fim > 0 ? fim : undefined)); // SVG gerado pelo mol.js; legenda e SMILES escapados lá
      frag.append(...caixa.childNodes);
      if (linhas.length > 1) frag.append(texto(linhas.slice(1).join("\n")));
      continue;
    }
    const formula = soFormula(bloco);
    if (formula != null) { // fórmula em destaque: na sua linha, centrada, com respiro
      frag.append(h("div.formula", tex(formula, true)));
      continue;
    }
    if (linhas.length > 1 && linhas.every((l) => l.includes("|"))) {
      const tb = h("table");
      for (const l of linhas) tb.append(h("tr", l.split("|").filter((c, i, a) => !(c.trim() === "" && (i === 0 || i === a.length - 1))).map((c) => h("td", trecho(c.trim())))));
      frag.append(tb);
      continue;
    }
    n++;
    const p = h("p");
    if (numerar) p.append(h("span.par", "§" + n));
    p.append(trecho(bloco));
    frag.append(p);
  }
  return frag;
}

/** Um parágrafo: **negrito**, quebras de linha e fórmulas \( … \) e \[ … \] (ver lib/mat.js). */
function trecho(txt) {
  const frag = document.createDocumentFragment();
  for (const pd of pedacos(txt)) {
    if (pd.tipo === "linha") { frag.append(tex(pd.v)); continue; }
    if (pd.tipo === "bloco") { frag.append(tex(pd.v, true)); continue; }
    pd.v.split(/(\*\*[^*]+\*\*)/).forEach((pt) => {
      if (pt.startsWith("**") && pt.endsWith("**") && pt.length > 4) frag.append(h("strong", pt.slice(2, -2)));
      else pt.split("\n").forEach((ln, j) => { if (j) frag.append(h("br")); frag.append(ln); });
    });
  }
  return frag;
}

// ARMADILHA: o equívoco que a alternativa errada marcada representa (campo `distratores` da
// questão). Só aparece depois de responder: revelaria o gabarito.
export function rotuloArmadilha(distratores, letra) {
  const d = letra && distratores ? distratores[letra] : null;
  return (typeof d === "string" ? d : d?.rotulo || "").trim() || null;
}
export function caixaArmadilha(rotulo) {
  return rotulo ? h("div.armadilha", h("span.rotulo", "A armadilha em que você caiu"), h("div", texto(rotulo))) : null;
}
