import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { createHash } from "node:crypto";
import { join, relative, extname } from "node:path";
import { fileURLToPath } from "node:url";

const APP = fileURLToPath(new URL("../app/", import.meta.url));
const EXT = new Set([".js", ".css", ".html", ".webmanifest", ".png", ".svg"]);

function listar(dir) {
  const out = [];
  for (const n of readdirSync(dir)) {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) out.push(...listar(p));
    else out.push(p);
  }
  return out;
}

test("sw.js está em dia com a casca (rode ferramentas/montar_sw.py depois de mexer em app/)", () => {
  // mesma ordem do Python: sorted() por caminho completo
  const rels = listar(APP).map((p) => relative(APP, p).split("\\").join("/"))
    .filter((r) => !r.startsWith("conteudo/") && r !== "sw.js" && EXT.has(extname(r)))
    .sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  const h = createHash("sha256");
  // mesma conta do montar_sw.py: CRLF vira LF antes do carimbo (Windows e servidor dão a mesma versão)
  for (const r of rels) { h.update(r); h.update(readFileSync(join(APP, r)).toString("latin1").replace(/\r\n/g, "\n"), "latin1"); }
  const sw = readFileSync(join(APP, "sw.js"), "utf8");
  const lista = JSON.parse(sw.match(/const CASCA = (\[[\s\S]*?\]);/)[1].replace(/,\s*\]/, "]"));
  assert.deepEqual(lista, rels);
  assert.ok(sw.includes(`const VERSAO = "summa2-${h.digest("hex").slice(0, 10)}"`), "versão do sw.js desatualizada");
});

test("toda importação relativa do app aponta para um arquivo que existe", () => {
  for (const p of listar(join(APP, "js"))) {
    if (extname(p) !== ".js") continue;
    const src = readFileSync(p, "utf8");
    for (const m of src.matchAll(/(?:import|from)\s*\(?\s*["'](\.{1,2}\/[^"']+)["']/g)) {
      const alvo = join(p, "..", m[1]);
      assert.ok(statSync(alvo, { throwIfNoEntry: false })?.isFile(), `${relative(APP, p)} importa ${m[1]}, que não existe`);
    }
  }
});

test("todo nome importado existe no módulo de origem", () => {
  const exportsDe = new Map();
  const exportados = (arq) => {
    if (exportsDe.has(arq)) return exportsDe.get(arq);
    const src = readFileSync(arq, "utf8");
    const nomes = new Set();
    for (const m of src.matchAll(/export\s+(?:async\s+)?(?:function\*?|const|let|class)\s+([\w$]+)/g)) nomes.add(m[1]);
    for (const m of src.matchAll(/export\s*\{([^}]+)\}/g)) for (const p of m[1].split(",")) { const n = p.trim().split(/\s+as\s+/).pop().trim(); if (n) nomes.add(n); }
    if (/export\s+default/.test(src)) nomes.add("default");
    exportsDe.set(arq, nomes);
    return nomes;
  };
  const erros = [];
  for (const p of listar(join(APP, "js"))) {
    if (extname(p) !== ".js") continue;
    const src = readFileSync(p, "utf8");
    for (const m of src.matchAll(/import\s*\{([^}]+)\}\s*from\s*["'](\.{1,2}\/[^"']+)["']/g)) {
      const alvo = join(p, "..", m[2]);
      const nomes = exportados(alvo);
      for (const parte of m[1].split(",")) {
        const n = parte.trim().split(/\s+as\s+/)[0].trim();
        if (n && !nomes.has(n)) erros.push(`${relative(APP, p)}: "${n}" não é exportado por ${m[2]}`);
      }
    }
  }
  assert.deepEqual(erros, []);
});
