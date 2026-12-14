// Previsão: Monte Carlo do edital. "Se a prova fosse hoje" e "no dia da prova, mantendo o ritmo".
//
// Sorteia milhares de provas pelo edital: a composição de cada disciplina (Dirichlet em torno da
// incidência; banca pouco conhecida → previsão mais larga), o assunto e o nó de cada questão, a
// dificuldade do item e da prova inteira, a habilidade dentro da incerteza (camada por camada),
// a resposta (sabe, acerta no acaso, marca ou deixa em branco pela regra da banca e pela
// calibração do atleta) e as regras eliminatórias; depois compara com a nota de corte, a das
// vagas imediatas e a do 1º lugar (estimadas na spec, com incerteza), com redação e portão.
//
// Cada prova simulada consome SEMPRE os mesmos sorteios, aconteça o que acontecer: o valor do
// ponto compara cenários com números aleatórios comuns (diferenças com pouco ruído).

import { clamp, sig, rng, fi } from "./num.js";
import { ler, chaveG, chaveR, chaveN, pAssunto } from "./medida.js";
import { avaliarRegras, aplicarRedacao, novaParcial, R, tabelasCe, calibrarCe, meta, estimarRedacao } from "./regras.js";

/**
 * Entrada compacta (objetos simples: vai para o Worker por postMessage).
 * Também serve como "exame" para as funções de regras.js (tem spec, disc, pontuacao, total).
 */
export function entradaDaPrevisao(est, exame, t, extras = {}) {
  const idx = new Map(), lm = [], lv = [];
  const camada = (k) => {
    let i = idx.get(k);
    if (i == null) {
      const c = ler(est, k, t);
      i = lm.length;
      idx.set(k, i);
      lm.push(c.m);
      lv.push(c.v);
    }
    return i;
  };
  camada(chaveG);
  const assuntos = [];
  const disc = exame.disc.map((D) => {
    const ids = [];
    for (const A of D.assuntos) {
      ids.push(assuntos.length);
      assuntos.push({ id: A.id, nome: A.nome, d: D.idx, p: A.p, w: A.w, bm: A.banco.m, bsd: A.banco.sd,
        nos: A.nos.map((n) => [camada(chaveR(n.raiz)), camada(chaveN(n.no)), n.peso]) });
    }
    return { id: D.id, nome: D.nome, idx: D.idx, n: D.n, peso: D.peso, c: D.c, tipo: D.tipo, k: D.k, kappa: D.kappa, assuntos: ids };
  });
  return { id: exame.id, spec: exame.spec, pontuacao: exame.pontuacao, total: exame.total, max: exame.max, disc, assuntos, lm, lv,
    redacao: extras.redacao || null, calib: extras.calib || null };
}

function sortearAc(ac, u) {
  const alvo = u * ac[ac.length - 1];
  let lo = 0, hi = ac.length - 1;
  while (lo < hi) {
    const m = (lo + hi) >> 1;
    if (ac[m] < alvo) lo = m + 1;
    else hi = m;
  }
  return lo;
}
const nivel = (tab, u) => (u < tab[0] ? 0 : u < tab[0] + tab[1] ? 1 : 2);

/**
 * o = { n, semente, ajuste (Float64Array por assunto, logits), ajusteGlobal, sdExtra, ajusteRedacao, marginal }
 * marginal: também mede, nas MESMAS provas sorteadas, quanto vale uma questão a mais em cada
 * disciplina (ver valorDoPonto). Não muda nenhum outro número da previsão.
 */
