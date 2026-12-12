// Utilidades dos testes: conteúdo real do disco, exames sintéticos e um atleta simulado.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { montarConteudo } from "../app/js/motor/conteudo.js";
import { prepararExame } from "../app/js/motor/spec.js";

const raiz = join(dirname(fileURLToPath(import.meta.url)), "..", "app", "conteudo");

let cache = null;
export function conteudoReal() {
  if (!cache) {
    const indice = JSON.parse(readFileSync(join(raiz, "indice.json"), "utf8"));
    const catalogo = JSON.parse(readFileSync(join(raiz, "catalogo.json"), "utf8"));
    cache = montarConteudo(indice, catalogo);
  }
  return cache;
}

/** Concurso de brinquedo: disciplinas com assuntos e um catálogo sintético com dificuldade conhecida. */
export function exameSintetico({ disc = [["lp", 10, ["a", "b"]], ["mat", 10, ["c", "d"]]], spec = {}, porAssunto = 60, tipo = "me" } = {}) {
  const s = {
    id: "t", nome: "Teste", banca: "Banca X", formato: { tipo, alternativas: tipo === "ce" ? 2 : 5 },
    pontuacao: { certa: 1, errada: 0, branco: 0 }, classificacao: { corte: 0.6, primeiro: 0.9 },
    disciplinas: disc.map(([id, n, as]) => ({ id, nome: id.toUpperCase(), questoes: n, assuntos: as.map((a) => ({ id: a, nome: a, questoes: n / as.length })) })),
    ...spec,
  };
  const catalogo = [];
  let k = 0;
  for (const [d, , as] of disc) for (const a of as) for (let i = 0; i < porAssunto; i++) {
    catalogo.push({ id: `${a}-${i}`, c: "t", d, a, n: `${d}.${a}`, tp: tipo, k: tipo === "ce" ? 2 : 5, g: "A", bn: "banca-x", o: "oficial", b: ((i % 7) - 3) * 0.4, w: 40, s: k++ % 32 });
  }
  const indice = { versao: "t", concursos: [s], provas: [], taxon: [] };
  const conteudo = montarConteudo(indice, catalogo);
  return { spec: s, catalogo, conteudo, exame: prepararExame(s, catalogo) };
}

/** Gerador simples com semente (para os testes não dependerem de Math.random). */
export function sorteador(semente = 1) {
  let x = semente >>> 0 || 1;
  return () => {
    x ^= x << 13; x >>>= 0;
    x ^= x >>> 17;
    x ^= x << 5; x >>>= 0;
    return x / 4294967296;
  };
}
