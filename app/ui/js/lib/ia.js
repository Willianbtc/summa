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

/** Pergunta qual IA o atleta usa (só na primeira vez). Devolve o modo, ou null se fechou. */
export function perguntarIa() {
  return new Promise((res) => {
    const m = modal([
      h("h2", "Qual IA você vai usar?"),
      h("p.mudo", "O Summa prepara o prompt do jeito certo para cada uma. Dá para trocar depois em IA e pasta."),
      cartoesIa(null, async (k) => { m.fechar(); try { res(await definirIa(k)); } catch (e) { erro(e); res(null); } }),
      h("div.linha", { style: { justifyContent: "flex-end", marginTop: "14px" } },
        h("button.btn.fantasma", { on: { click: () => { m.fechar(); res(null); } } }, "Agora não")),
    ]);
  });
}

/** Garante a escolha (pergunta se faltar) e copia o prompt da ação com o modo certo. */
export async function copiarParaIa(acao, args = {}) {
  let modo = modoIa();
  if (!modo) modo = await perguntarIa();
  if (!modo) return;
  try {
    const r = await api(acao, { ...args, modo });
    copiar(r.texto, IAS[modo].aviso);
  } catch (e) { erro(e); }
}
