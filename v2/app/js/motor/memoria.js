// Memória: FSRS-6 por questão + pendências.
//
// Toda questão respondida ganha um estado de memória (estabilidade S em dias, dificuldade D de 1
// a 10). Ele serve para duas coisas:
//  1. pesar a evidência de uma repetição (quem lembra a resposta não está provando que sabe);
//  2. agendar as PENDÊNCIAS: errou, deixou em branco, chutou, usou ajuda ou acertou na dúvida →
//     a mesma questão volta até ser acertada com "Sei", sem ajuda, num dia de calendário
//     posterior ao último tropeço. Acertar na dúvida uma pendência = "quase" (continua).
// O que você já sabe não vira fila de revisão: o tutor serve questões NOVAS dos assuntos que
// esfriam (recuperação variada rende mais que repetir o mesmo enunciado).

import { DIA, clamp, diaLocal, amanha } from "./num.js";

export const W = [0.212, 1.2931, 2.3065, 8.2956, 6.4133, 0.8334, 3.0194, 0.001, 1.8722, 0.1666, 0.796,
  1.4835, 0.0614, 0.2629, 1.6483, 0.6014, 1.8729, 0.5425, 0.0912, 0.0658, 0.1542];
const DECAY = W[20];
const F = Math.pow(0.9, 1 / -DECAY) - 1;
export const S_MIN = 0.001, S_MAX = 36500;
export const RETENCAO = 0.9, RETENCAO_ERRO_CERTEZA = 0.95;

/** Chance de lembrar depois de `dias` com estabilidade s. */
export const retencaoEm = (s, dias) => Math.pow(1 + (F * Math.max(0, dias)) / s, -DECAY);
/** Dias até a chance de lembrar cair para r. */
export const intervalo = (s, r) => (s / F) * (Math.pow(r, -1 / DECAY) - 1);
const d0 = (g) => clamp(W[4] - Math.exp(W[5] * (g - 1)) + 1, 1, 10);

/** Nota FSRS da tentativa: 1 errou/branco/ajuda · 2 acertou no chute · 3 na dúvida · 4 com certeza. */
export function nota(a) {
  if (!a.y || a.branco || a.ajuda) return 1;
  if (a.certeza === "chutei" || a.rapido) return 2;
  if (a.certeza === "acho") return 3;
  return 4;
}

/** Um passo do FSRS-6. st = {s, d, ult} ou null (primeira vez). */
export function passo(st, g, t) {
  if (!st) return { s: clamp(W[g - 1], S_MIN, S_MAX), d: d0(g) };
  const dias = Math.max(0, (t - st.ult) / DIA);
  const r = retencaoEm(st.s, dias);
  let s;
  if (dias < 1) {
    let f = Math.exp(W[17] * (g - 3 + W[18])) * Math.pow(st.s, -W[19]);
    if (g >= 3) f = Math.max(1, f);
    s = st.s * f;
  } else if (g === 1) {
    s = Math.min(W[11] * Math.pow(st.d, -W[12]) * (Math.pow(st.s + 1, W[13]) - 1) * Math.exp(W[14] * (1 - r)),
      st.s / Math.exp(W[17] * W[18]));
  } else {
    const bonus = g === 2 ? W[15] : g === 4 ? W[16] : 1;
    s = st.s * (1 + Math.exp(W[8]) * (11 - st.d) * Math.pow(st.s, -W[9]) * (Math.exp(W[10] * (1 - r)) - 1) * bonus);
  }
  const d1 = st.d + (-W[6] * (g - 3) * (10 - st.d)) / 9;
  return { s: clamp(s, S_MIN, S_MAX), d: clamp(W[7] * d0(4) + (1 - W[7]) * d1, 1, 10) };
}

export const novaMemoria = () => new Map();

/** Chance de o atleta lembrar a resposta desta questão em t (0 se nunca viu). */
export function retencao(mem, id, t) {
  const st = mem.get(id);
  return st ? retencaoEm(st.s, (t - st.ult) / DIA) : 0;
}

/** Motivo da pendência numa tentativa (null = acertou com certeza, sem ajuda). */
export function causa(a) {
  if (a.branco) return "branco";
  if (!a.y) return a.certeza === "sei" ? "erro-certeza" : "erro";
  if (a.ajuda) return "ajuda";
  if (a.certeza === "chutei" || a.rapido) return "chute";
  if (a.certeza === "acho") return "duvida";
  return null;
}
const FORCA = { "erro-certeza": 5, erro: 4, branco: 4, ajuda: 3, chute: 2, duvida: 1, quase: 1 };

/**
 * Registra uma tentativa. a = {t, y, branco, certeza, ajuda, rapido}; dataProva (ms) opcional.
 * Devolve o novo estado (também gravado em mem).
 */
export function registrar(mem, id, a, dataProva = null) {
  const st = mem.get(id) || null;
  const g = nota(a);
  const nv = passo(st, g, a.t);
  const c = causa(a);
  const dia = diaLocal(a.t);
  const out = { s: nv.s, d: nv.d, ult: a.t, n: (st?.n || 0) + 1, pend: false, causa: null, forte: st?.forte || null, diaTropeco: st?.diaTropeco || 0, vence: null, desde: st?.desde || null };
  if (c) {
    out.pend = true;
    out.causa = st?.pend && c === "duvida" ? "quase" : c;
    if (!out.forte || FORCA[c] > FORCA[out.forte]) out.forte = c;
    out.diaTropeco = dia;
    out.desde = st?.pend ? st.desde : a.t;
  } else if (st?.pend && dia <= st.diaTropeco) {
    // acertou com certeza no mesmo dia do tropeço: ainda não prova memória de longo prazo
    out.pend = true;
    out.causa = "quase";
  } else {
    out.forte = null;
    out.desde = null;
  }
  if (out.pend) {
    const r = out.forte === "erro-certeza" ? RETENCAO_ERRO_CERTEZA : RETENCAO;
    let v = a.t + intervalo(out.s, r) * DIA;
    v = Math.max(v, amanha(a.t));
    if (dataProva && a.t < dataProva - 2 * DIA && v > dataProva - 2 * DIA) v = Math.max(amanha(a.t), dataProva - 2 * DIA);
    out.vence = v;
  }
  mem.set(id, out);
  return out;
}

/**
 * Pendências vencidas em t, na ordem do tutor: erro com certeza primeiro (conceito errado
 * instalado), depois a mais esquecida (menor chance de lembrar).
 */
export function vencidas(mem, t) {
  const out = [];
  for (const [id, st] of mem) {
    if (!st.pend || st.vence > t) continue;
    out.push({ id, st, r: retencaoEm(st.s, (t - st.ult) / DIA) });
  }
  out.sort((a, b) => (b.st.forte === "erro-certeza") - (a.st.forte === "erro-certeza") || a.r - b.r);
  return out;
}

/**
 * Quantas pendências vencem em cada um dos próximos `dias` dias (para o plano).
 * `aceita(id)` filtra (as do concurso escolhido); sem ele, conta todas.
 */
export function agenda(mem, t, dias = 7, aceita = null) {
  const out = new Array(dias).fill(0);
  let abertas = 0;
  const fim0 = amanha(t);
  for (const [id, st] of mem) {
    if (!st.pend || (aceita && !aceita(id))) continue;
    abertas++;
    const i = st.vence <= t ? 0 : Math.floor((st.vence - fim0) / DIA) + 1;
    if (i < dias) out[Math.max(0, i)]++;
  }
  return { abertas, porDia: out };
}
