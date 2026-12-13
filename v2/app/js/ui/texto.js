// Texto de questão e comentário: parágrafos, **negrito**, tabelas com "|", imagens [[img:...]],
// estruturas químicas [[mol:SMILES|modos|legenda]] e fórmulas \( … \) / \[ … \] desenhadas de
// verdade (MathML nativo; ver lib/mat.js). Fórmula com erro aparece crua, nunca some.

import { h } from "./base.js";
import { tex, pedacos, soFormula } from "../lib/mat.js";
import { figuraMolecula } from "../lib/mol.js";
import { urlMidia } from "../dados/conteudo.js";

export function texto(conteudo) {
  const frag = document.createDocumentFragment();
  const blocos = String(conteudo || "").replace(/\r/g, "").split(/\n\s*\n/);
  for (const bloco of blocos) {
    if (!bloco.trim()) continue;
    const linhas = bloco.split("\n");
    const l0 = linhas[0].trim();
    if (l0.startsWith("[[img:")) {
      const caminho = l0.slice(6, l0.indexOf("]]"));
      const alt = linhas.slice(1).join(" ").slice(0, 300) || "figura da questão";
      const img = h("img.figura", { alt, loading: "lazy", src: urlMidia(caminho) });
      img.addEventListener("error", () => img.replaceWith(h("div.aviso-figura", "Figura não encontrada.")), { once: true });
      frag.append(img);
      continue;
    }
    if (/^IMG\|/.test(l0)) {
      frag.append(h("div.aviso-figura", "Esta questão tinha uma figura na prova original que não veio para o banco. Se ela for essencial, conteste a questão."));
      if (linhas.length > 1) frag.append(texto(linhas.slice(1).join("\n")));
      continue;
    }
    if (l0.startsWith("[[mol:")) {
      const fim = l0.lastIndexOf("]]");
      const caixa = h("div.molecula");
      caixa.innerHTML = figuraMolecula(l0.slice(6, fim > 0 ? fim : undefined));
      frag.append(caixa);
      if (linhas.length > 1) frag.append(texto(linhas.slice(1).join("\n")));
      continue;
    }
    const formula = soFormula(bloco);
    if (formula != null) {
      frag.append(h("div.formula", tex(formula, true)));
      continue;
    }
    if (linhas.length > 1 && linhas.every((l) => l.includes("|"))) {
      const tb = h("table.tabela");
      for (const l of linhas) {
        if (/^\s*\|?\s*:?-{3,}/.test(l)) continue; // linha separadora de markdown
        tb.append(h("tr", l.split("|").filter((c, i, a) => !(c.trim() === "" && (i === 0 || i === a.length - 1))).map((c) => h("td", trecho(c.trim())))));
      }
      frag.append(h("div.rolagem-x", tb));
      continue;
    }
    frag.append(h("p", trecho(bloco)));
  }
  return frag;
}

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

/** Texto curto de uma linha (alternativas): mesmas regras, sem parágrafos. */
export function linha(txt) {
  return trecho(String(txt || ""));
}

/** Comentário que só repete o gabarito ("Gabarito oficial: C.")? Para a tela chamar a explicação da IA. */
export const soGabarito = (cm) => /^gabarito oficial(:\s*(certo|errado|[a-e]))?\.?$/i.test(String(cm || "").trim());