export function prever(E, o = {}) {
  const n = Math.max(1, o.n || 4000);
  const semente = (o.semente ?? 7) >>> 0;
  const ajA = o.ajuste || null;
  const ajG = o.ajusteGlobal || 0;
  const sdX = o.sdExtra || 0;
  const pt = E.pontuacao;
  const cls = E.spec.classificacao || {};
  const penaliza = pt.errada < 0;
  const nd = E.disc.length;
  const medias = E.disc.map((D) => Float64Array.from(D.assuntos.map((ai) => E.assuntos[ai].p)));
  const comp = E.disc.map((D) => new Float64Array(D.assuntos.length));
  const acum = E.disc.map((D) => new Float64Array(D.assuntos.length));
  const nosAc = E.assuntos.map((A) => { let s = 0; return Float64Array.from(A.nos.map((x) => (s += x[2]))); });
  const cal = E.calib || calibrarCe([], pt);
  const tabs = E.disc.map((D) => tabelasCe(cal, pt, D.c));
  const red = E.spec.redacao && E.spec.redacao.pontos > 0 ? E.spec.redacao : null;
  const estRed = E.redacao || estimarRedacao([], 0, E.spec);
  const ajRed = o.ajusteRedacao || 0;
  const portao = cls.portao || null;
  const corte0 = cls.corte ?? 0.5, prim0 = cls.primeiro ?? 0.9;
  const fImed = cls.imediatas ?? corte0 + 0.6 * (prim0 - corte0);
  const sdCorte = cls.corte_sd ?? 0.05, sdPrim = cls.primeiro_sd ?? 0.03, sdImed = cls.imediatas_sd ?? cls.corte_sd ?? 0.05;
  const chuta = E.disc.map((D) => !penaliza && D.c * pt.certa + (1 - D.c) * pt.errada > pt.branco + 1e-9);
  const L = E.lm.length;
  const th = new Float64Array(L);
  const sdL = Float64Array.from(E.lv, (v) => Math.sqrt(v));
  const sdG = Math.sqrt(E.lv[0] + sdX * sdX);
  const r = rng(semente);
  const notas = new Float64Array(n);
  let soma = 0, soma2 = 0, aprov = 0, imd = 0, prim = 0, elim = 0, barr = 0, gab = 0, redOk = 0, redSoma = 0, maxTotal = 0;
  const elimPor = new Map();
  const discSoma = new Float64Array(nd);
  const discMax = new Float64Array(nd);
  let maxBlocoPortao = null;
  const marginal = !!o.marginal;
  const mgU = new Float64Array(nd), mgP = new Float64Array(nd);
  const sdPortao = portao ? portao.corte_sd ?? 0.05 : 0;
  // Utilidade de uma prova já respondida, com a incerteza dos cortes integrada (Φ) em vez de
  // sorteada: classificar + 1º lugar + 0,01·pontos/máximo, a mesma de utilidade().
  const uSuave = (res, maxC) => {
    const f = res.final / maxC;
    if (!res.aprovado) return 0.01 * f;
    let pp = 1;
    if (portao) {
      const b = res.blocos.find((x) => x.id === portao.bloco && x.max > 0);
      if (b) pp = fi((b.pontos / b.max - portao.corte) / sdPortao);
    }
    return pp * (fi((f - corte0) / sdCorte) + fi((f - prim0) / sdPrim)) + 0.01 * f;
  };

  for (let k = 0; k < n; k++) {
    const rc = rng((Math.imul(semente ^ 0x9e3779b9, 2654435761) + Math.imul(k + 1, 40503)) >>> 0);
    for (let di = 0; di < nd; di++) {
      rc.dirichlet(medias[di], E.disc[di].kappa, comp[di]);
      let s = 0;
      for (let j = 0; j < comp[di].length; j++) { s += comp[di][j]; acum[di][j] = s; }
    }
    th[0] = E.lm[0] + ajG + sdG * r.n();
    for (let i = 1; i < L; i++) th[i] = E.lm[i] + sdL[i] * r.n();
    const delta = (E.spec.ajuste_dificuldade || 0) + 0.25 * r.n();
    const zC = r.n(), zP = r.n(), zI = r.n(), zG = r.n(), zR = r.n(), zD = r.n();
    const pd = {};
    for (let di = 0; di < nd; di++) {
      const D = E.disc[di];
      const x = novaParcial();
      if (!D.assuntos.length) { pd[D.id] = x; continue; }
      for (let q = 0; q < D.n; q++) {
        const ai = D.assuntos[sortearAc(acum[di], r.u())];
        const A = E.assuntos[ai];
        const nd2 = A.nos[sortearAc(nosAc[ai], r.u())];
        const b = A.bm + A.bsd * r.n() + delta;
        const sabe = r.u() < sig(th[0] + th[nd2[0]] + th[nd2[1]] + (ajA ? ajA[ai] : 0) - b);
        const u2 = r.u(), u3 = r.u();
        x.n++;
        x.max += pt.certa;
        const acerta = sabe || u3 < D.c;
        const marca = penaliza ? tabs[di].resp[nivel(sabe ? tabs[di].sabe : tabs[di].chuta, u2)] : sabe || chuta[di];
        if (!marca) { x.pontos += pt.branco; x.brancos++; }
        else if (acerta) { x.pontos += pt.certa; x.acertos++; }
        else { x.pontos += pt.errada; x.erros++; }
      }
      pd[D.id] = x;
      discSoma[di] += x.pontos * D.peso;
      discMax[di] = x.max * D.peso;
    }
    let notaRed = null;
    if (red) {
      const niv = estRed.media + ajRed + estRed.sd * zR;
      notaRed = clamp(niv + R.RED_SD_DIA * zD, 0, 1) * red.pontos;
      redSoma += notaRed;
      if (notaRed >= (red.minimo || 0) - 1e-9) redOk++;
    }
    const avaliar = (p) => (red ? aplicarRedacao(E, avaliarRegras(E, p), notaRed) : avaliarRegras(E, p));
    const res = avaliar(pd);
    const maxClass = res.max + (red && red.classifica ? red.pontos : 0);
    if (marginal) {
      // Uma questão errada (ou em branco) da disciplina vira certa, nesta mesma prova: o que muda?
      // Zerou a disciplina? Agora não zera. Ficou 1 ponto abaixo do mínimo do bloco? Passa.
      // Peso da prova = questões perdidas nela (estudar a disciplina recupera mais onde se perdeu mais).
      const u0 = uSuave(res, maxClass);
      for (let di = 0; di < nd; di++) {
        const D = E.disc[di];
        const x = pd[D.id];
        const perdidas = x.erros + x.brancos;
        if (!perdidas) continue;
        const ganho = x.erros ? pt.certa - pt.errada : pt.certa - pt.branco;
        if (!(ganho > 0)) continue;
        const y = { ...x, pontos: x.pontos + ganho, acertos: x.acertos + 1,
          erros: x.erros ? x.erros - 1 : 0, brancos: x.erros ? x.brancos : x.brancos - 1 };
        mgU[di] += perdidas * (uSuave(avaliar({ ...pd, [D.id]: y }), maxClass) - u0);
        mgP[di] += perdidas * ganho * D.peso;
      }
    }
    maxTotal = maxClass;
    notas[k] = res.final;
    soma += res.final;
    soma2 += res.final * res.final;
    if (res.max > 0 && res.pontos >= res.max - 1e-9) gab++;
    if (!res.aprovado) {
      elim++;
      for (const m of res.motivos) {
        const ch = m.split(" (")[0];
        elimPor.set(ch, (elimPor.get(ch) || 0) + 1);
      }
      continue;
    }
    if (portao) {
      const b = res.blocos.find((x) => x.id === portao.bloco && x.max > 0);
      if (b) {
        maxBlocoPortao = b.max;
        if (b.pontos < (portao.corte + (portao.corte_sd ?? 0.05) * zG) * b.max - 1e-9) { barr++; continue; }
      }
    }
    const corte = (corte0 + sdCorte * zC) * maxClass;
    const primeiro = (prim0 + sdPrim * zP) * maxClass;
    const imed = Math.max(corte, (fImed + sdImed * zI) * maxClass);
    if (res.final >= corte) aprov++;
    if (res.final >= imed) imd++;
    if (res.final >= primeiro) prim++;
  }

  const ord = Float64Array.from(notas).sort();
  const q = (p) => ord[Math.min(n - 1, Math.round(p * (n - 1)))];
  const faixas = 24;
  const bins = new Array(faixas).fill(0);
  const lo = Math.min(0, ord[0]);
  const span = Math.max(1, maxTotal - lo);
  for (const x of ord) bins[Math.min(faixas - 1, Math.max(0, Math.floor(((x - lo) / span) * faixas)))]++;
  const media = soma / n;
  return {
    n, max: maxTotal, esperado: media, sd: Math.sqrt(Math.max(0, soma2 / n - media * media)),
    pClass: aprov / n, pImed: imd / n, pElim: elim / n, p1: prim / n, pMax: gab / n, pPortao: barr / n,
    quantis: { p10: q(0.1), p25: q(0.25), p50: q(0.5), p75: q(0.75), p90: q(0.9) },
    hist: { lo, span, bins },
    elimPor: [...elimPor.entries()].map(([motivo, c]) => ({ motivo, p: c / n })).sort((a, b) => b.p - a.p),
    porDisc: E.disc.map((D, i) => ({ id: D.id, nome: D.nome, media: discSoma[i] / n, max: discMax[i] })),
    corte: corte0 * maxTotal, primeiro: prim0 * maxTotal, imediatas: fImed * maxTotal,
    redacao: red ? { pOk: redOk / n, media: redSoma / n, sd: estRed.sd * red.pontos, minimo: red.minimo || 0, pontos: red.pontos, classifica: !!red.classifica, n: estRed.n, medida: estRed.medida } : null,
    meta: meta(E, maxTotal),
    maxBlocoPortao,
    marginal: marginal ? { dU: Array.from(mgU, (x) => x / n), dPts: Array.from(mgP, (x) => x / n) } : null,
  };
}

