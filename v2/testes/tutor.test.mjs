import test from "node:test";
import assert from "node:assert/strict";
import { reconstruir, aplicar, poolDe, exameDe } from "../app/js/motor/replay.js";
import { contexto, proxima, indices, gama, planoDoDia, fase, metaDiaria, escolherItem, chanceItem, projecao } from "../app/js/motor/tutor.js";
import { entradaDaPrevisao } from "../app/js/motor/previsao.js";
import { sig, DIA } from "../app/js/motor/num.js";
import { exameSintetico, sorteador } from "./util.mjs";
import { prepararExame } from "../app/js/motor/spec.js";
import { montarConteudo } from "../app/js/motor/conteudo.js";

const T0 = new Date(2026, 11, 1, 9, 0).getTime();

test("curva de aprendizagem e fases", () => {
  assert.equal(gama(0, 0), 0);
  assert.ok(gama(0, 30) > gama(100, 30), "quem já praticou muito ganha menos por questão");
  assert.equal(fase(200), "base");
  assert.equal(fase(60), "construcao");
  assert.equal(fase(20), "reta");
  assert.equal(fase(5), "semana");
  assert.equal(fase(1), "vespera");
  assert.equal(metaDiaria(1), 0);
  assert.equal(metaDiaria(100), 30);
});

test("a questão escolhida fica perto de 70% de chance", () => {
  const { conteudo, exame } = exameSintetico({ porAssunto: 200 });
  const s = reconstruir(conteudo, [{ id: "0", t: T0, tipo: "alvo", concurso: "t" }], T0);
  const ctx = contexto(s, exame, poolDe(conteudo, exame), T0);
  const A = exame.assuntoPorId.get("a");
  const ps = [];
  for (let i = 0; i < 20; i++) ps.push(chanceItem(ctx, escolherItem(ctx, A, () => i / 20).q));
  const media = ps.reduce((x, y) => x + y, 0) / ps.length;
  const todas = ctx.pool.get("a").proprias.map((i) => chanceItem(ctx, conteudo.catalogo[i]));
  const mediaTodas = todas.reduce((x, y) => x + y, 0) / todas.length;
  assert.ok(Math.abs(media - 0.7) < Math.abs(mediaTodas - 0.7) + 1e-9);
});

test("pendências entram intercaladas e no máximo metade do bloco", () => {
  const { conteudo, exame } = exameSintetico({ porAssunto: 80 });
  const evs = [{ id: "0", t: T0, tipo: "alvo", concurso: "t" }];
  for (let i = 0; i < 30; i++) evs.push({ id: `r${i}`, t: T0 + i * 1000, tipo: "resposta", q: `a-${i}`, marcada: "B", certeza: "acho", ms: 30000 });
  const t = T0 + 2 * DIA;
  const s = reconstruir(conteudo, evs, t);
  const ctx = contexto(s, exame, poolDe(conteudo, exame), t);
  const bloco = { alvo: 10, servidas: 0, revisoes: 0, ultimaRevisao: false, vistas: new Set() };
  const tipos = [];
  for (let i = 0; i < 10; i++) {
    const p = proxima(ctx, bloco, () => 0.5);
    tipos.push(p.tipo);
    bloco.vistas.add(p.q.id);
    bloco.servidas++;
    if (p.tipo === "revisao") bloco.revisoes++;
    bloco.ultimaRevisao = p.tipo === "revisao";
    aplicar(s, { id: `x${i}`, t: t + i * 1000, tipo: "resposta", q: p.q.id, marcada: "A", certeza: "sei", ms: 30000 });
    ctx.t = t + i * 1000 + 1;
  }
  const rev = tipos.filter((x) => x === "revisao").length;
  assert.ok(rev >= 5 && rev <= 7, `revisões ${rev}: ${tipos.join(",")}`);
  assert.equal(tipos[0], "revisao");
  assert.notEqual(tipos[0], tipos[1]);
});

