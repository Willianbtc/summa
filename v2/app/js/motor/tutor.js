// Tutor: um botão. Decide a próxima questão, o tamanho do bloco, a hora do simulado e da redação
// pelo critério único que importa: pontos na prova por minuto de estudo.
//
// Índice de um assunto do edital (por que estudar ISTO agora):
//   ganho  = melhor_k  esperadas·peso·fator·[P(θ + Γ(n, k)) − P(θ)] / k     pontos por questão
//   Γ(n,k) = 2,5·[(n+k)/(n+k+30) − n/(n+30)]                              curva de aprendizagem
//   índice = ganho × valor do ponto na disciplina (Monte Carlo: perto do mínimo vale mais)
//            × resfriamento (1 − 0,6·e^(−h/6), h = horas desde a última prática no assunto)
//            × exploração (1 + 0,8·max(0, sd − 0,35): onde o modelo sabe pouco, medir vale)
//            × 60 / minutos por questão                                   (por hora de estudo)
// A questão dentro do assunto: inédita, do próprio concurso, depois da mesma banca, depois as
// outras; entre as candidatas, uma das três com chance prevista mais perto de 70% (difícil o
// bastante para ensinar, fácil o bastante para não desanimar).
// Pendências vencidas entram intercaladas (no máximo metade do bloco; 2/3 se acumularam). Só as
// que servem ao concurso escolhido: a pendência de outro concurso dorme (não vence de novo nem
// some) e volta quando você voltar a ele ou quando o assunto dela também cair na prova atual.

import { DIA, HORA, clamp, acaso } from "./num.js";
import { theta, pAcerto, pAssunto, sdAssunto } from "./medida.js";
import { vencidas } from "./memoria.js";
import { chaveDoItem, treinavel } from "./spec.js";
import { praticaNo, minutosPorQuestao, dataDaProva, hoje, ultimoSimulado } from "./replay.js";

export const T = { G_MAX: 2.5, G_N0: 30, RESFRIAR: 0.6, RESFRIAR_H: 6, EXPLORA: 0.8, SD_REF: 0.35, ALVO_P: 0.7, BLOCO_MIN: 40 };
const KS = [5, 10, 20, 40];

export const gama = (n, k) => T.G_MAX * ((n + k) / (n + k + T.G_N0) - n / (n + T.G_N0));

export function fase(dias) {
  if (dias == null) return "base";
  if (dias <= 1) return "vespera";
  if (dias <= 7) return "semana";
  if (dias <= 30) return "reta";
  if (dias <= 90) return "construcao";
  return "base";
}
export const NOME_FASE = { base: "Base", construcao: "Construção", reta: "Reta final", semana: "Semana da prova", vespera: "Véspera" };

export function metaDiaria(dias) {
  if (dias != null && dias <= 1) return 0;
  if (dias != null && dias < 3) return 10;
  if (dias != null && dias <= 30) return 20;
  return 30;
}

/** Contexto do tutor a partir do estado do replay. */
export function contexto(s, exame, pool, t, extra = {}) {
  return { s, exame, pool, t, est: s.est, mem: s.mem, catalogo: s.conteudo.catalogo, porId: s.conteudo.porId,
    valor: extra.valor || null, foco: extra.foco || null, excluir: extra.excluir || new Set() };
}

/** Prática e última vez num assunto do edital (pelos nós dele). */
export function praticaAssunto(ctx, A) {
  let n = 0, ult = -Infinity;
  for (const x of A.nos) {
    n += x.peso * praticaNo(ctx.s, x.no, ctx.t);
    const p = ctx.s.pratica.get(x.no);
    if (p && x.peso >= 0.15 && p.t > ult) ult = p.t;
  }
  return { n, ult };
}

export function minutosNoAssunto(ctx, A) {
  const D = ctx.exame.disc[A.d];
  const padrao = ctx.exame.passo ? clamp(ctx.exame.passo, 0.5, 6) : D.tipo === "ce" ? 1.2 : 2.5;
  return minutosPorQuestao(ctx.s, A.nos[0]?.raiz, padrao);
}

