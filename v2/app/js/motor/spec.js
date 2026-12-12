// O concurso como dado. O código nunca conhece um concurso pelo nome: disciplinas, pesos,
// formato, pontuação da banca, mínimos, eliminatórias e nota de corte moram na spec (JSON).
//
// `prepararExame` transforma a spec + o catálogo de questões numa estrutura pronta para o motor:
// composição da prova (a chance de cada assunto cair), o mapa assunto → nós da taxonomia
// (onde o modelo guarda a habilidade: o que você aprende de crase no BB vale no INSS),
// a dificuldade típica do banco em cada assunto e o passo da prova.

import { acaso, clamp } from "./num.js";

export const FLAG = { ANULADA: 1, DESATUALIZADA: 2, DUPLICADA: 4, SUSPENSA: 8 };
const FORA_DO_TREINO = FLAG.ANULADA | FLAG.DESATUALIZADA | FLAG.DUPLICADA | FLAG.SUSPENSA;
const HISTORICO_PROVAS_PADRAO = 3;

/** Nó do modelo e disciplina-mãe (raiz da taxonomia) de uma questão do catálogo. */
export function chaveDoItem(q) {
  if (q.n) return { no: q.n, raiz: q.n.split(".")[0] };
  const c = q.c || "livre";
  return { no: `${c}/${q.a || "?"}`, raiz: `${c}/${q.d || "?"}` };
}

export const treinavel = (q) => !((q.x || 0) & FORA_DO_TREINO) && (q.tp === "me" || q.tp === "ce");

/** Normaliza o nome da banca (mesma regra do gerador de conteúdo). */
export function normalizarBanca(nome) {
  if (!nome) return null;
  let s = nome.normalize("NFKD").replace(/[̀-ͯ]/g, "").toLowerCase();
  s = s.replace(/\(.*?\)/g, " ").replace("fundacao", " ").trim();
  if (s.includes("cesgranrio")) return "cesgranrio";
  if (s.includes("cespe") || s.includes("cebraspe")) return "cebraspe";
  if (s.includes("fcc") || s.includes("carlos chagas")) return "fcc";
  if (s.includes("fgv") || s.includes("getulio")) return "fgv";
  if (s.includes("vunesp")) return "vunesp";
  if (s.includes("aocp")) return "aocp";
  return s.replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || null;
}

/**
 * Exame pronto para o motor.
 * @param spec  a spec do concurso (formato da 1.x / site Órbita)
 * @param catalogo  lista de itens do catálogo
 */
