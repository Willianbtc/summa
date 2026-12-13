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
  // o service worker só instala o que bater com estes hashes (D-068). Bytes crus: no GitHub este
  // teste roda na mesma cópia que vai ao ar, então hash que não bate barra a publicação.
  const hashes = JSON.parse(sw.match(/const HASH = (\{[\s\S]*?\});/)[1].replace(/,\s*\}/, "}"));
  assert.deepEqual(Object.keys(hashes), rels, "HASH precisa ter exatamente os arquivos da casca");
  for (const r of rels) {
    const esperado = createHash("sha256").update(readFileSync(join(APP, r))).digest("hex").slice(0, 16);
    assert.equal(hashes[r], esperado, `hash de ${r} desatualizado (rode ferramentas/montar_sw.py)`);
  }
});

test("o service worker confere tudo o que guarda (D-068)", () => {
  const sw = readFileSync(join(APP, "sw.js"), "utf8");
  assert.ok(!/\.addAll\(/.test(sw), "addAll guardaria sem conferir");
  assert.match(sw, /baixarConferido\(u, h\)/, "a instalação baixa a casca conferindo o hash");
  assert.match(sw, /\["\.\/", HASH\["index\.html"\]\]/, "a página inicial (./) é conferida com o hash do index.html");
  assert.match(sw, /if \(await conferido\(req, r\)\)|if \(!\(await conferido\(req, r\)\)\)/, "o conteúdo só entra no cache conferido");
  assert.match(sw, /Array\.isArray\(j\.fatias\)/, "o índice só entra no cache se vier inteiro");
  assert.match(sw, /if \(await conferido\(req, c\)\) return c;/, "a cópia já guardada também é conferida antes de servir");
  // a página pergunta a versão antes de oferecer "Atualizar"; um sw.js vazio não responde
  assert.match(sw, /tipo === "versao"\) e\.ports\[0\]\?\.postMessage\(VERSAO\)/, "o service worker responde a própria versão");
  const app = readFileSync(join(APP, "js", "app.js"), "utf8");
  assert.match(app, /postMessage\(\{ tipo: "versao" \}/, "a página confere a versão nova antes do Atualizar");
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