/** Utilidade de uma previsão para o tutor: classificar vale 1, o 1º lugar mais 1, e pontos desempatam. */
export const utilidade = (p) => p.pClass + p.p1 + (0.01 * p.esperado) / Math.max(1, p.max);

/**
 * Quanto vale um ponto a mais em cada disciplina, em utilidade. É assim que as regras do edital
 * chegam ao treino: disciplinas perto do zero eliminatório, do mínimo do bloco ou do corte valem
 * mais por ponto.
 *
 * Em cada prova sorteada, uma questão perdida na disciplina vira certa e mede-se a utilidade de
 * novo (regras inteiras, cortes integrados por Φ), com peso = questões perdidas ali. Antes (até
 * D-069) eram 9 Monte Carlo com +0,25 logit na disciplina: a diferença vinha de poucas provas que
 * cruzavam um corte sorteado e era quase só ruído (com 1.200 provas, a Matemática Financeira de um
 * iniciante no BB valia 0,27 ou 0,94 da maior conforme a semente).
 */
export function valorDoPonto(E, o = {}) {
  const n = o.n || 8000;
  const base = prever(E, { ...o, n, marginal: true });
  const u0 = utilidade(base);
  const piso = 0.01 / Math.max(1, base.max);
  const porDisc = E.disc.map((D, di) => {
    const dU = base.marginal.dU[di], dPts = base.marginal.dPts[di];
    return { id: D.id, dU, dPts, valor: dPts > 1e-9 ? Math.max(piso, dU / dPts) : piso };
  });
  return { base, u0, porDisc };
}

/** Pontos esperados (conta exata, sem sorteio): para a curva de evolução dia a dia. */
export function pontosEsperados(est, exame, t) {
  const pt = exame.pontuacao;
  const penaliza = pt.errada < 0;
  let total = 0;
  const porDisc = exame.disc.map((D) => {
    let pts = 0;
    for (const A of D.assuntos) {
      const p = pAssunto(est, exame, A, t);
      let ev;
      if (penaliza) {
        const s = clamp((p - D.c) / (1 - D.c), 0, 1);
        ev = s * pt.certa + (1 - s) * Math.max(pt.branco, D.c * pt.certa + (1 - D.c) * pt.errada);
      } else ev = p * pt.certa + (1 - p) * pt.errada;
      pts += A.esperadas * ev;
    }
    total += pts * D.peso;
    return { id: D.id, nome: D.nome, pontos: pts * D.peso, max: D.n * pt.certa * D.peso };
  });
  return { total, max: exame.max, porDisc };
}
