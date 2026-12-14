import test from "node:test";
import assert from "node:assert/strict";
import { prepararExame } from "../app/js/motor/spec.js";
import { novoEstado, atualizar, P } from "../app/js/motor/medida.js";
import { entradaDaPrevisao, prever, valorDoPonto, pontosEsperados } from "../app/js/motor/previsao.js";
import { rng, sig } from "../app/js/motor/num.js";

function exame(spec = {}) {
  return prepararExame({
    id: "t", disciplinas: [{ id: "lp", questoes: 50, assuntos: [{ id: "a", questoes: 50 }] }],
    classificacao: { corte: 0.6, primeiro: 0.9 }, ...spec,
  }, []);
}

test("Monte Carlo bate com a conta exata da nota esperada", () => {
  const ex = exame();
  ex.disc[0].assuntos[0].banco = { m: 0, sd: 0 };
  const E = entradaDaPrevisao(novoEstado(), ex, 0);
  const p = prever(E, { n: 20000 });
  const rr = rng(3);
  const v = P.V0 + P.VD + P.VA;
  let e = 0;
  const k = 200000;
  for (let i = 0; i < k; i++) { const s = sig(Math.sqrt(v) * rr.n() - 0.25 * rr.n()); e += s + (1 - s) * 0.2; }
  const exato = (50 * e) / k;
  assert.ok(Math.abs(p.esperado - exato) < 0.35, `MC ${p.esperado} x exato ${exato}`);
  assert.ok(p.pClass >= p.pImed && p.pImed >= p.p1);
});

test("mesma semente, mesmo resultado; mais habilidade, mais chance", () => {
  const ex = exame();
  const fraco = novoEstado(), forte = novoEstado();
  for (let i = 0; i < 40; i++) {
    atualizar(fraco, { no: "t/a", raiz: "t/lp", b: 0, c: 0.2, y: 0, w: 1, t: 0 });
    atualizar(forte, { no: "t/a", raiz: "t/lp", b: 0, c: 0.2, y: 1, w: 1, t: 0 });
  }
  const a = prever(entradaDaPrevisao(forte, ex, 0), { n: 3000, semente: 9 });
  const b = prever(entradaDaPrevisao(forte, ex, 0), { n: 3000, semente: 9 });
  assert.deepEqual(a.quantis, b.quantis);
  const c = prever(entradaDaPrevisao(fraco, ex, 0), { n: 3000, semente: 9 });
  assert.ok(a.esperado > c.esperado && a.pClass > c.pClass);
  const pe = pontosEsperados(forte, ex, 0);
  assert.ok(Math.abs(pe.total - a.esperado) < 3, `analítico ${pe.total} x MC ${a.esperado}`);
});

test("valor do ponto: disciplina perto de zerar vale mais", () => {
  const ex = prepararExame({
    id: "t", pontuacao: { certa: 1, errada: 0, branco: 0 }, classificacao: { corte: 0.5, primeiro: 0.9 },
    eliminatorias: [{ tipo: "minimo_disciplina", disciplina: "mat", fracao: 0.5 }],
    disciplinas: [
      { id: "lp", questoes: 10, assuntos: [{ id: "a", questoes: 10 }] },
      { id: "mat", questoes: 10, assuntos: [{ id: "b", questoes: 10 }] },
    ],
  }, []);
  const est = novoEstado();
  for (let i = 0; i < 60; i++) {
    atualizar(est, { no: "t/a", raiz: "t/lp", b: 0, c: 0.2, y: 1, w: 1, t: 0 });
    atualizar(est, { no: "t/b", raiz: "t/mat", b: 0, c: 0.2, y: i % 2, w: 1, t: 0 });
  }
  const v = valorDoPonto(entradaDaPrevisao(est, ex, 0), { n: 3000 });
  const [lp, mat] = v.porDisc;
  assert.ok(mat.valor > lp.valor, `mat ${mat.valor} x lp ${lp.valor}`);
});

// Edital no molde do BB: dois blocos com mínimo de 50%, zero em qualquer disciplina elimina, pesos.
function exameBB(eliminatorias) {
  return prepararExame({
    id: "t", pontuacao: { certa: 1, errada: 0, branco: 0 }, classificacao: { corte: 0.65, corte_sd: 0.08, primeiro: 0.9 },
    blocos: [{ id: "b", fracao: 0.5, disciplinas: ["lp", "mat"] }, { id: "e", fracao: 0.5, disciplinas: ["info", "mfin"] }],
    eliminatorias,
    disciplinas: [
      { id: "lp", questoes: 10, peso: 1.5, assuntos: [{ id: "a", questoes: 10 }] },
      { id: "mat", questoes: 5, peso: 1.5, assuntos: [{ id: "b", questoes: 5 }] },
      { id: "info", questoes: 15, peso: 1.5, assuntos: [{ id: "c", questoes: 15 }] },
      { id: "mfin", questoes: 5, peso: 1.5, assuntos: [{ id: "d", questoes: 5 }] },
    ],
  }, []);
}
function atletaBB(taxa) {
  const est = novoEstado();
  for (const [no, raiz] of [["a", "lp"], ["b", "mat"], ["c", "info"], ["d", "mfin"]]) {
    const p = taxa[raiz] ?? taxa._;
    let k = 0;
    for (let i = 0; i < 40; i++) {
      const y = (k += p) >= 1 ? (k -= 1, 1) : 0;
      atualizar(est, { no: `t/${no}`, raiz: `t/${raiz}`, b: 0, c: 0.2, y, w: 1, t: 0 });
    }
  }
  return est;
}
const rel = (v) => { const m = Math.max(...v.porDisc.map((x) => x.valor)); return v.porDisc.map((x) => x.valor / m); };

