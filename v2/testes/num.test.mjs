import test from "node:test";
import assert from "node:assert/strict";
import { rng, fnv1a, quantil, sigInt, sig, acumular, novoId, diaLocal } from "../app/js/motor/num.js";

test("rng é reproduzível e a normal tem média 0 e desvio 1", () => {
  const a = rng(42), b = rng(42);
  for (let i = 0; i < 100; i++) assert.equal(a.u(), b.u());
  const r = rng(7);
  let s = 0, s2 = 0;
  const n = 200000;
  for (let i = 0; i < n; i++) { const x = r.n(); s += x; s2 += x * x; }
  assert.ok(Math.abs(s / n) < 0.01);
  assert.ok(Math.abs(Math.sqrt(s2 / n) - 1) < 0.01);
});

test("Dirichlet soma 1 e respeita a média", () => {
  const r = rng(3);
  const media = [0.5, 0.3, 0.2];
  const out = new Float64Array(3);
  const acc = [0, 0, 0];
  for (let i = 0; i < 20000; i++) {
    r.dirichlet(media, 30, out);
    assert.ok(Math.abs(out[0] + out[1] + out[2] - 1) < 1e-9);
    for (let j = 0; j < 3; j++) acc[j] += out[j];
  }
  for (let j = 0; j < 3; j++) assert.ok(Math.abs(acc[j] / 20000 - media[j]) < 0.01);
});

test("Gama com k < 1 tem a média certa", () => {
  const r = rng(11);
  let s = 0;
  for (let i = 0; i < 100000; i++) s += r.gama(0.4);
  assert.ok(Math.abs(s / 100000 - 0.4) < 0.01);
});

test("FNV-1a igual ao do gerador de conteúdo (Python)", () => {
  assert.equal(fnv1a(""), 0x811c9dc5);
  assert.equal(fnv1a("a"), 0xe40c292c);
  assert.equal(fnv1a("foobar"), 0xbf9cf968);
});

test("probit de MacKay: incerteza puxa a chance para 50%", () => {
  assert.equal(sigInt(0, 5), 0.5);
  assert.ok(sigInt(2, 0) === sig(2));
  assert.ok(sigInt(2, 3) < sig(2) && sigInt(2, 3) > 0.5);
});

test("quantil, acumular, id e dia local", () => {
  assert.equal(quantil([1, 2, 3, 4], 0.5), 2.5);
  assert.deepEqual(Array.from(acumular([1, 0, 2])), [1, 1, 3]);
  const id1 = novoId(1000), id2 = novoId(2000);
  assert.ok(id1 < id2 && id1.length === 18);
  assert.equal(diaLocal(new Date(2026, 11, 12, 23, 59).getTime()), 20261212);
});