test("pendência de outro concurso dorme: não entra no treino nem conta no plano", () => {
  // o caso real: errou questões do BB, trocou o concurso para o INSS e o treino servia as do BB
  const A = exameSintetico({ disc: [["lp", 10, ["a", "b"]]], porAssunto: 40 });
  const B = exameSintetico({ disc: [["ban", 10, ["x", "y"]]], porAssunto: 40 });
  const specB = { ...B.spec, id: "u", nome: "Outro" };
  const catalogo = [...A.catalogo, ...B.catalogo.map((q) => ({ ...q, c: "u" }))];
  const conteudo = montarConteudo({ versao: "t", concursos: [A.spec, specB], provas: [], taxon: [] }, catalogo);
  const evs = [{ id: "0", t: T0, tipo: "alvo", concurso: "u" }];
  for (let i = 0; i < 10; i++) evs.push({ id: `r${i}`, t: T0 + (i + 1) * 1000, tipo: "resposta", q: `x-${i}`, marcada: "B", certeza: "acho", ms: 30000 });
  evs.push({ id: "z", t: T0 + 20000, tipo: "alvo", concurso: "t" });
  const t = T0 + 2 * DIA;
  const s = reconstruir(conteudo, evs, t);
  const exT = exameDe(conteudo, "t");
  const ctx = contexto(s, exT, poolDe(conteudo, exT), t);
  const pl = planoDoDia(ctx);
  assert.equal(pl.pendencias, 0, "nenhuma pendência do outro concurso aparece no plano");
  assert.equal(pl.pendDormindo, 10, "as dez dormem");
  const bloco = { alvo: 12, servidas: 0, revisoes: 0, ultimaRevisao: false, vistas: new Set() };
  for (let i = 0; i < 12; i++) {
    const p = proxima(ctx, bloco, () => 0.5);
    assert.equal(p.tipo, "nova");
    assert.equal(p.q.c, "t", `serviu ${p.q.id}, de outro concurso`);
    bloco.vistas.add(p.q.id);
  }
  // de volta ao outro concurso, elas voltam a vencer
  const exU = exameDe(conteudo, "u");
  assert.equal(planoDoDia(contexto(s, exU, poolDe(conteudo, exU), t)).pendencias, 10);
});

test("pendência de outra banca dorme mesmo com assunto equivalente; da mesma banca e formato, vence", () => {
  // três concursos com o mesmo assunto (nó lp.a): t (alvo), w (mesma banca) e v (outra banca)
  const base = exameSintetico({ disc: [["lp", 10, ["a", "b"]]], porAssunto: 30 });
  const specW = { ...base.spec, id: "w", nome: "Mesma banca" };
  const specV = { ...base.spec, id: "v", nome: "Outra banca", banca: "Banca Y" };
  const doConcurso = (c, bn) => base.catalogo.map((q) => ({ ...q, id: `${c}-${q.id}`, c, bn }));
  const catalogo = [...base.catalogo, ...doConcurso("w", "banca-x"), ...doConcurso("v", "banca-y")];
  const conteudo = montarConteudo({ versao: "t", concursos: [base.spec, specW, specV], provas: [], taxon: [] }, catalogo);
  const evs = [{ id: "0", t: T0, tipo: "alvo", concurso: "w" }];
  for (let i = 0; i < 4; i++) evs.push({ id: `w${i}`, t: T0 + (i + 1) * 1000, tipo: "resposta", q: `w-a-${i}`, marcada: "B", certeza: "acho", ms: 30000 });
  evs.push({ id: "1", t: T0 + 10000, tipo: "alvo", concurso: "v" });
  for (let i = 0; i < 6; i++) evs.push({ id: `v${i}`, t: T0 + 11000 + i * 1000, tipo: "resposta", q: `v-a-${i}`, marcada: "B", certeza: "acho", ms: 30000 });
  evs.push({ id: "2", t: T0 + 30000, tipo: "alvo", concurso: "t" });
  const t = T0 + 2 * DIA;
  const s = reconstruir(conteudo, evs, t);
  const exT = exameDe(conteudo, "t");
  const ctx = contexto(s, exT, poolDe(conteudo, exT), t);
  const pl = planoDoDia(ctx);
  assert.equal(pl.pendencias, 4, "as da mesma banca e formato vencem aqui");
  assert.equal(pl.pendDormindo, 6, "as de outra banca dormem");
  const servidas = [];
  const bloco = { alvo: 10, servidas: 0, revisoes: 0, ultimaRevisao: false, vistas: new Set() };
  for (let i = 0; i < 10; i++) {
    const p = proxima(ctx, bloco, () => 0.5);
    servidas.push(p.q.c);
    if (p.tipo === "revisao") bloco.revisoes++;
    bloco.ultimaRevisao = p.tipo === "revisao";
    bloco.vistas.add(p.q.id);
  }
  assert.ok(!servidas.includes("v"), "nenhuma questão da outra banca no bloco");
});

