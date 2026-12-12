import test from "node:test";
import assert from "node:assert/strict";
import { reconstruir, aplicar, fechar, incremental, exameDe, poolDe, dataDaProva, minutosPorQuestao, sequencia } from "../app/js/motor/replay.js";
import { auditoria } from "../app/js/motor/medida.js";
import { DIA, fnv1a } from "../app/js/motor/num.js";
import { exameSintetico, conteudoReal, sorteador } from "./util.mjs";

const T0 = new Date(2026, 11, 1, 9, 0).getTime();

function eventos(n = 60, semente = 1) {
  const r = sorteador(semente);
  const evs = [{ id: "000-alvo", t: T0, tipo: "alvo", concurso: "t", dataProva: null }];
  for (let i = 0; i < n; i++) {
    const a = ["a", "b", "c", "d"][i % 4];
    evs.push({ id: `e${String(i).padStart(4, "0")}`, t: T0 + (i + 1) * 90000 + Math.floor(i / 20) * DIA, tipo: "resposta",
      q: `${a}-${i}`, marcada: r() < 0.6 ? "A" : "B", certeza: ["sei", "acho", "chutei"][Math.floor(r() * 3)], ms: 40000 });
  }
  return evs;
}

const resumo = (s) => JSON.stringify({
  camadas: [...s.est.camadas.entries()].sort(),
  mem: [...s.mem.entries()].sort(),
  dias: [...s.dias.entries()].sort(),
  n: s.respostas.length,
});

test("o estado é função pura dos eventos: qualquer ordem de chegada dá o mesmo estado", () => {
  const { conteudo } = exameSintetico();
  const evs = eventos();
  const a = reconstruir(conteudo, evs, T0 + 10 * DIA);
  const b = reconstruir(conteudo, [...evs].reverse(), T0 + 10 * DIA);
  assert.equal(resumo(a), resumo(b));
  assert.ok(a.respostas.length === 60 && a.est.n === 60);
});

test("união de dois aparelhos (com repetidos) = mesmo estado; aplicar incremental = reconstruir", () => {
  const { conteudo } = exameSintetico();
  const evs = eventos();
  const pc = evs.slice(0, 40), cel = evs.slice(25);
  const uniao = new Map([...pc, ...cel].map((e) => [e.id, e]));
  const a = reconstruir(conteudo, [...uniao.values()], T0 + 10 * DIA);
  const b = reconstruir(conteudo, evs, T0 + 10 * DIA);
  assert.equal(resumo(a), resumo(b));
  const c = reconstruir(conteudo, evs.slice(0, 30), T0 + 10 * DIA);
  for (const e of evs.slice(30)) { assert.ok(incremental(c, e)); aplicar(c, e); }
  fechar(c, T0 + 10 * DIA);
  assert.equal(resumo(c), resumo(b));
});

test("contestar tira a questão da medida, inclusive a resposta dada antes da contestação", () => {
  const { conteudo } = exameSintetico();
  const evs = eventos(10);
  const sem = reconstruir(conteudo, evs.filter((e) => e.q !== "b-1"), T0 + DIA);
  const com = reconstruir(conteudo, [...evs, { id: "zz-contesta", t: T0 + 2 * DIA, tipo: "contestar", q: "b-1", motivo: "Gabarito errado" }], T0 + DIA);
  assert.equal(JSON.stringify([...com.est.camadas.entries()].sort()), JSON.stringify([...sem.est.camadas.entries()].sort()));
  assert.ok(com.contestadas.has("b-1") && !com.mem.has("b-1"));
  assert.equal(incremental(com, { id: "zz", t: T0 + 3 * DIA, tipo: "contestar", q: "c-2" }), false);
});

test("anular desfaz sem apagar; gabarito corrigido vale para o passado", () => {
  const { conteudo } = exameSintetico();
  const evs = eventos(10);
  const sem = reconstruir(conteudo, evs.filter((e) => e.id !== "e0003"), T0 + DIA);
  const com = reconstruir(conteudo, [...evs, { id: "zz-anular", t: T0 + 2 * DIA, tipo: "anular", alvo: "e0003" }], T0 + DIA);
  assert.equal(resumo(sem), resumo(com));
  // corrige o gabarito de uma questão: o mesmo evento passa a contar como erro
  const q = conteudo.catalogo[conteudo.porId.get("a-0")];
  const antes = reconstruir(conteudo, evs, T0 + DIA).respostas.find((r) => r.q === "a-0").y;
  q.g = q.g === "A" ? "B" : "A";
  const depois = reconstruir(conteudo, evs, T0 + DIA).respostas.find((r) => r.q === "a-0").y;
  q.g = q.g === "A" ? "B" : "A";
  assert.equal(antes + depois, 1);
});

