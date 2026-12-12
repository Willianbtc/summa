// Backup e sincronização por arquivo: um JSON com todos os eventos do perfil e o que ele importou.
// Importar = juntar (união por id): o mesmo arquivo duas vezes não duplica nada, e PC + celular
// convergem para o mesmo estado trocando o arquivo nos dois sentidos.

import { questaoDoPacote } from "../motor/conteudo.js";

export const FORMATO = "summa2-backup";

export function montarBackup(perfil, eventos, extra) {
  return { formato: FORMATO, versao: 1, gerado: Date.now(), perfil: { nome: perfil?.nome || "Atleta" }, eventos, extra: extra || { questoes: [], concursos: [] } };
}

export function baixarJson(nome, obj) {
  const blob = new Blob([JSON.stringify(obj)], { type: "application/json" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = nome;
  document.body.append(a);
  a.click();
  setTimeout(() => { URL.revokeObjectURL(a.href); a.remove(); }, 2000);
}

export function lerArquivo(file) {
  return new Promise((ok, falha) => {
    const r = new FileReader();
    r.onload = () => { try { ok(JSON.parse(r.result)); } catch { falha(new Error("O arquivo não é um JSON válido.")); } };
    r.onerror = () => falha(r.error);
    r.readAsText(file, "utf-8");
  });
}

/** Bloco que a IA devolve entre <<<SUMMA e SUMMA>>> (ou o JSON puro). */
export function extrairBloco(texto) {
  const s = String(texto || "");
  const i = s.indexOf("<<<SUMMA"), f = s.lastIndexOf("SUMMA>>>");
  let corpo = i >= 0 && f > i ? s.slice(i + 8, f) : s;
  corpo = corpo.replace(/^\s*```(?:json)?/i, "").replace(/```\s*$/i, "").trim();
  const a = corpo.indexOf("{"), b = corpo.lastIndexOf("}");
  if (a < 0 || b < a) throw new Error("Não achei o bloco de dados. Cole a resposta inteira da IA.");
  return JSON.parse(corpo.slice(a, b + 1));
}

/**
 * Interpreta um arquivo ou bloco: backup do Summa 2, pacote de questões (formato da 1.x e da IA),
 * ou correção de redação. Devolve {tipo, ...}.
 */
export function interpretar(obj, concursoPadrao) {
  if (!obj || typeof obj !== "object") throw new Error("Conteúdo vazio.");
  if (obj.formato === FORMATO) {
    if (!Array.isArray(obj.eventos)) throw new Error("Backup sem eventos.");
    const extra = { questoes: [...(obj.extra?.questoes || [])], concursos: [...(obj.extra?.concursos || [])] };
    // questões em formato de pacote (vindas da migração da 1.x): mesmo id de antes, para as respostas casarem
    for (const x of obj.extra?.pacote || []) {
      const r = questaoDoPacote(x, x.concurso);
      if (r.erro) continue;
      if (x.textoBase?.conteudo) r.corpo.tb = { titulo: x.textoBase.titulo || "", conteudo: x.textoBase.conteudo };
      if (x.taxon) r.cat.n = x.taxon;
      extra.questoes.push(r);
    }
    return { tipo: "backup", eventos: obj.eventos, extra, perfil: obj.perfil || {} };
  }
  if (obj.tipo === "redacao" || (obj.nota != null && obj.max != null && !obj.questoes)) {
    const nota = Number(obj.nota), max = Number(obj.max);
    if (!(max > 0) || !(nota >= 0) || nota > max) throw new Error("Nota de redação inválida.");
    return { tipo: "redacao", nota, max, tema: String(obj.tema || "") };
  }
  const lista = Array.isArray(obj) ? obj : obj.questoes;
  if (Array.isArray(lista)) {
    const concurso = obj.concurso || concursoPadrao || "livre";
    const textos = new Map((obj.textos || []).map((t) => [String(t.id), t]));
    const questoes = [], erros = [];
    lista.forEach((x, k) => {
      const r = questaoDoPacote(x, concurso);
      if (r.erro) { erros.push(`Questão ${k + 1}: ${r.erro}`); return; }
      const t = x.texto != null ? textos.get(String(x.texto)) : null;
      if (t) r.corpo.tb = { titulo: t.titulo || "", conteudo: t.conteudo || t.texto || "" };
      questoes.push(r);
    });
    const concursos = obj.spec ? [obj.spec] : [];
    return { tipo: "pacote", questoes, erros, concursos, concurso };
  }
  throw new Error("Não reconheci o formato (esperava backup do Summa, pacote de questões ou nota de redação).");
}
