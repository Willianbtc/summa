// Números: funções puras usadas por todo o motor (sem DOM, sem E/S; roda no navegador,
// no Worker e nos testes do Node).

export const DIA = 86400000;
export const HORA = 3600000;

export const clamp = (x, a, b) => (x < a ? a : x > b ? b : x);
export const sig = (x) => 1 / (1 + Math.exp(-x));

/** Φ(x): chance de uma normal padrão ficar abaixo de x (erfc de Chebyshev, erro relativo < 1,2e−7). */
export function fi(x) {
  const z = Math.abs(x) / Math.SQRT2;
  const t = 1 / (1 + 0.5 * z);
  const r = t * Math.exp(-z * z - 1.26551223 + t * (1.00002368 + t * (0.37409196 + t * (0.09678418 + t * (-0.18628806 +
    t * (0.27886807 + t * (-1.13520398 + t * (1.48851587 + t * (-0.82215223 + t * 0.17087277)))))))));
  return x >= 0 ? 1 - r / 2 : r / 2;
}

/** E[σ(X)] com X ~ N(m, v): aproximação probit de MacKay. Probabilidade que já carrega a incerteza. */
export const sigInt = (m, v) => sig(m / Math.sqrt(1 + (Math.PI * v) / 8));

/** Chance de acertar no acaso: 1/k na múltipla escolha, ½ no certo/errado, 0 na discursiva. */
export function acaso(tipo, k) {
  if (tipo === "ce") return 0.5;
  if (tipo === "disc" || tipo === "red") return 0;
  return 1 / Math.max(2, k || 5);
}

export function mediana(xs) {
  if (!xs.length) return null;
  const a = [...xs].sort((x, y) => x - y);
  const m = a.length >> 1;
  return a.length % 2 ? a[m] : (a[m - 1] + a[m]) / 2;
}

/** Quantil de uma lista JÁ ordenada. */
export function quantil(ordenada, q) {
  if (!ordenada.length) return null;
  const i = clamp(q, 0, 1) * (ordenada.length - 1);
  const lo = Math.floor(i);
  const hi = Math.ceil(i);
  return ordenada[lo] + (ordenada[hi] - ordenada[lo]) * (i - lo);
}

/** Dia de calendário LOCAL como número AAAAMMDD (o dia acaba à meia-noite de quem estuda). */
export function diaLocal(t) {
  const d = new Date(t);
  return d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate();
}

/** Começo (meia-noite local) do dia seguinte a t. */
export function amanha(t) {
  const d = new Date(t);
  d.setHours(24, 0, 0, 0);
  return d.getTime();
}

/** Meia-noite local do dia de t. */
export function inicioDoDia(t) {
  const d = new Date(t);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** Hash FNV-1a de 32 bits (mesmo algoritmo do gerador de conteúdo). */
export function fnv1a(s) {
  let h = 0x811c9dc5;
  const b = new TextEncoder().encode(s);
  for (let i = 0; i < b.length; i++) {
    h ^= b[i];
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h >>> 0;
}

/**
 * Gerador de números aleatórios com semente (sfc32): reproduzível, rápido, bom o bastante para
 * Monte Carlo. A mesma semente dá a mesma sequência (números aleatórios comuns entre cenários).
 */
export function rng(semente = 1) {
  let a = 0x9e3779b9, b = 0x243f6a88, c = 0xb7e15162, d = semente >>> 0;
  const u = () => {
    a >>>= 0; b >>>= 0; c >>>= 0; d >>>= 0;
    let t = (a + b) | 0;
    a = b ^ (b >>> 9);
    b = (c + (c << 3)) | 0;
    c = (c << 21) | (c >>> 11);
    d = (d + 1) | 0;
    t = (t + d) | 0;
    c = (c + t) | 0;
    return (t >>> 0) / 4294967296;
  };
  for (let i = 0; i < 15; i++) u();
  let guardado = null;
  const n = () => {
    if (guardado !== null) {
      const g = guardado;
      guardado = null;
      return g;
    }
    let x, y, s;
    do {
      x = 2 * u() - 1;
      y = 2 * u() - 1;
      s = x * x + y * y;
    } while (s >= 1 || s === 0);
    const f = Math.sqrt((-2 * Math.log(s)) / s);
    guardado = y * f;
    return x * f;
  };
  // Gama(k, 1): Marsaglia & Tsang; k < 1 pelo truque de elevar a 1/k
  const gama = (k) => {
    if (k < 1) return gama(k + 1) * Math.pow(u() || 1e-12, 1 / k);
    const d2 = k - 1 / 3;
    const c2 = 1 / Math.sqrt(9 * d2);
    for (;;) {
      let x, v;
      do {
        x = n();
        v = 1 + c2 * x;
      } while (v <= 0);
      v = v * v * v;
      const uu = u();
      if (uu < 1 - 0.0331 * x * x * x * x) return d2 * v;
      if (Math.log(uu) < 0.5 * x * x + d2 * (1 - v + Math.log(v))) return d2 * v;
    }
  };
  /** Proporções que somam 1, em torno de `media`, com concentração `kappa` (Dirichlet). */
  const dirichlet = (media, kappa, saida) => {
    let soma = 0;
    for (let i = 0; i < media.length; i++) {
      const g = media[i] > 0 ? gama(media[i] * kappa) : 0;
      saida[i] = g;
      soma += g;
    }
    if (soma <= 0) {
      for (let i = 0; i < media.length; i++) saida[i] = media[i];
      return saida;
    }
    for (let i = 0; i < media.length; i++) saida[i] /= soma;
    return saida;
  };
  /** Índice sorteado por pesos acumulados (lista crescente que termina na soma). */
  const sortear = (acumulados) => {
    const alvo = u() * acumulados[acumulados.length - 1];
    let lo = 0, hi = acumulados.length - 1;
    while (lo < hi) {
      const m = (lo + hi) >> 1;
      if (acumulados[m] < alvo) lo = m + 1;
      else hi = m;
    }
    return lo;
  };
  return { u, n, gama, dirichlet, sortear };
}

/** Acumulados de uma lista de pesos (para `sortear`). */
export function acumular(pesos) {
  const out = new Float64Array(pesos.length);
  let s = 0;
  for (let i = 0; i < pesos.length; i++) {
    s += Math.max(0, pesos[i]);
    out[i] = s;
  }
  return out;
}

/** Id de evento ordenável no tempo e único entre aparelhos: base36 do instante + 8 sorteados. */
export function novoId(t = Date.now()) {
  const r = (typeof crypto !== "undefined" && crypto.getRandomValues)
    ? Array.from(crypto.getRandomValues(new Uint8Array(5)), (x) => x.toString(36).padStart(2, "0")).join("").slice(0, 8)
    : Math.random().toString(36).slice(2, 10);
  return t.toString(36).padStart(9, "0") + "-" + r;
}