function livres(ctx, A) {
  const p = ctx.pool.get(A.id);
  if (!p) return 0;
  let n = 0;
  for (const lista of [p.proprias, p.banca, p.reserva]) {
    for (const i of lista) {
      const q = ctx.catalogo[i];
      if (!ctx.s.visto.has(q.id) && !ctx.excluir.has(q.id) && !ctx.s.contestadas.has(q.id)) { n++; if (n >= 1) return n; }
    }
  }
  return n;
}

/** Fator que converte Δ(chance de acerto) em pontos por questão, pela regra da banca. */
function fatorPontos(exame, D) {
  const pt = exame.pontuacao;
  return pt.errada < 0 ? pt.certa / (1 - D.c) : pt.certa - pt.errada;
}

/** Índices de todos os assuntos (ordem decrescente). */
export function indices(ctx) {
  const out = [];
  const vpPadrao = 1 / Math.max(1, ctx.exame.max);
  for (const D of ctx.exame.disc) {
    if (ctx.foco && D.id !== ctx.foco) continue;
    const vp = ctx.valor?.get(D.id) ?? vpPadrao;
    const fator = fatorPontos(ctx.exame, D);
    for (const A of D.assuntos) {
      if (A.esperadas <= 0) continue;
      const { n, ult } = praticaAssunto(ctx, A);
      const p0 = pAssunto(ctx.est, ctx.exame, A, ctx.t);
      let ganho = 0, kMelhor = KS[0];
      for (const k of KS) {
        const g = (A.esperadas * D.peso * fator * (pAssunto(ctx.est, ctx.exame, A, ctx.t, gama(n, k)) - p0)) / k;
        if (g > ganho) { ganho = g; kMelhor = k; }
      }
      const h = (ctx.t - ult) / HORA;
      const resfr = 1 - T.RESFRIAR * Math.exp(-h / T.RESFRIAR_H);
      const sd = sdAssunto(ctx.est, A, ctx.t);
      const explora = 1 + T.EXPLORA * Math.max(0, sd - T.SD_REF);
      const minQ = minutosNoAssunto(ctx, A);
      const indice = ganho * vp * resfr * explora * (60 / minQ);
      out.push({ A, D, indice, ganho, p: p0, n, sd, minQ, k: kMelhor, pontos: A.esperadas * D.peso * ctx.exame.pontuacao.certa });
    }
  }
  out.sort((a, b) => b.indice - a.indice);
  return out;
}

/** Assunto do edital a que uma questão do catálogo serve (null se não serve a este concurso). */
export function assuntoDoItem(exame, q) {
  if (q.c === exame.id && exame.assuntoPorId.has(q.a)) return exame.assuntoPorId.get(q.a);
  const a = exame.noParaAssunto.get(chaveDoItem(q).no);
  return a ? exame.assuntoPorId.get(a) : null;
}

/** Chance prevista de acertar uma questão do catálogo. */
export function chanceItem(ctx, q) {
  const { no, raiz } = chaveDoItem(q);
  return pAcerto(theta(ctx.est, no, raiz, ctx.t), q.b || 0, acaso(q.tp, q.k));
}

/**
 * A pendência desta questão vence no concurso do contexto? Só se a questão for dele ou de outro
 * concurso da mesma banca e do mesmo formato (o estilo é o mesmo, como no pool "banca"), e com
 * assunto no edital. A de outra banca dorme: o conteúdo dela já pesa na medida (que é por
 * assunto) e volta por questões deste concurso; ela mesma vence de novo quando o estudante
 * voltar a um concurso daquela banca. Caso real: trocou do BB (Cesgranrio, A a E) para o INSS
 * (Cebraspe, certo/errado) e o treino seguia servindo as do BB.
 */
export function serveAoExame(ctx, id) {
  const i = ctx.porId.get(id);
  if (i == null) return false;
  const q = ctx.catalogo[i];
  if (!treinavel(q)) return false;
  const A = assuntoDoItem(ctx.exame, q);
  if (!A) return false;
  if (q.c === ctx.exame.id) return true;
  return !!q.bn && q.bn === ctx.exame.banca && q.tp === ctx.exame.disc[A.d].tipo;
}

