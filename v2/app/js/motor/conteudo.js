// Conteúdo em memória: o catálogo oficial (estático, versionado, igual para todos) mais o que o
// atleta importou (pacotes de questões feitos pela IA dele, concursos próprios).
// Função pura: o navegador busca os arquivos, os testes leem do disco; os dois chamam isto.

import { fnv1a } from "./num.js";
import { normalizarBanca } from "./spec.js";

/**
 * indice: conteudo/indice.json · catalogo: conteudo/catalogo.json (lista)
 * extra: { questoes: [itens já no formato do catálogo + corpo], concursos: [specs] }
 */
export function montarConteudo(indice, catalogo, extra = null) {
  const lista = catalogo.slice();
  const porId = new Map();
  lista.forEach((q, i) => porId.set(q.id, i));
  const specs = new Map();
  for (const s of indice.concursos || []) specs.set(s.id, s);
  const corpos = new Map(); // corpo das questões do atleta (as oficiais vêm das fatias)
  if (extra) {
    for (const s of extra.concursos || []) if (s && s.id && !specs.has(s.id)) specs.set(s.id, { ...s, proprio: true });
    for (const q of extra.questoes || []) {
      if (!q || !q.id || porId.has(q.id)) continue;
      porId.set(q.id, lista.length);
      lista.push(q.cat);
      corpos.set(q.id, q.corpo);
    }
  }
  const provas = new Map((indice.provas || []).map((p) => [p.id, p]));
  const taxon = new Map((indice.taxon || []).map(([id, pai, nome, nivel]) => [id, { id, pai, nome, nivel }]));
  return { versao: indice.versao, gerado: indice.gerado, catalogo: lista, porId, specs, provas, taxon, corpos, indice };
}

/** Nome legível de um nó (taxonomia) ou do assunto local. */
export function nomeDoNo(conteudo, no) {
  const t = conteudo.taxon.get(no);
  if (t) return t.nome;
  const i = no.lastIndexOf("/");
  return i >= 0 ? no.slice(i + 1) : no;
}

/**
 * Converte uma questão de pacote (formato da 1.x: {id?, disciplina, assunto, taxon, tipo,
 * enunciado, alternativas, correta, comentario, banca, ...}) para o formato interno.
 * Devolve {id, cat, corpo} ou {erro}.
 */
export function questaoDoPacote(x, concurso) {
  const tipo = x.tipo === "ce" || x.formato === "ce" ? "ce" : "me";
  const enunciado = (x.enunciado || "").trim();
  if (!enunciado) return { erro: "sem enunciado" };
  let alt = [];
  if (tipo === "me") {
    alt = (x.alternativas || []).map((a) => (typeof a === "string" ? a : a.texto || "")).filter((a) => a.trim());
    if (alt.length < 2) return { erro: "menos de 2 alternativas" };
  }
  let g = String(x.correta ?? x.gabarito ?? "").trim().toUpperCase();
  if (tipo === "ce") g = g.startsWith("C") ? "C" : g.startsWith("E") ? "E" : "";
  else if (/^\d+$/.test(g)) g = String.fromCharCode(65 + Number(g));
  if (!g || (tipo === "me" && g.charCodeAt(0) - 65 >= alt.length)) return { erro: "gabarito inválido" };
  const c = concurso || x.concurso || "livre";
  const id = x.id ? String(x.id) : `ia-${c}-${fnv1a(enunciado + "|" + alt.join("|")).toString(36)}`;
  const nivel = Number(x.nivel);
  const cat = {
    id, c, d: x.disciplina || "geral", a: x.assunto || "geral", n: x.taxon || undefined, tp: tipo, k: tipo === "ce" ? 2 : alt.length,
    g, bn: normalizarBanca(x.banca) || null, o: "ia", b: nivel >= 1 && nivel <= 5 ? (nivel - 3) * 0.6 : 0,
    w: (enunciado + " " + alt.join(" ")).split(/\s+/).length, s: -1,
  };
  if (!cat.n) delete cat.n;
  const corpo = { e: enunciado, alt, cm: x.comentario || "", banca: x.banca || "", autor: "IA do atleta" };
  return { id, cat, corpo };
}
