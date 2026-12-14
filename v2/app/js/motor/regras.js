// Regras da banca e do edital. A correção de um simulado e o Monte Carlo usam AS MESMAS funções:
// o que a previsão simula é exatamente o que a correção aplica.
//
// Também aqui as duas estratégias que dependem do atleta:
//  - onde a errada desconta (Cebraspe), responder ou deixar em branco, pela calibração da
//    certeza dele (com "Acho" ele acerta quanto? compensa marcar?);
//  - redação: nível estimado das notas que ele trouxe (o prior é 65% ± 15% da nota máxima).

import { DIA, clamp } from "./num.js";

export const FRACAO_PROVA_COMPLETA = 0.8;

export const R = {
  RED_PRIOR_MEDIA: 0.65, RED_PRIOR_SD: 0.15, RED_SD_OBS: 0.10, RED_SD_DIA: 0.07, RED_MEIA_VIDA: 45,
  CE_FREQ0: [0.15, 0.30, 0.55], CE_ACERTO0: [0.50, 0.65, 0.90], CE_FORCA0: 4, CE_MEDIDA: 30,
  META_Z: 1.2816,
};
export const NIVEIS = ["chutei", "acho", "sei"];

export function fmtNum(x) {
  if (x == null || !isFinite(x)) return "–";
  if (Math.abs(x - Math.round(x)) < 1e-9) return String(Math.round(x));
  return x.toFixed(2).replace(/0+$/, "").replace(".", ",");
}

/** Pontos de um item pela regra da banca. y: 1 certa, 0 errada, null branco. null = desconsiderar. */
export function pontuacaoItem(exame, y, anulada) {
  const p = exame.pontuacao;
  if (anulada) return exame.spec.anuladas === "desconsiderar" ? null : p.certa;
  if (y == null) return p.branco;
  return y >= 0.5 ? p.certa : p.errada;
}

const limite = (minimo, fracao, max) => (minimo != null ? minimo : fracao != null ? Math.round(fracao * max * 100) / 100 : 0);

export const novaParcial = () => ({ pontos: 0, max: 0, acertos: 0, erros: 0, brancos: 0, n: 0 });

/** Aplica pesos, blocos e eliminatórias. porDisc: {idDisc: Parcial}. */
export function avaliarRegras(exame, porDisc) {
  const spec = exame.spec;
  const discPorId = new Map(exame.disc.map((d) => [d.id, d]));
  const peso = (id) => discPorId.get(id)?.peso ?? 1;
  const nome = (id) => discPorId.get(id)?.nome ?? id;
  let pontos = 0, max = 0;
  for (const [id, x] of Object.entries(porDisc)) { pontos += x.pontos * peso(id); max += x.max * peso(id); }
  const soma = (ids) => ids.reduce(([p, m], id) => (porDisc[id] ? [p + porDisc[id].pontos * peso(id), m + porDisc[id].max * peso(id)] : [p, m]), [0, 0]);
  const motivos = [];
  const blocos = (spec.blocos || []).map((b) => {
    const [p, m] = soma(b.disciplinas || []);
    const minimo = limite(b.minimo, b.fracao, m);
    return { id: b.id, nome: b.nome || b.id, pontos: p, max: m, minimo, ok: m === 0 || p >= minimo - 1e-9 };
  });
  for (const b of blocos) if (!b.ok) motivos.push(`${b.nome} abaixo do mínimo (${fmtNum(b.pontos)} de ${fmtNum(b.minimo)})`);
  for (const r of spec.eliminatorias || []) {
    if (r.tipo === "zero") {
      for (const id of r.disciplinas || []) {
        const x = porDisc[id];
        if (x && x.max > 0 && x.pontos <= 0) motivos.push(`Zerou ${nome(id)}`);
      }
    } else if (r.tipo === "minimo_total") {
      const m = limite(r.minimo, r.fracao, max);
      if (pontos < m - 1e-9) motivos.push(`Total abaixo do mínimo (${fmtNum(pontos)} de ${fmtNum(m)})`);
    } else if (r.tipo === "minimo_disciplina" && r.disciplina) {
      const x = porDisc[r.disciplina];
      if (x && x.max > 0) {
        const m = limite(r.minimo, r.fracao, x.max);
        if (x.pontos < m - 1e-9) motivos.push(`${nome(r.disciplina)} abaixo do mínimo (${fmtNum(x.pontos)} de ${fmtNum(m)})`);
      }
    }
  }
  return { porDisc, pontos, max, blocos, motivos, aprovado: motivos.length === 0, redacao: null, pendente: false, final: pontos };
}

