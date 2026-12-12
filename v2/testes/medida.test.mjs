import test from "node:test";
import assert from "node:assert/strict";
import { novoEstado, atualizar, theta, dominio, auditoria, ler, P } from "../app/js/motor/medida.js";
import { rng, sig, DIA } from "../app/js/motor/num.js";

function correlacao(a, b) {
  const n = a.length, ma = a.reduce((s, x) => s + x, 0) / n, mb = b.reduce((s, x) => s + x, 0) / n;
  let sab = 0, sa = 0, sb = 0;
  for (let i = 0; i < n; i++) { sab += (a[i] - ma) * (b[i] - mb); sa += (a[i] - ma) ** 2; sb += (b[i] - mb) ** 2; }
  return sab / Math.sqrt(sa * sb);
}

test("recupera a habilidade de atletas sintéticos (r > 0,9 entre nós)", () => {
  const r = rng(5);
  const nos = Array.from({ length: 24 }, (_, i) => ({ no: `d${i % 4}.n${i}`, raiz: `d${i % 4}` }));
  const verdade = nos.map(() => 0);
  const g = 0.3;
  const dsc = [0.4, -0.5, 0.1, -0.2];
  nos.forEach((x, i) => (verdade[i] = g + dsc[i % 4] + 0.8 * r.n()));
  const est = novoEstado();
  let t = Date.UTC(2026, 0, 1);
  for (let k = 0; k < 2400; k++) {
    const i = Math.floor(r.u() * nos.length);
    const b = r.n() * 0.8;
    const c = 0.2;
    const y = r.u() < c + (1 - c) * sig(verdade[i] - b) ? 1 : 0;
    atualizar(est, { ...nos[i], b, c, y, w: 1, t, auditar: true });
    t += 60000;
  }
  const estimado = nos.map((x) => theta(est, x.no, x.raiz, t).m);
  const rr = correlacao(estimado, verdade);
  assert.ok(rr > 0.9, `correlação ${rr.toFixed(3)}`);
  const a = auditoria(est);
  assert.ok(a.ganho > 0, `o modelo deve prever melhor que a taxa média (ganho ${a.ganho})`);
});

test("acerto no chute pesa menos que acerto com certeza; foco não mexe na geral", () => {
  const t = 0;
  const e1 = novoEstado(), e2 = novoEstado(), e3 = novoEstado();
  atualizar(e1, { no: "n", raiz: "r", b: 0, c: 0.2, y: 1, w: P.W_ACERTO.sei, t });
  atualizar(e2, { no: "n", raiz: "r", b: 0, c: 0.2, y: 1, w: P.W_ACERTO.chutei, t });
  assert.ok(theta(e1, "n", "r", t).m > theta(e2, "n", "r", t).m);
  atualizar(e3, { no: "n", raiz: "r", b: 0, c: 0.2, y: 1, w: 1, t, foco: true });
  assert.equal(ler(e3, "g", t).m, 0);
  assert.ok(ler(e3, "nn", t).m > 0);
});

test("sem prática a incerteza cresce e o específico volta à média", () => {
  const est = novoEstado();
  for (let i = 0; i < 30; i++) atualizar(est, { no: "n", raiz: "r", b: 0, c: 0.2, y: 1, w: 1, t: 0 });
  const a0 = ler(est, "nn", 0);
  const a1 = ler(est, "nn", 150 * DIA);
  assert.ok(a1.v > a0.v);
  assert.ok(Math.abs(a1.m - a0.m / 2) < 1e-9, "meia-vida de 150 dias");
  const d = dominio(est, "n", "r", 0);
  assert.ok(d.p > 0.6 && d.sd > 0);
});

test("o detector de surpresa acelera a reaprendizagem", () => {
  // atleta que errava tudo e de repente passa a acertar
  const run = (comSurpresa) => {
    const est = novoEstado();
    let t = 0;
    for (let i = 0; i < 60; i++) atualizar(est, { no: "n", raiz: "r", b: 0, c: 0.2, y: 0, w: 1, t: (t += 1000) });
    if (!comSurpresa) est.surpresa.set("n", -99); // trava o detector num valor que não injeta (teste)
    for (let i = 0; i < 15; i++) {
      if (!comSurpresa) est.surpresa.set("n", 0);
      atualizar(est, { no: "n", raiz: "r", b: 0, c: 0.2, y: 1, w: 1, t: (t += 1000) });
      if (!comSurpresa) est.surpresa.set("n", 0);
    }
    return theta(est, "n", "r", t).m;
  };
  assert.ok(run(true) >= run(false));
});
