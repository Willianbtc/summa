// Conteúdo no navegador: índice + catálogo na abertura (≈130 KB comprimidos); o corpo das
// questões (enunciado, alternativas, comentário) em fatias, só quando a questão aparece.
// Cada arquivo vem com o hash da versão na URL: o cache do service worker guarda para sempre,
// e uma correção no conteúdo (gabarito, comentário) chega sozinha na próxima abertura.

import { montarConteudo } from "../motor/conteudo.js";
import { normalizarBanca } from "../motor/spec.js";

const BASE = new URL("../../conteudo/", import.meta.url);

// v é o começo do SHA-256 do arquivo. O CDN do GitHub Pages ignora o ?v= e já serviu arquivo de
// 0 byte depois de uma publicação (D-068): o que não bate com o hash ou não abre como JSON é
// buscado de novo pulando o cache do navegador, que de outro modo repetiria a cópia ruim. Cópia
// inteira de outra versão (o CDN a segura até 10 min depois de publicar) só vale se a certa não vier.
async function sha256(buf) {
  const d = new Uint8Array(await crypto.subtle.digest("SHA-256", buf));
  let s = "";
  for (const b of d) s += b.toString(16).padStart(2, "0");
  return s;
}

async function json(caminho, versao) {
  const url = new URL(caminho + (versao ? `?v=${versao}` : ""), BASE);
  let status = "sem resposta", outraVersao = null;
  for (const modo of versao ? ["force-cache", "reload"] : ["no-cache", "reload"]) {
    const r = await fetch(url, { cache: modo }).catch(() => null);
    if (!r) continue;
    status = r.status;
    if (!r.ok) continue;
    const buf = await r.arrayBuffer();
    let j;
    try { j = JSON.parse(new TextDecoder().decode(buf)); } catch { continue; } // vazio ou cortado: tenta de novo
    if (!versao || !globalThis.crypto?.subtle || (await sha256(buf)).startsWith(versao)) return j;
    if (!outraVersao) outraVersao = j;
  }
  if (outraVersao) return outraVersao;
  throw new Error(`Não consegui abrir ${caminho} (${status}).`);
}

/** extra = {questoes, concursos} importados pelo atleta (guardados no banco do perfil). */
export async function carregarConteudo(extra = null) {
  const indice = await json("indice.json");
  const catalogo = await json(indice.catalogo.arquivo, indice.catalogo.hash);
  const c = montarConteudo(indice, catalogo, extra);
  c.fatias = new Map();
  c.textosP = null;
  return c;
}

/** Corpo da questão: {e, alt, cm, base, prova, orgao, cargo, autor, banca, dist}. */
export async function corpo(c, id) {
  if (c.corpos.has(id)) return c.corpos.get(id);
  const i = c.porId.get(id);
  if (i == null) return null;
  const q = c.catalogo[i];
  const f = c.indice.fatias[q.s];
  if (!f) return null;
  let p = c.fatias.get(q.s);
  if (!p) {
    p = json(f.arquivo, f.hash).catch((e) => { c.fatias.delete(q.s); throw e; });
    c.fatias.set(q.s, p);
  }
  return (await p)[id] || null;
}

/** Nome de exibição de uma banca normalizada ("cebraspe" → "Cebraspe"), como as specs a escrevem. */
export function nomeDaBanca(c, bn) {
  if (!bn) return null;
  for (const s of c.specs?.values() || []) if (s.banca && normalizarBanca(s.banca) === bn) return s.banca;
  return bn.length <= 4 ? bn.toUpperCase() : bn[0].toUpperCase() + bn.slice(1);
}

/** Texto-base (para questões de interpretação): {titulo, conteudo}. */
export async function textoBase(c, tid) {
  if (!tid) return null;
  if (!c.textosP) c.textosP = json(c.indice.textos.arquivo, c.indice.textos.hash).catch((e) => { c.textosP = null; throw e; });
  return (await c.textosP)[tid] || null;
}

export const urlMidia = (caminho) => new URL(caminho, BASE).href;

/** Pré-carrega as fatias das próximas questões (o treino não espera a rede). */
export function preCarregar(c, ids) {
  for (const id of ids) corpo(c, id).catch(() => {});
}