test("laboratório: o tutor fica perto do oráculo e acima do acaso e do 'proporcional ao edital'", () => {
  // atleta simulado: habilidade real por assunto, aprende pela curva com ritmo próprio por assunto;
  // edital desigual (assuntos de 0,5 a 7,5 questões na prova, como nos concursos reais)
  const disc = [["lp", 30, ["a", "b", "c", "d"]], ["mat", 10, ["e", "f", "g", "h"]], ["inf", 20, ["i", "j", "k", "l"]]];
  const comp = { a: 15, b: 9, c: 4.5, d: 1.5, e: 7, f: 1, g: 1, h: 1, i: 5, j: 5, k: 5, l: 5 };
  const P = (v) => { let p = 0; for (let b = -2; b <= 2; b += 0.5) p += (0.2 + 0.8 * sig(v - b)) / 9; return p; };
  const N = 360;
  const rodar = (escolha, semente) => {
    const base = exameSintetico({ disc, porAssunto: 200 });
    const spec = structuredClone(base.spec);
    for (const D of spec.disciplinas) for (const A of D.assuntos) A.questoes = comp[A.id];
    const conteudo = montarConteudo({ versao: "t", concursos: [spec], provas: [], taxon: [] }, base.catalogo);
    const exame = prepararExame(spec, base.catalogo);
    const r = sorteador(semente);
    const verdade = new Map(), feitas = new Map(), ritmo = new Map();
    for (const A of exame.assuntoPorId.values()) { verdade.set(A.id, (r() - 0.6) * 3); feitas.set(A.id, 0); ritmo.set(A.id, 0.5 + r()); }
    const As = [...exame.assuntoPorId.values()];
    const totW = As.reduce((x, A) => x + A.esperadas, 0);
    const s = reconstruir(conteudo, [{ id: "0", t: T0, tipo: "alvo", concurso: "t" }], T0);
    const pool = poolDe(conteudo, exame);
    let t = T0;
    for (let i = 0; i < N; i++) {
      t += 120000;
      let A;
      if (escolha === "oraculo") {
        let bg = -1;
        for (const x of As) {
          const v = verdade.get(x.id);
          const g = x.esperadas * (P(v + ritmo.get(x.id) * gama(feitas.get(x.id), 1)) - P(v));
          if (g > bg) { bg = g; A = x; }
        }
      } else if (escolha === "acaso") A = As[Math.floor(r() * As.length)];
      else if (escolha === "edital") {
        let u = r() * totW;
        A = As.find((x) => (u -= x.esperadas) <= 0) || As[As.length - 1];
      }
      const ctx = contexto(s, exame, pool, t);
      const q = escolha === "tutor"
        ? proxima(ctx, { alvo: 1000, servidas: i, revisoes: 0, ultimaRevisao: true, vistas: new Set() }, r)?.q
        : escolherItem(ctx, A, r)?.q;
      if (!q) break;
      const v = verdade.get(q.a);
      const acerta = r() < 0.2 + 0.8 * sig(v - q.b);
      aplicar(s, { id: `e${String(i).padStart(5, "0")}`, t, tipo: "resposta", q: q.id, marcada: acerta ? "A" : "B", certeza: acerta ? "sei" : "acho", ms: 60000 });
      const n = feitas.get(q.a);
      verdade.set(q.a, v + ritmo.get(q.a) * gama(n, 1));
      feitas.set(q.a, n + 1);
    }
    return As.reduce((x, A) => x + A.esperadas * P(verdade.get(A.id)), 0);
  };
  const media = (e) => { let s = 0; for (let k = 1; k <= 4; k++) s += rodar(e, k); return s / 4; };
  const [tutor, acaso, edital, oraculo] = ["tutor", "acaso", "edital", "oraculo"].map(media);
  const captura = (tutor - acaso) / (oraculo - acaso);
  console.log(`  laboratório (60 questões, ${N} de treino): oráculo ${oraculo.toFixed(2)} · tutor ${tutor.toFixed(2)} · edital ${edital.toFixed(2)} · acaso ${acaso.toFixed(2)} → o tutor captura ${(100 * captura).toFixed(0)}% do ganho possível`);
  assert.ok(tutor > acaso && tutor >= edital - 0.05);
  assert.ok(captura > 0.5, `captura ${captura}`);
});

test("plano do dia e projeção", () => {
  const { conteudo, exame } = exameSintetico();
  const s = reconstruir(conteudo, [{ id: "0", t: T0, tipo: "alvo", concurso: "t", dataProva: T0 + 40 * DIA }], T0);
  const ctx = contexto(s, exame, poolDe(conteudo, exame), T0);
  const pl = planoDoDia(ctx);
  assert.equal(pl.dias, 40);
  assert.equal(pl.fase, "construcao");
  assert.equal(pl.meta, 30);
  assert.ok(pl.bloco >= 8 && pl.bloco <= 30);
  assert.equal(pl.top.length, 3);
  const E = entradaDaPrevisao(s.est, exame, T0);
  const pr = projecao(ctx, E, 30, 40);
  assert.ok(pr.ajuste.every((x) => x > 0) && pr.sdExtra > 0);
});