/**
 * Pendências vencidas que servem a este concurso (na ordem do tutor) e quantas dormem por serem
 * de outro concurso. Questão contestada não conta: está fora do treino até a correção.
 */
export function pendenciasDoExame(ctx) {
  const deste = [];
  let dormindo = 0;
  for (const v of vencidas(ctx.mem, ctx.t)) {
    if (ctx.s.contestadas.has(v.id)) continue;
    if (serveAoExame(ctx, v.id)) deste.push(v);
    else dormindo++;
  }
  return { deste, dormindo };
}

/** Escolhe a questão de um assunto. sorte() em [0,1). */
export function escolherItem(ctx, A, sorte = Math.random) {
  const p = ctx.pool.get(A.id);
  if (!p) return null;
  for (const [origem, lista] of [["propria", p.proprias], ["banca", p.banca], ["reserva", p.reserva]]) {
    const cands = [];
    for (const i of lista) {
      const q = ctx.catalogo[i];
      if (ctx.s.visto.has(q.id) || ctx.excluir.has(q.id) || ctx.s.contestadas.has(q.id)) continue;
      cands.push({ q, d: Math.abs(chanceItem(ctx, q) - T.ALVO_P) });
    }
    if (!cands.length) continue;
    cands.sort((a, b) => a.d - b.d);
    const top = cands.slice(0, 3);
    const e = top[Math.floor(sorte() * top.length)];
    return { q: e.q, origem };
  }
  return null;
}

/**
 * Próxima questão do treino.
 * bloco = { alvo, servidas, revisoes, ultimaRevisao, vistas:Set }
 * Devolve { tipo: "revisao"|"nova", q, A, motivo } ou null (acabou o que treinar).
 */
export function proxima(ctx, bloco, sorte = Math.random) {
  const venc = pendenciasDoExame(ctx).deste.filter((v) => {
    if (bloco.vistas.has(v.id) || ctx.excluir.has(v.id)) return false;
    if (!ctx.foco) return true;
    const A = assuntoDoItem(ctx.exame, ctx.catalogo[ctx.porId.get(v.id)]);
    return ctx.exame.disc[A.d].id === ctx.foco;
  });
  const N = bloco.alvo;
  const atraso = venc.length + bloco.revisoes >= N;
  const cap = atraso ? Math.ceil((2 * N) / 3) : Math.ceil(N / 2);
  const podeRevisar = venc.length > 0 && bloco.revisoes < cap;
  const pegaRevisao = () => {
    const v = venc[0];
    const q = ctx.catalogo[ctx.porId.get(v.id)];
    return { tipo: "revisao", q, A: assuntoDoItem(ctx.exame, q), motivo: motivoRevisao(v.st), st: v.st };
  };
  if (podeRevisar && !bloco.ultimaRevisao) return pegaRevisao();
  const idx = indices(ctx);
  for (const x of idx) {
    if (!livres(ctx, x.A)) continue;
    const e = escolherItem(ctx, x.A, sorte);
    if (!e) continue;
    return { tipo: "nova", q: e.q, A: x.A, origem: e.origem, motivo: motivoNova(x, e.origem), info: x };
  }
  if (podeRevisar) return pegaRevisao();
  return null;
}

const NOME_CAUSA = {
  "erro-certeza": "você errou com certeza: conceito trocado",
  erro: "você errou", branco: "ficou em branco", ajuda: "precisou de ajuda", chute: "acertou no chute",
  duvida: "acertou na dúvida", quase: "quase: falta acertar com certeza num outro dia",
};
export const nomeCausa = (c) => NOME_CAUSA[c] || c;

function motivoRevisao(st) {
  return `Pendência: ${nomeCausa(st.forte || st.causa)}.`;
}

function motivoNova(x, origem) {
  const pct = Math.round(x.p * 100);
  const pts = x.pontos >= 1 ? `${x.pontos.toFixed(1).replace(".", ",")} pontos na prova` : "pouco peso na prova";
  const o = origem === "propria" ? "" : origem === "banca" ? " (outro concurso, mesma banca)" : " (outra banca: o assunto esgotou na sua)";
  return `${x.A.nome}: ${pts}; chance hoje ${pct}%${o}.`;
}

