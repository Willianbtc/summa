import test from "node:test";
import assert from "node:assert/strict";
import { montarBackup, extrairBloco, interpretar } from "../app/js/dados/backup.js";

test("backup ida e volta: mesmo formato, mesmos eventos", () => {
  const evs = [{ id: "a", t: 1, tipo: "alvo", concurso: "x" }, { id: "b", t: 2, tipo: "resposta", q: "q1", marcada: "A" }];
  const r = interpretar(JSON.parse(JSON.stringify(montarBackup({ nome: "T" }, evs, null))));
  assert.equal(r.tipo, "backup");
  assert.deepEqual(r.eventos, evs);
});

test("bloco colado da IA: com cercas de código e texto em volta", () => {
  const txt = "Claro! Segue:\n```json\n<<<SUMMA\n{\"tipo\":\"redacao\",\"nota\":78,\"max\":100,\"tema\":\"Bancos\"}\nSUMMA>>>\n```\nBons estudos.";
  const r = interpretar(extrairBloco(txt));
  assert.deepEqual(r, { tipo: "redacao", nota: 78, max: 100, tema: "Bancos" });
  assert.throws(() => interpretar({ tipo: "redacao", nota: 120, max: 100 }), /inválida/);
  assert.throws(() => extrairBloco("sem bloco nenhum"), /Não achei/);
});

test("pacote: ids estáveis (o mesmo pacote não duplica) e erros por questão", () => {
  const pac = { summa: 1, tipo: "pacote", concurso: "bb-escr", questoes: [
    { disciplina: "mfin", assunto: "mfin-juros", tipo: "me", enunciado: "Quanto é 2+2?", alternativas: ["3", "4", "5", "6", "7"], correta: "B", comentario: "4." },
    { disciplina: "mfin", assunto: "mfin-juros", tipo: "ce", enunciado: "2+2=5.", correta: "E" },
    { disciplina: "mfin", tipo: "me", enunciado: "", correta: "Z" },
  ] };
  const a = interpretar(pac), b = interpretar(JSON.parse(JSON.stringify(pac)));
  assert.equal(a.tipo, "pacote");
  assert.equal(a.questoes.length, 2);
  assert.equal(a.erros.length, 1);
  assert.deepEqual(a.questoes.map((x) => x.id), b.questoes.map((x) => x.id));
  assert.equal(a.questoes[0].cat.g, "B");
  assert.equal(a.questoes[1].cat.tp, "ce");
});