test("repetição pesa menos que questão inédita; resposta rápida demais vale como chute", () => {
  const { conteudo } = exameSintetico();
  const evs = [
    { id: "1", t: T0, tipo: "resposta", q: "a-1", marcada: "A", certeza: "sei", ms: 30000 },
    { id: "2", t: T0 + 60000, tipo: "resposta", q: "a-1", marcada: "A", certeza: "sei", ms: 30000 },
    { id: "3", t: T0 + 120000, tipo: "resposta", q: "a-2", marcada: "A", certeza: "sei", ms: 500 },
  ];
  const s = reconstruir(conteudo, evs, T0 + DIA);
  const [r1, r2, r3] = s.respostas;
  assert.equal(r1.w, 1);
  assert.ok(r2.w < 0.05, `repetição logo em seguida quase não informa (${r2.w})`);
  assert.ok(r3.rapido && r3.w === 0.25 && r3.causa === "chute");
  assert.equal(auditoria(s.est).n, 1, "só a inédita lida entra na auditoria");
});

test("simulado: em branco antes do ponto alcançado conta; depois dele, não alcançada", () => {
  const { conteudo } = exameSintetico();
  const itens = ["a-1", "b-1", "c-1", "d-1"].map((q) => ({ q, d: q[0] < "c" ? "lp" : "mat" }));
  const evs = [
    { id: "0", t: T0, tipo: "alvo", concurso: "t" },
    { id: "s", t: T0, tipo: "simulado", sim: "S1", concurso: "t", modo: "mini", itens },
    { id: "r1", t: T0 + 60000, tipo: "resposta", q: "a-1", marcada: "A", certeza: "sei", ms: 60000, sim: "S1" },
    { id: "r3", t: T0 + 120000, tipo: "resposta", q: "c-1", marcada: "B", certeza: "acho", ms: 60000, sim: "S1" },
    { id: "ent", t: T0 + 180000, tipo: "entrega", sim: "S1", alcancado: 2 },
  ];
  const s = reconstruir(conteudo, evs, T0 + DIA);
  const sim = s.sims.get("S1");
  assert.equal(sim.entrega.naoAlcancadas, 1);
  assert.equal(sim.entrega.nota.pontos, 1);
  assert.equal(s.respostas.length, 3, "b-1 em branco entra; d-1 não alcançada fica fora");
  assert.ok(s.mem.get("b-1").pend && !s.mem.has("d-1"));
});

test("data fictícia: 90 dias depois da escolha, nunca a menos de 45 dias", () => {
  const alvo = { concurso: "t", dataProva: null, desde: T0 };
  assert.equal(dataDaProva(alvo, T0), T0 + 90 * DIA);
  const tarde = T0 + 80 * DIA;
  assert.ok(dataDaProva(alvo, tarde) >= tarde + 44 * DIA);
});

test("conteúdo real: cada concurso monta exame e pool, e o FNV das fatias confere", () => {
  const c = conteudoReal();
  assert.equal(c.catalogo.length, 6594);
  for (const id of c.specs.keys()) {
    const ex = exameDe(c, id);
    assert.ok(ex.total > 0 && ex.disc.length > 0, id);
    const pool = poolDe(c, ex);
    let proprias = 0, sem = 0;
    for (const A of ex.assuntoPorId.values()) {
      const p = pool.get(A.id);
      proprias += p.proprias.length;
      if (!p.proprias.length && !p.banca.length && !p.reserva.length) sem++;
    }
    assert.ok(proprias > 100, `${id}: ${proprias} próprias`);
    const soma = ex.disc.reduce((s, D) => s + D.assuntos.reduce((x, A) => x + A.p, 0), 0);
    assert.ok(Math.abs(soma - ex.disc.filter((D) => D.assuntos.length).length) < 1e-9, "composição soma 1 por disciplina");
  }
  for (const q of c.catalogo.slice(0, 50)) assert.equal(fnv1a(q.id) % 32, q.s, q.id);
  const bb = exameDe(c, "bb-escr");
  assert.ok(bb.passo > 3 && bb.passo < 5, `passo ${bb.passo}`);
});

test("ritmo e sequência de dias", () => {
  const { conteudo } = exameSintetico();
  const evs = [];
  for (let d = 0; d < 3; d++) for (let i = 0; i < 4; i++) evs.push({ id: `${d}-${i}`, t: T0 + d * DIA + i * 1000, tipo: "resposta", q: `a-${d * 4 + i}`, marcada: "A", certeza: "sei", ms: 90000 });
  const s = reconstruir(conteudo, evs, T0 + 2 * DIA + 5000);
  assert.ok(Math.abs(minutosPorQuestao(s, "lp") - 1.5) < 1e-9);
  assert.equal(sequencia(s, T0 + 2 * DIA + 5000), 3);
});
