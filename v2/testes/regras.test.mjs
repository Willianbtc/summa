import test from "node:test";
import assert from "node:assert/strict";
import { prepararExame } from "../app/js/motor/spec.js";
import { pontuar, provaCompleta, calibrarCe, estimarRedacao, aplicarRedacao, meta, fmtNum } from "../app/js/motor/regras.js";

const cesgranrio = () => prepararExame({
  id: "t", pontuacao: { certa: 1, errada: 0, branco: 0 },
  blocos: [{ id: "g", nome: "Gerais", disciplinas: ["lp", "mat"], minimo: 10 }],
  eliminatorias: [{ tipo: "zero", disciplinas: ["lp", "mat"] }],
  disciplinas: [
    { id: "lp", nome: "Português", questoes: 10, assuntos: [{ id: "a", questoes: 10 }] },
    { id: "mat", nome: "Matemática", questoes: 10, assuntos: [{ id: "b", questoes: 10 }] },
  ],
}, []);

test("zerar uma disciplina elimina", () => {
  const ex = cesgranrio();
  const itens = [];
  for (let i = 0; i < 10; i++) { itens.push({ d: "lp", y: 1 }); itens.push({ d: "mat", y: 0 }); }
  const n = pontuar(ex, itens);
  assert.equal(n.pontos, 10);
  assert.equal(n.aprovado, false);
  assert.ok(n.motivos.some((m) => m.includes("Zerou Matemática")));
});

test("Cebraspe: uma errada anula uma certa; mínimo total", () => {
  const ex = prepararExame({
    id: "c", formato: { tipo: "ce", alternativas: 2 }, pontuacao: { certa: 1, errada: -1, branco: 0 },
    eliminatorias: [{ tipo: "minimo_total", minimo: 5 }],
    disciplinas: [{ id: "x", questoes: 10, assuntos: [{ id: "a", questoes: 10 }] }],
  }, []);
  const itens = Array.from({ length: 10 }, (_, i) => ({ d: "x", y: i < 6 ? 1 : i < 9 ? 0 : null }));
  const n = pontuar(ex, itens);
  assert.equal(n.pontos, 3);
  assert.equal(n.aprovado, false);
});

test("anulada vale ponto (ou é desconsiderada se o edital manda)", () => {
  assert.equal(pontuar(cesgranrio(), [{ d: "lp", y: 0, anulada: true }]).pontos, 1);
  const ex = cesgranrio();
  ex.spec = { ...ex.spec, anuladas: "desconsiderar" };
  assert.equal(pontuar(ex, [{ d: "lp", y: 0, anulada: true }]).max, 0);
});

test("treino curto não recebe veredito do edital (80% das questões)", () => {
  const ex = cesgranrio();
  assert.ok(!provaCompleta(ex, 3) && !provaCompleta(ex, 15));
  assert.ok(provaCompleta(ex, 16) && provaCompleta(ex, 20));
});

test("calibração do certo/errado: chute não compensa com errada −1", () => {
  const p = { certa: 1, errada: -1, branco: 0 };
  const cal = calibrarCe([], p);
  assert.equal(cal.equilibrio, 0.5);
  assert.deepEqual(cal.niveis.map((x) => x.responder), [false, true, true]);
  // atleta cuja dúvida acerta só 40%: a regra muda para deixar em branco
  const resps = Array.from({ length: 50 }, (_, i) => ({ y: i < 20 ? 1 : 0, nivel: 1 }));
  assert.equal(calibrarCe(resps, p).niveis[1].responder, false);
});

test("redação: prior, notas puxam a média; abaixo do mínimo elimina", () => {
  const e0 = estimarRedacao([], 0, {});
  assert.equal(e0.media, 0.65);
  const e1 = estimarRedacao([{ t: 0, x: 0.9 }, { t: 0, x: 0.9 }], 0, {});
  assert.ok(e1.media > 0.8 && e1.sd < e0.sd);
  const ex = prepararExame({ id: "r", redacao: { pontos: 30, minimo: 10, classifica: true },
    disciplinas: [{ id: "x", questoes: 10, assuntos: [{ id: "a", questoes: 10 }] }] }, []);
  const n = aplicarRedacao(ex, pontuar(ex, [{ d: "x", y: 1 }]), 8);
  assert.equal(n.aprovado, false);
  assert.equal(n.final, 9);
  const m = meta(ex, 40);
  assert.ok(m.aprovacao > 0.5 * 40);
  assert.equal(fmtNum(2.5), "2,5");
});
