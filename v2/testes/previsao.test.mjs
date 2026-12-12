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

test("Cebraspe: com errada −1, a estratégia deixa em branco o que não sabe", () => {
  const ex = exame({ formato: { tipo: "ce", alternativas: 2 }, pontuacao: { certa: 1, errada: -1, branco: 0 } });
  const p = prever(entradaDaPrevisao(novoEstado(), ex, 0), { n: 2000 });
  assert.ok(p.esperado > 0, "não perde pontos chutando");
});