/** Redação: nota em pontos (null = ainda sem correção). Abaixo do mínimo elimina; soma se classifica. */
export function aplicarRedacao(exame, nota, notaRed) {
  const r = exame.spec.redacao;
  if (!r || !(r.pontos > 0)) return nota;
  const ok = notaRed == null ? null : notaRed >= (r.minimo || 0) - 1e-9;
  if (ok === false) nota.motivos.push(`Redação abaixo do mínimo (${fmtNum(notaRed)} de ${fmtNum(r.minimo)})`);
  nota.aprovado = nota.motivos.length === 0;
  nota.pendente = ok === null;
  nota.final = r.classifica ? nota.pontos + (notaRed || 0) : nota.pontos;
  nota.redacao = { nota: notaRed, pontos: r.pontos, minimo: r.minimo || 0, classifica: !!r.classifica, ok };
  return nota;
}

/** Corrige itens [{d (id disciplina), y (1/0/null), anulada}]. */
export function pontuar(exame, itens) {
  const porDisc = {};
  const certa = exame.pontuacao.certa;
  for (const it of itens) {
    const p = pontuacaoItem(exame, it.y, it.anulada);
    if (p == null) continue;
    const x = porDisc[it.d] || (porDisc[it.d] = novaParcial());
    x.n++; x.max += certa; x.pontos += p;
    if (it.anulada || (it.y != null && it.y >= 0.5)) x.acertos++;
    else if (it.y == null) x.brancos++;
    else x.erros++;
  }
  return avaliarRegras(exame, porDisc);
}

/** Só uma prova com ≥ 80% das questões do edital recebe o veredito (habilitado/eliminado). */
export const provaCompleta = (exame, n) => exame.total <= 0 || n + 1e-9 >= FRACAO_PROVA_COMPLETA * exame.total;

// ---------------------------------------------------------------- redação

/** obs = [{t, x (nota/máximo)}]. Média ponderada com o prior, notas antigas valem menos. */
export function estimarRedacao(obs, agora, spec) {
  const r = spec?.redacao || {};
  const m0 = r.prior_media ?? R.RED_PRIOR_MEDIA;
  const s0 = r.prior_sd ?? R.RED_PRIOR_SD;
  let prec = 1 / (s0 * s0);
  let soma = m0 * prec;
  const s2 = R.RED_SD_OBS ** 2;
  for (const o of obs) {
    const w = Math.pow(0.5, Math.max(0, (agora - o.t) / DIA) / R.RED_MEIA_VIDA);
    prec += w / s2;
    soma += (w * clamp(o.x, 0, 1)) / s2;
  }
  return { media: soma / prec, sd: Math.sqrt(1 / prec), n: obs.length, medida: obs.length > 0 };
}

// ---------------------------------------------------------------- certo/errado com desconto

/** Acerto a partir do qual marcar vale mais que deixar em branco (½ no Cebraspe). */
export function equilibrio(p) {
  const d = p.certa - p.errada;
  return d <= 0 ? 0 : clamp((p.branco - p.errada) / d, 0, 1);
}

