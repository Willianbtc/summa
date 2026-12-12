// Medida: quanto o atleta sabe, com a incerteza honesta.
//
// Um único modelo (na 1.x eram dois: "conhecimento" e "ranqueado"). Toda resposta é evidência,
// pesada pela informação que carrega (quem decide o peso é o replay.js):
//   1ª vez numa questão: peso 1 (acerto com "Acho" 0,7; com "Chutei" 0,25);
//   questão repetida: peso 0,5·(1 − R), R = chance de lembrar a resposta (memoria.js);
//   resposta rápida demais para ter lido: vale como chute;  com ajuda (IA, colega): ×0,3.
// Nada a proteger, nada a descartar: errar é dado, não punição.
//
// Habilidade numa questão do nó a, disciplina-mãe r:  θ = g + d_r + a_n
//   g ~ N(0, 1)       habilidade geral (o "estudante")
//   d_r ~ N(0, 0,30)  desvio da disciplina (Português, Matemática…)
//   a_n ~ N(0, 0,45)  desvio do assunto/nó da taxonomia (crase, juros compostos…)
// Chance de acertar (TRI 3PL): P = c + (1 − c)·σ(θ − b), c = acaso (1/k ou ½), b = dificuldade.
// Atualização: filtro de Kalman estendido em cada resposta (diagonal: as camadas guardam média e
// variância próprias). Sem prática a variância cresce (Q por dia) e o específico volta à média
// (meia-vida de 150 dias): o número envelhece com honestidade.
// Detector de surpresa: se o nó erra (ou acerta) seguidamente além do previsto, a variância sobe
// e o modelo reaprende rápido (quem estudou o assunto ontem não espera 40 questões para subir).

import { DIA, clamp, sig, sigInt } from "./num.js";

export const P = {
  MU0: 0, V0: 1.0, VD: 0.30, VA: 0.45,
  QG: 0.0004, QD: 0.001, QA: 0.003,
  MEIA_VIDA: 150,
  VMIN: 0.004,
  W_ACERTO: { sei: 1.0, acho: 0.7, chutei: 0.25 },
  W_BRANCO: 0.7,
  VB: 0.35,
  ALFA: 0.08, LIMIAR: 2, Q_SURPRESA: 0.01, V_SURPRESA_MAX: 0.5,
};
const SD0 = Math.sqrt(P.ALFA / (2 - P.ALFA));

export function novoEstado() {
  return { camadas: new Map(), surpresa: new Map(), audit: novaAuditoria(), n: 0, peso: 0 };
}

function prior(tipo) {
  return tipo === "g" ? [P.MU0, P.V0, P.QG] : tipo === "r" ? [0, P.VD, P.QD] : [0, P.VA, P.QA];
}

function envelhecido(c, tipo, t) {
  const [m0, v0, q] = prior(tipo);
  const dt = Math.max(0, (t - c.t) / DIA);
  if (dt === 0) return [c.m, c.v];
  const v = c.v >= v0 ? c.v : Math.min(v0, c.v + q * dt);
  const m = tipo === "g" ? c.m : m0 + (c.m - m0) * Math.pow(2, -dt / P.MEIA_VIDA);
  return [m, v];
}

/** Camada para escrever (envelhece até t). */
function obter(est, chave, t) {
  let c = est.camadas.get(chave);
  if (!c) {
    const [m, v] = prior(chave[0]);
    c = { m, v, t };
    est.camadas.set(chave, c);
    return c;
  }
  if (t > c.t) {
    const [m, v] = envelhecido(c, chave[0], t);
    c.m = m; c.v = v; c.t = t;
  }
  return c;
}

/** Camada para ler (não altera o estado). */
export function ler(est, chave, t) {
  const c = est.camadas.get(chave);
  if (!c) { const [m, v] = prior(chave[0]); return { m, v }; }
  const [m, v] = envelhecido(c, chave[0], t);
  return { m, v };
}

export const chaveG = "g";
export const chaveR = (raiz) => "r" + raiz;
export const chaveN = (no) => "n" + no;

/** θ de um nó: soma das três camadas (independentes). */
export function theta(est, no, raiz, t) {
  const g = ler(est, chaveG, t), r = ler(est, chaveR(raiz), t), a = ler(est, chaveN(no), t);
  return { m: g.m + r.m + a.m, v: g.v + r.v + a.v };
}

/** Chance de acertar uma questão de dificuldade b (já com a incerteza do θ e do b). */
export const pAcerto = (th, b, c, vb = P.VB) => c + (1 - c) * sigInt(th.m - b, th.v + vb);

/** Domínio de um nó numa questão média (b = 0, sem acaso): o "quanto sei" de 0 a 1. */
export function dominio(est, no, raiz, t) {
  const th = theta(est, no, raiz, t);
  return { p: sigInt(th.m, th.v), m: th.m, sd: Math.sqrt(th.v) };
}

