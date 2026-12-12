// Armazenamento local: IndexedDB, um banco por perfil. Só eventos (imutáveis) e algumas chaves.
// Nada sai do aparelho: backup e sincronização são arquivos que o próprio atleta leva.

const PREFIXO = "summa2:";
const LS_PERFIS = "summa2:perfis";
const LS_ATUAL = "summa2:perfil";

// ---------------------------------------------------------------- perfis (localStorage)

export function perfis() {
  try { return JSON.parse(localStorage.getItem(LS_PERFIS) || "[]"); } catch { return []; }
}
function gravarPerfis(lista) {
  localStorage.setItem(LS_PERFIS, JSON.stringify(lista));
}
export function perfilAtual() {
  const id = localStorage.getItem(LS_ATUAL);
  return perfis().find((p) => p.id === id) || null;
}
export function escolherPerfil(id) {
  localStorage.setItem(LS_ATUAL, id);
}
export function criarPerfil(nome) {
  const id = "p" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
  const lista = perfis();
  lista.push({ id, nome: (nome || "").trim() || "Atleta", criado: Date.now() });
  gravarPerfis(lista);
  escolherPerfil(id);
  return id;
}
export function renomearPerfil(id, nome) {
  gravarPerfis(perfis().map((p) => (p.id === id ? { ...p, nome: nome.trim() || p.nome } : p)));
}
export async function apagarPerfil(id) {
  gravarPerfis(perfis().filter((p) => p.id !== id));
  if (localStorage.getItem(LS_ATUAL) === id) localStorage.removeItem(LS_ATUAL);
  await new Promise((ok, falha) => {
    const r = indexedDB.deleteDatabase(PREFIXO + id);
    r.onsuccess = () => ok();
    r.onerror = () => falha(r.error);
    r.onblocked = () => ok();
  });
}

// ---------------------------------------------------------------- banco do perfil

function prom(req) {
  return new Promise((ok, falha) => {
    req.onsuccess = () => ok(req.result);
    req.onerror = () => falha(req.error);
  });
}

export async function abrir(perfil) {
  const db = await new Promise((ok, falha) => {
    const r = indexedDB.open(PREFIXO + perfil, 1);
    r.onupgradeneeded = () => {
      const d = r.result;
      if (!d.objectStoreNames.contains("eventos")) d.createObjectStore("eventos", { keyPath: "id" });
      if (!d.objectStoreNames.contains("kv")) d.createObjectStore("kv");
    };
    r.onsuccess = () => ok(r.result);
    r.onerror = () => falha(r.error);
  });
  // pede ao navegador para não apagar os dados quando faltar espaço
  try { await navigator.storage?.persist?.(); } catch { /* sem suporte: segue */ }
  const tx = (loja, modo = "readonly") => db.transaction(loja, modo).objectStore(loja);
  return {
    async eventos() { return prom(tx("eventos").getAll()); },
    async gravar(ev) { await prom(tx("eventos", "readwrite").put(ev)); },
    /** Grava vários (só os que ainda não existem); devolve quantos eram novos. */
    async juntar(evs) {
      const existentes = new Set(await prom(tx("eventos").getAllKeys()));
      const novos = evs.filter((e) => e && e.id && e.t && e.tipo && !existentes.has(e.id));
      if (!novos.length) return 0;
      await new Promise((ok, falha) => {
        const t = db.transaction("eventos", "readwrite");
        const st = t.objectStore("eventos");
        for (const e of novos) st.put(e);
        t.oncomplete = () => ok();
        t.onerror = () => falha(t.error);
      });
      return novos.length;
    },
    async ler(k, padrao = null) { const v = await prom(tx("kv").get(k)); return v === undefined ? padrao : v; },
    async escrever(k, v) { await prom(tx("kv", "readwrite").put(v, k)); },
    fechar() { db.close(); },
  };
}

/** Espaço usado e disponível (estimativa do navegador). */
export async function espaco() {
  try {
    const e = await navigator.storage.estimate();
    const persistente = await navigator.storage.persisted?.();
    return { usado: e.usage, cota: e.quota, persistente: !!persistente };
  } catch {
    return null;
  }
}
