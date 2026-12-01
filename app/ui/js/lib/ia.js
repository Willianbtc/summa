// QUAL IA O ATLETA USA (D-040): "chat" = IA gratuita no navegador (ChatGPT, Gemini, Claude,
// Copilot…), "code" = Claude Code aberto na pasta do Summa. O Summa prepara o prompt certo para
// cada uma; a escolha fica na config do usuário e muda na tela "IA e pasta".
import { api, h, copiar, erro, modal } from "./base.js";
import { S } from "../app.js";

export const IAS = {
  chat: {
    nome: "IA gratuita",
    exemplos: "ChatGPT, Gemini, Claude, Copilot, DeepSeek…",
    texto: "Você cola o prompt na conversa e a IA dá a aula ali mesmo, em partes curtas. Não precisa instalar nada.",
    aviso: "Prompt copiado. Abra a sua IA (ChatGPT, Gemini, Claude…), cole com Ctrl+V e envie.",
  },
  code: {
    nome: "Claude Code",
    exemplos: "aberto na pasta do Summa",
    texto: "A IA lê o seu desempenho sozinha, cria aulas visuais em aulas/ e questões novas direto no Summa.",
    aviso: "Prompt copiado. Cole no Claude Code aberto na pasta do Summa.",
  },
};

/** "chat", "code" ou null (ainda não escolheu). */
export function modoIa() {
  const m = S.usuario?.config?.ia;
  return m === "chat" || m === "code" ? m : null;
}

/** Grava a escolha no usuário (vale nas próximas aberturas e para todos os botões). */
export async function definirIa(modo) {
  const r = await api("definir_ia", { usuario: S.usuario.id, ia: modo });
  S.usuario.config = { ...(S.usuario.config || {}), ia: r.ia };
  const u = (S.estado?.usuarios || []).find((x) => x.id === S.usuario.id);
  if (u) u.config = S.usuario.config;
  atualizarRotulos();
  return r.ia;
}

/** Os dois cartões de escolha (usados no modal e na tela "IA e pasta"). */
export function cartoesIa(atual, aoEscolher) {
  return h("div.escolha-ia", Object.entries(IAS).map(([k, x]) =>
    h("button.opcao-ia" + (k === atual ? ".sel" : ""), { type: "button", on: { click: () => aoEscolher(k) } },
      h("div.opcao-ia-titulo", x.nome),
      h("div.opcao-ia-ex", x.exemplos),
      h("div.opcao-ia-texto", x.texto))));
}

/** Abre a escolha de IA (o modo atual vem marcado). Grava o que o atleta escolher e devolve o modo;
 *  devolve null se ele fechou ou cancelou. Sempre pode ser chamada: a escolha nunca fica travada. */
export function escolherIa({ titulo, texto, atual = null, sair }) {
  return new Promise((res) => {
    const m = modal([
      h("h2", titulo),
      h("p.mudo", texto),
      cartoesIa(atual, async (k) => { m.fechar(); try { res(await definirIa(k)); } catch (e) { erro(e); res(null); } }),
      h("div.linha", { style: { justifyContent: "flex-end", marginTop: "14px" } },
        h("button.btn.fantasma", { on: { click: () => { m.fechar(); res(null); } } }, sair)),
    ]);
  });
}

/** Pergunta qual IA o atleta usa, na primeira vez em que um prompt é copiado. Devolve o modo, ou null. */
export function perguntarIa() {
  return escolherIa({
    titulo: "Qual IA você vai usar?",
    texto: "O Summa prepara o prompt do jeito certo para cada uma. Você pode trocar a qualquer momento: é só tocar em \"Trocar IA\" ao lado do botão.",
    sair: "Agora não",
  });
}

/** Troca de IA a qualquer momento: pergunta de novo (com o atual marcado), grava e copia o prompt
 *  da ação com a IA nova. Devolve o modo escolhido, ou null se cancelou. */
export async function trocarIa(acao, args = {}) {
  const modo = await escolherIa({
    titulo: "Trocar de IA",
    texto: "Escolha a IA que vai receber este prompt. Fica salva como a sua IA até você trocar de novo.",
    atual: modoIa(),
    sair: "Cancelar",
  });
  if (modo) await copiarComModo(acao, args, modo);
  return modo;
}

async function copiarComModo(acao, args, modo) {
  try {
    const r = await api(acao, { ...args, modo });
    copiar(r.texto, IAS[modo].aviso);
  } catch (e) { erro(e); }
}

/** Garante a escolha (pergunta se faltar) e copia o prompt da ação com o modo certo. */
export async function copiarParaIa(acao, args = {}) {
  let modo = modoIa();
  if (!modo) modo = await perguntarIa();
  if (!modo) return;
  await copiarComModo(acao, args, modo);
}

/** Rótulo do botão que mostra qual IA está valendo ("IA: Claude Code · trocar"). */
function rotuloTroca() {
  const m = modoIa();
  return m ? `IA: ${IAS[m].nome} · trocar` : "Trocar IA";
}

// Botões "Trocar IA" que estão na tela: quando a escolha muda, todos mostram a IA nova.
const botoesTroca = new Set();
function atualizarRotulos() {
  for (const b of botoesTroca) {
    if (b.isConnected) b.textContent = rotuloTroca();
    else botoesTroca.delete(b);
  }
}

/** Botão pequeno ao lado de uma ação que copia prompt: mostra a IA atual e deixa trocar na hora. */
export function botaoTrocarIa(acao, args = {}) {
  const b = h("button.btn.fantasma.peq", {
    type: "button",
    title: "Troca entre IA gratuita e Claude Code e copia o prompt com a escolha",
    on: { click: () => trocarIa(acao, args) },
  }, rotuloTroca());
  botoesTroca.add(b);
  return b;
}