/** Chance numa questão típica do assunto do edital (dificuldade e dispersão do banco nele). */
export function pAssunto(est, exame, A, t, delta = 0) {
  const D = exame.disc[A.d];
  const ve = P.VB + A.banco.sd * A.banco.sd;
  let p = 0;
  for (const n of A.nos) {
    const th = theta(est, n.no, n.raiz, t);
    p += n.peso * (D.c + (1 - D.c) * sigInt(th.m + delta - A.banco.m, th.v + ve));
  }
  return p;
}

/** Incerteza (desvio) do θ no assunto: média ponderada dos nós. */
export function sdAssunto(est, A, t) {
  let s = 0;
  for (const n of A.nos) s += n.peso * Math.sqrt(theta(est, n.no, n.raiz, t).v);
  return s;
}

/**
 * Uma resposta entra no modelo.
 * o = { no, raiz, b, c, y (1 acertou / 0 não), w (peso), t, foco, auditar }
 *  foco: questões escolhidas pelo atleta numa matéria não mexem na habilidade geral (seleção enviesada).
 *  auditar: a previsão feita ANTES desta resposta entra na auditoria (só questões inéditas).
 * Devolve a chance que o modelo dava antes da resposta.
 */
export function atualizar(est, o) {
  const G = obter(est, chaveG, o.t), R = obter(est, chaveR(o.raiz), o.t), A = obter(est, chaveN(o.no), o.t);
  const V = G.v + R.v + A.v;
  const kap = 1 / Math.sqrt(1 + (Math.PI * (V + P.VB)) / 8);
  const s = sig((G.m + R.m + A.m - o.b) * kap);
  const p = clamp(o.c + (1 - o.c) * s, 1e-4, 1 - 1e-4);
  if (o.auditar) registrarAuditoria(est.audit, p, o.y);
  const w = Math.max(0, o.w);
  if (w <= 0) return p;
  const h = (1 - o.c) * s * (1 - s) * kap;
  const S = h * h * V + (p * (1 - p)) / w;
  const e = o.y - p;
  const alvo = o.foco ? [R, A] : [G, R, A];
  for (const c of alvo) {
    const k = (c.v * h) / S;
    c.m += k * e;
    c.v = Math.max(P.VMIN, c.v - k * k * S);
  }
  // surpresa: média móvel do resíduo padronizado do nó
  const z = e / Math.sqrt(p * (1 - p));
  const a = P.ALFA * Math.min(1, w);
  let ew = (1 - a) * (est.surpresa.get(o.no) || 0) + a * z;
  if (Math.abs(ew) > P.LIMIAR * SD0 && A.v < P.V_SURPRESA_MAX) A.v = Math.min(P.V_SURPRESA_MAX, A.v + P.Q_SURPRESA);
  est.surpresa.set(o.no, ew);
  est.n++;
  est.peso += w;
  return p;
}

// ---------- auditoria: o modelo prevê antes de saber a resposta, e a conta é pública ----------

function novaAuditoria() {
  return { n: 0, brier: 0, base: 0, logloss: 0, somaY: 0, bins: Array.from({ length: 10 }, () => [0, 0, 0]) };
}

function registrarAuditoria(a, p, y) {
  // referência: a taxa de acerto do próprio atleta até aqui (quem não modela nada prevê isso)
  const pb = clamp((a.somaY + 1) / (a.n + 2), 0.02, 0.98);
  a.brier += (p - y) ** 2;
  a.base += (pb - y) ** 2;
  a.logloss -= y ? Math.log(p) : Math.log(1 - p);
  a.somaY += y;
  a.n++;
  const b = a.bins[Math.min(9, Math.floor(p * 10))];
  b[0]++; b[1] += p; b[2] += y;
}

/** Resumo da auditoria (Brier do modelo × Brier da taxa média; calibração em faixas). */
export function auditoria(est) {
  const a = est.audit;
  if (!a.n) return { n: 0 };
  return {
    n: a.n,
    brier: a.brier / a.n,
    base: a.base / a.n,
    ganho: a.base > 0 ? 1 - a.brier / a.base : 0,
    logloss: a.logloss / a.n,
    faixas: a.bins.map(([n, sp, sy], i) => ({ de: i / 10, ate: (i + 1) / 10, n, previsto: n ? sp / n : null, real: n ? sy / n : null })),
  };
}

/** Cópia profunda do estado (para "e se" sem mexer no original). */
export function clonar(est) {
  const camadas = new Map();
  for (const [k, c] of est.camadas) camadas.set(k, { ...c });
  return { camadas, surpresa: new Map(est.surpresa), audit: est.audit, n: est.n, peso: est.peso };
}