export function prepararExame(spec, catalogo) {
  const fmt = spec.formato || { tipo: "me", alternativas: 5 };
  const lambda = clamp(spec.peso_historico || 0, 0, 1);
  const provasHist = spec.historico_provas || HISTORICO_PROVAS_PADRAO;

  // contagem das questões do próprio concurso por assunto → nó (o mapa nasce dos dados)
  const porAssunto = new Map();
  const noAssunto = new Map(); // nó → Map(assunto → contagem)
  for (const q of catalogo) {
    if (q.c !== spec.id || !q.a || ((q.x || 0) & FLAG.ANULADA)) continue;
    const { no, raiz } = chaveDoItem(q);
    let m = porAssunto.get(q.a);
    if (!m) porAssunto.set(q.a, (m = { nos: new Map(), bs: [] }));
    const k = no + "\u0000" + raiz;
    m.nos.set(k, (m.nos.get(k) || 0) + 1);
    m.bs.push(q.b || 0);
    let na = noAssunto.get(no);
    if (!na) noAssunto.set(no, (na = new Map()));
    na.set(q.a, (na.get(q.a) || 0) + 1);
  }

  const disc = [];
  const assuntoPorId = new Map();
  let total = 0;
  for (const d of spec.disciplinas || []) {
    const f = d.formato || fmt;
    const tipo = f.tipo || "me";
    const k = tipo === "ce" ? 2 : f.alternativas || 5;
    const n = Math.round(d.questoes || 0);
    const as = d.assuntos || [];
    const somaQ = as.reduce((s, x) => s + (x.questoes || 0), 0);
    const somaH = as.reduce((s, x) => s + (x.historico || 0), 0);
    const eps = as.length ? 0.15 / as.length : 0;
    const brutos = as.map((x) => {
      const pe = somaQ > 0 ? (x.questoes || 0) / somaQ : 1 / as.length;
      const ph = somaH > 0 ? (x.historico || 0) / somaH : pe;
      return (1 - lambda) * pe + lambda * ph + eps;
    });
    const soma = brutos.reduce((s, x) => s + x, 0) || 1;
    const D = {
      id: d.id, nome: d.nome || d.id, bloco: d.bloco || null, n, peso: d.peso ?? 1, tipo, k, c: acaso(tipo, k),
      kappa: provasHist * Math.max(1, n), assuntos: [], idx: disc.length,
    };
    as.forEach((x, i) => {
      const p = brutos[i] / soma;
      const dados = porAssunto.get(x.id);
      let nos = [];
      if (dados) {
        const tot = [...dados.nos.values()].reduce((s, v) => s + v, 0);
        nos = [...dados.nos.entries()]
          .map(([kk, v]) => { const [no, raiz] = kk.split("\u0000"); return { no, raiz, peso: v / tot }; })
          .sort((u, v) => v.peso - u.peso).slice(0, 6);
        const s6 = nos.reduce((s, v) => s + v.peso, 0);
        nos.forEach((v) => (v.peso /= s6));
      } else if (Array.isArray(x.taxon) && x.taxon.length) {
        nos = x.taxon.map((no) => ({ no, raiz: no.split(".")[0], peso: 1 / x.taxon.length }));
      } else {
        nos = [{ no: `${spec.id}/${x.id}`, raiz: `${spec.id}/${d.id}`, peso: 1 }];
      }
      let banco = { m: 0, sd: 0.8 };
      if (dados && dados.bs.length) {
        const m = dados.bs.reduce((s, v) => s + v, 0) / dados.bs.length;
        const sd = dados.bs.length > 1 ? Math.sqrt(dados.bs.reduce((s, v) => s + (v - m) ** 2, 0) / (dados.bs.length - 1)) : 0.8;
        banco = { m, sd: clamp(sd, 0.3, 1.2) };
      }
      const A = { id: x.id, nome: x.nome || x.id, d: D.idx, p, esperadas: n * p, w: n * p * D.peso, nos, banco };
      D.assuntos.push(A);
      assuntoPorId.set(x.id, A);
      // spec com taxon explícito também liga o nó ao assunto
      for (const no of x.taxon || []) {
        let na = noAssunto.get(no);
        if (!na) noAssunto.set(no, (na = new Map()));
        na.set(x.id, (na.get(x.id) || 0) + 0.5);
      }
    });
    total += n;
    disc.push(D);
  }

  // nó → o assunto do edital em que ele mais aparece (leva questões de outros concursos para cá)
  const noParaAssunto = new Map();
  for (const [no, m] of noAssunto) {
    let melhor = null, mx = -1;
    for (const [a, v] of m) if (v > mx && assuntoPorId.has(a)) { mx = v; melhor = a; }
    if (melhor) noParaAssunto.set(no, melhor);
  }

  const duracao = spec.duracao_min || null;
  const reserva = duracao ? Math.min(0.05 * duracao, 10) : 0;
  const max = disc.reduce((s, d) => s + d.n * d.peso * ((spec.pontuacao || {}).certa ?? 1), 0);
  return {
    id: spec.id, nome: spec.nome || spec.id, curto: spec.curto || spec.nome || spec.id,
    banca: normalizarBanca(spec.banca), spec, disc, assuntoPorId, noParaAssunto,
    total, max, duracao, passo: duracao && total ? (duracao - reserva) / total : null,
    pontuacao: { certa: 1, errada: 0, branco: 0, ...(spec.pontuacao || {}) },
  };
}

/**
 * As questões de cada assunto do edital para ESTE atleta treinar:
 *  - proprias: do próprio concurso, no formato da disciplina;
 *  - banca: de outros concursos da mesma banca e formato, num nó do edital (o estilo é o mesmo);
 *  - reserva: outra banca ou outro formato no mesmo assunto (só quando as outras acabam).
 * Devolve Map(assunto → {proprias, banca, reserva}) com índices do catálogo.
 */
export function montarPool(exame, catalogo) {
  const pool = new Map();
  for (const a of exame.assuntoPorId.keys()) pool.set(a, { proprias: [], banca: [], reserva: [] });
  for (let i = 0; i < catalogo.length; i++) {
    const q = catalogo[i];
    if (!treinavel(q)) continue;
    let a = null;
    let propria = false;
    if (q.c === exame.id && exame.assuntoPorId.has(q.a)) {
      a = q.a;
      propria = true;
    } else {
      const { no } = chaveDoItem(q);
      a = exame.noParaAssunto.get(no) || null;
    }
    if (!a) continue;
    const A = exame.assuntoPorId.get(a);
    const D = exame.disc[A.d];
    const formatoOk = q.tp === D.tipo;
    const p = pool.get(a);
    if (propria && formatoOk) p.proprias.push(i);
    else if (!propria && formatoOk && q.bn && q.bn === exame.banca) p.banca.push(i);
    else p.reserva.push(i);
  }
  return pool;
}

/** Fração dos pontos da prova em cada nó (para comparar concursos: o mesmo estudo serve para os dois?). */
export function pontosPorNo(exame) {
  const out = new Map();
  let tot = 0;
  for (const D of exame.disc) for (const A of D.assuntos) {
    for (const n of A.nos) {
      const v = A.w * n.peso;
      out.set(n.no, (out.get(n.no) || 0) + v);
      tot += v;
    }
  }
  if (tot > 0) for (const [k, v] of out) out.set(k, v / tot);
  return out;
}

/** Peso em comum de duas provas: Σ por nó de min(pa, pb). 1 = mesmo conteúdo com o mesmo peso. */
export function sobreposicao(a, b) {
  const pa = pontosPorNo(a);
  const pb = pontosPorNo(b);
  let s = 0;
  for (const [no, v] of pa) s += Math.min(v, pb.get(no) || 0);
  return s;
}