/** Tamanho do bloco (~40 min): entre 8 e 30 questões. */
export function tamanhoBloco(ctx) {
  const top = indices(ctx).slice(0, 5);
  const min = top.length ? top.reduce((s, x) => s + x.minQ, 0) / top.length : 2;
  return clamp(Math.round(T.BLOCO_MIN / min), 8, 30);
}

/** Simulado recomendado agora? (intervalo pela fase; o primeiro, depois de 40 questões) */
export function sugerirSimulado(s, exame, t, f) {
  if (f === "vespera") return null;
  const n = s.respostas.length;
  if (n < 40) return null;
  const u = ultimoSimulado(s);
  const tipo = f === "semana" || f === "base" ? "mini" : "completo";
  if (!u) return { tipo: "mini", motivo: "Primeiro retrato em condição de prova: ¼ da prova, cronometrado, gabarito só no fim." };
  const intervalo = { base: 21, construcao: 14, reta: 7, semana: 3 }[f] ?? 14;
  const dias = (t - u.entrega.t) / DIA;
  if (dias >= intervalo) return { tipo, motivo: `Último simulado há ${Math.floor(dias)} dias; na fase ${NOME_FASE[f]} o ritmo é um a cada ${intervalo}.` };
  return null;
}

/** Redação recomendada? (spec com redação; uma por semana a partir da construção) */
export function sugerirRedacao(s, exame, t, f) {
  const r = exame.spec.redacao;
  if (!r || !(r.pontos > 0) || f === "vespera") return null;
  const ult = s.redacoes.length ? s.redacoes[s.redacoes.length - 1].t : null;
  const intervalo = f === "base" ? 14 : 7;
  if (ult == null) return { motivo: "Sem nenhuma redação corrigida, a previsão usa só a média típica (65% ± 15%)." };
  if ((t - ult) / DIA >= intervalo) return { motivo: `Última redação há ${Math.floor((t - ult) / DIA)} dias.` };
  return null;
}

/** O plano do dia (a tela Hoje). */
export function planoDoDia(ctx) {
  const s = ctx.s;
  const dp = dataDaProva(s.alvo, ctx.t);
  const dias = dp ? Math.max(0, Math.ceil((dp - ctx.t) / DIA)) : null;
  const f = fase(dias);
  const meta = Number(s.config.get("meta")) > 0 ? Number(s.config.get("meta")) : metaDiaria(dias);
  const h = hoje(s, ctx.t);
  const pend = pendenciasDoExame(ctx);
  const idx = indices(ctx);
  return {
    dataProva: dp, ficticia: !s.alvo?.dataProva, dias, fase: f, nomeFase: NOME_FASE[f], meta, feitas: h.n, certas: h.certas,
    faltam: Math.max(0, meta - h.n), pendencias: pend.deste.length, pendDormindo: pend.dormindo, bloco: tamanhoBloco(ctx), top: idx.slice(0, 3),
    simulado: sugerirSimulado(s, ctx.exame, ctx.t, f), redacao: sugerirRedacao(s, ctx.exame, ctx.t, f),
  };
}

/**
 * Projeção para o dia da prova mantendo `porDia` questões por dia (estimativa: curva de
 * aprendizagem típica, não medida no atleta). Devolve ajuste por assunto (ordem da entrada da
 * previsão) e um desvio extra para a incerteza da própria projeção.
 */
export function projecao(ctx, E, porDia, dias) {
  const aj = new Float64Array(E.assuntos.length);
  if (!(dias > 0) || !(porDia > 0)) return { ajuste: aj, sdExtra: 0 };
  const total = porDia * dias;
  const pesos = E.assuntos.map((a) => {
    const A = ctx.exame.assuntoPorId.get(a.id);
    return A ? A.w * (1 - pAssunto(ctx.est, ctx.exame, A, ctx.t)) : 0;
  });
  const soma = pesos.reduce((x, y) => x + y, 0) || 1;
  E.assuntos.forEach((a, i) => {
    const A = ctx.exame.assuntoPorId.get(a.id);
    if (!A) return;
    aj[i] = gama(praticaAssunto(ctx, A).n, (total * pesos[i]) / soma);
  });
  return { ajuste: aj, sdExtra: 0.3 };
}