test("valor do ponto: estável entre sementes (é sinal, não sorteio)", () => {
  const E = entradaDaPrevisao(atletaBB({ _: 0.6 }), exameBB([{ tipo: "zero", disciplinas: ["lp", "mat", "info", "mfin"] }]), 0);
  const vs = [11, 12, 13].map((semente) => rel(valorDoPonto(E, { n: 8000, semente })));
  for (let d = 0; d < 4; d++) {
    const xs = vs.map((v) => v[d]);
    assert.ok(Math.max(...xs) - Math.min(...xs) < 0.15, `disciplina ${d}: ${xs.map((x) => x.toFixed(2)).join(" / ")}`);
  }
});

test("valor do ponto: zerar elimina → disciplina de 5 questões vale mais por ponto; sem a regra, não", () => {
  // bom no resto e fraco na de 5 questões (risco real de zerar, ~12%)
  const est = atletaBB({ _: 0.75, mfin: 0.3 });
  const com = valorDoPonto(entradaDaPrevisao(est, exameBB([{ tipo: "zero", disciplinas: ["lp", "mat", "info", "mfin"] }]), 0), { n: 8000 });
  const sem = valorDoPonto(entradaDaPrevisao(est, exameBB([]), 0), { n: 8000 });
  const v = (r, id) => r.porDisc.find((x) => x.id === id).valor;
  assert.ok(v(com, "mfin") > 1.3 * v(com, "info"), `com a regra: mfin ${v(com, "mfin")} x info ${v(com, "info")}`);
  assert.ok(Math.abs(v(sem, "mfin") / v(sem, "info") - 1) < 0.1, `sem a regra: mfin ${v(sem, "mfin")} x info ${v(sem, "info")}`);
  // fraco justamente na de 5 questões: ela passa a valer mais que todas
  const fraco = valorDoPonto(entradaDaPrevisao(atletaBB({ _: 0.75, mfin: 0.2 }), exameBB([{ tipo: "zero", disciplinas: ["lp", "mat", "info", "mfin"] }]), 0), { n: 8000 });
  const r = rel(fraco);
  assert.equal(r[3], 1, `mfin deveria ser a de maior valor: ${r.map((x) => x.toFixed(2)).join(" ")}`);
});

test("valor do ponto com errada −1 (Cebraspe): positivo e finito", () => {
  const ex = exame({ formato: { tipo: "ce", alternativas: 2 }, pontuacao: { certa: 1, errada: -1, branco: 0 },
    eliminatorias: [{ tipo: "minimo_total", fracao: 0.3 }] });
  const v = valorDoPonto(entradaDaPrevisao(novoEstado(), ex, 0), { n: 2000 });
  assert.ok(v.porDisc.every((x) => isFinite(x.valor) && x.valor > 0 && x.dPts > 0));
});

test("Cebraspe: com errada −1, a estratégia deixa em branco o que não sabe", () => {
  const ex = exame({ formato: { tipo: "ce", alternativas: 2 }, pontuacao: { certa: 1, errada: -1, branco: 0 } });
  const p = prever(entradaDaPrevisao(novoEstado(), ex, 0), { n: 2000 });
  assert.ok(p.esperado > 0, "não perde pontos chutando");
});

test("Cebraspe: o Monte Carlo bate com a conta exata em qualquer nível (quem só chuta não ganha com a certeza)", () => {
  const ex = exame({ formato: { tipo: "ce", alternativas: 2 }, pontuacao: { certa: 1, errada: -1, branco: 0 } });
  for (const taxa of [0.55, 0.7, 0.9]) {
    const est = novoEstado();
    let k = 0;
    for (let i = 0; i < 60; i++) {
      const y = (k += taxa) >= 1 ? (k -= 1, 1) : 0;
      atualizar(est, { no: "t/a", raiz: "t/lp", b: 0, c: 0.5, y, w: 1, t: 0 });
    }
    const p = prever(entradaDaPrevisao(est, ex, 0), { n: 8000 });
    const exato = pontosEsperados(est, ex, 0).total;
    assert.ok(Math.abs(p.esperado - exato) < 1.2, `acerta ${taxa}: MC ${p.esperado.toFixed(2)} x exato ${exato.toFixed(2)}`);
  }
});