/** resps = [{y, nivel 0 chutei/1 acho/2 sei}] das respostas inéditas no formato. */
export function calibrarCe(resps, p) {
  const n = [0, 0, 0], a = [0, 0, 0];
  for (const r of resps) { const k = Math.min(2, r.nivel); n[k]++; a[k] += r.y ? 1 : 0; }
  const tot = n[0] + n[1] + n[2];
  const f0 = R.CE_FORCA0;
  let ganho = 0;
  const niveis = [0, 1, 2].map((k) => {
    const acerto = (a[k] + f0 * R.CE_ACERTO0[k]) / (n[k] + f0);
    const freq = (n[k] + 3 * f0 * R.CE_FREQ0[k]) / (tot + 3 * f0);
    const valor = acerto * p.certa + (1 - acerto) * p.errada;
    const responder = valor > p.branco + 1e-12;
    if (!responder) ganho += freq * (p.branco - valor);
    return { nivel: NIVEIS[k], n: n[k], acertos: a[k], acerto, freq, responder };
  });
  return { niveis, n: tot, medida: tot >= R.CE_MEDIDA, equilibrio: equilibrio(p), ganhoPor100: 100 * ganho };
}

/**
 * Para o Monte Carlo: P(nível | sabe), P(nível | chuta) e a regra de marcar por nível.
 * Modelo "sabe ou chuta" (o mesmo do 3PL): quem sabe acerta; quem chuta acerta com chance c e
 * a certeza dele não separa o chute certo do errado. Toda resposta errada vem de chute, então
 * P(nível | chuta) ∝ freq·(1 − acerto); o que sobra de acerto acima de c é de quem sabe:
 * P(nível | sabe) ∝ freq·(acerto − c). Assim a nota esperada é a do 3PL e a certeza só mexe
 * na variância (D-070: com P(nível | acertaria) fixo, quem acerta 50% ganhava +0,11 por item).
 */
export function tabelasCe(cal, p, c = 0.5) {
  const norm = (v) => { const s = v.reduce((a, x) => a + x, 0); return s > 1e-12 ? v.map((x) => x / s) : null; };
  const freq = cal.niveis.map((nv) => nv.freq);
  const resp = cal.niveis.map((nv) => nv.acerto * p.certa + (1 - nv.acerto) * p.errada > p.branco + 1e-12);
  const chuta = norm(cal.niveis.map((nv) => nv.freq * (1 - nv.acerto))) || norm(freq);
  const sabe = norm(cal.niveis.map((nv) => nv.freq * Math.max(0, nv.acerto - c))) || chuta.slice();
  return { sabe, chuta, resp };
}

// ---------------------------------------------------------------- meta e ritmo

/** Meta conservadora: o corte provável MAIS a incerteza dele (quantil de 90%). */
export function meta(exame, max) {
  const cl = exame.spec.classificacao || {};
  const z = R.META_Z;
  const c0 = cl.corte ?? 0.5;
  const prim = cl.primeiro ?? 0.9;
  const corte = c0 + z * (cl.corte_sd ?? 0.05);
  const imed0 = cl.imediatas ?? c0 + 0.6 * (prim - c0);
  const imed = imed0 + z * (cl.imediatas_sd ?? cl.corte_sd ?? 0.05);
  const r = (x) => Math.round(clamp(x, 0, 1) * max * 100) / 100;
  let portao = null;
  if (cl.portao) {
    const mb = maxDoBloco(exame, cl.portao.bloco);
    if (mb) portao = { nome: cl.portao.nome || `Portão: ${cl.portao.bloco}`, bloco: cl.portao.bloco,
      pontos: Math.round(clamp(cl.portao.corte + z * (cl.portao.corte_sd ?? 0.05), 0, 1) * mb * 100) / 100, max: mb };
  }
  return { aprovacao: r(corte), imediatas: r(Math.max(imed, corte)), primeiro: r(prim), max, portao, redacaoMinimo: exame.spec.redacao?.minimo ?? null };
}

export function maxDoBloco(exame, bloco) {
  const b = (exame.spec.blocos || []).find((x) => x.id === bloco);
  if (!b) return null;
  return exame.disc.filter((d) => (b.disciplinas || []).includes(d.id)).reduce((s, d) => s + d.n * d.peso * exame.pontuacao.certa, 0);
}

/** Situação do ritmo: mediana do tempo por questão contra o orçamento da prova. */
export function situacaoRitmo(medianaS, orcamentoS, n) {
  if (n < 5 || !(orcamentoS > 0)) return "pouco";
  if (medianaS <= 0.9 * orcamentoS) return "folga";
  if (medianaS <= 1.15 * orcamentoS) return "no-limite";
  return "lento";
}
