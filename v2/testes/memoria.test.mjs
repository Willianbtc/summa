import test from "node:test";
import assert from "node:assert/strict";
import { passo, nota, registrar, vencidas, retencao, intervalo, novaMemoria, W, agenda } from "../app/js/motor/memoria.js";
import { DIA, amanha } from "../app/js/motor/num.js";

const T0 = new Date(2026, 11, 1, 10, 0).getTime();

test("FSRS-6: primeiro passo e intervalo de 90%", () => {
  assert.equal(passo(null, 1, 0).s, W[0]);
  assert.equal(passo(null, 4, 0).s, W[3]);
  assert.ok(Math.abs(intervalo(10, 0.9) - 10) < 1e-9, "com R = 90% o intervalo é a própria estabilidade");
  const st = { ...passo(null, 3, 0), ult: 0 };
  const ok = passo(st, 4, 5 * DIA), lapso = passo(st, 1, 5 * DIA);
  assert.ok(ok.s > st.s && lapso.s < st.s && lapso.d > ok.d);
});

test("notas: erro/branco/ajuda 1, chute 2, dúvida 3, certeza 4", () => {
  assert.equal(nota({ y: 0 }), 1);
  assert.equal(nota({ y: 1, branco: true }), 1);
  assert.equal(nota({ y: 1, ajuda: true, certeza: "sei" }), 1);
  assert.equal(nota({ y: 1, certeza: "chutei" }), 2);
  assert.equal(nota({ y: 1, certeza: "sei", rapido: true }), 2);
  assert.equal(nota({ y: 1, certeza: "acho" }), 3);
  assert.equal(nota({ y: 1, certeza: "sei" }), 4);
});

test("pendência: volta até acertar com certeza num dia posterior ao tropeço", () => {
  const mem = novaMemoria();
  let st = registrar(mem, "q", { t: T0, y: 0, certeza: "acho" });
  assert.ok(st.pend && st.causa === "erro" && st.vence >= amanha(T0));
  assert.equal(vencidas(mem, T0 + 3600e3).length, 0, "não volta no mesmo dia");
  st = registrar(mem, "q", { t: T0 + 3600e3, y: 1, certeza: "sei" });
  assert.ok(st.pend && st.causa === "quase", "acertar no mesmo dia não resolve");
  const dia2 = T0 + DIA;
  st = registrar(mem, "q", { t: dia2, y: 1, certeza: "acho" });
  assert.ok(st.pend && st.causa === "quase", "acertar na dúvida continua pendente");
  st = registrar(mem, "q", { t: dia2 + DIA, y: 1, certeza: "sei" });
  assert.ok(!st.pend, "certeza num dia posterior resolve");
  assert.ok(retencao(mem, "q", dia2 + DIA) > 0.99);
});

test("acerto com certeza na primeira vez não vira pendência; dúvida vira", () => {
  const mem = novaMemoria();
  assert.equal(registrar(mem, "a", { t: T0, y: 1, certeza: "sei" }).pend, false);
  assert.equal(registrar(mem, "b", { t: T0, y: 1, certeza: "acho" }).causa, "duvida");
  assert.equal(registrar(mem, "c", { t: T0, y: 0, certeza: "sei" }).causa, "erro-certeza");
});

test("erro com certeza vem primeiro na fila; a data da prova puxa a revisão", () => {
  const mem = novaMemoria();
  registrar(mem, "x", { t: T0, y: 0, certeza: "acho" });
  registrar(mem, "y", { t: T0, y: 0, certeza: "sei" });
  const v = vencidas(mem, T0 + 3 * DIA);
  assert.equal(v[0].id, "y");
  const prova = T0 + 10 * DIA;
  const mem2 = novaMemoria();
  let st = registrar(mem2, "z", { t: T0, y: 1, certeza: "acho" });
  for (let i = 1; i <= 3; i++) st = registrar(mem2, "z", { t: T0 + i * 2 * DIA, y: 1, certeza: "acho" }, prova);
  assert.ok(st.vence <= prova - 2 * DIA + 1, "revisão antes da prova");
  const ag = agenda(mem, T0 + 3 * DIA);
  assert.equal(ag.abertas, 2);
  assert.equal(ag.porDia[0], 2);
});
