// Aulas ligadas a questões: abrir, continuar com a IA e a caixa "Esta questão tem N aula(s)".
// A aula contém o gabarito: quem chama a caixa só a mostra DEPOIS de o atleta responder.
import { api, h, icone, nativo, copiar, confirmar, erro } from "./base.js";
import { S } from "../app.js";
import { copiarParaIa, botaoTrocarIa } from "./ia.js";

/** Abre a aula (no app: navegador padrão; no `summa servir`: nova aba isolada). */
export async function abrirAula(a) {
  const pend = a.nao_respondidas || [];
  if (pend.length) {
    const ok = await confirmar("Esta aula revela o gabarito",
      `Você ainda não respondeu ${pend.length === 1 ? "a questão" : "as questões"} ${pend.join(", ")}. Se abrir agora, a primeira resposta deixa de medir o seu nível de verdade. Abrir mesmo assim?`,
      "Abrir");
    if (!ok) return;
  }
  if (nativo.temApp) return nativo.abrir(a.caminho);
  window.open("/aulas/" + encodeURIComponent(a.arquivo), "_blank", "noopener");
}

/** Copia o prompt para continuar a aula: no Claude Code, reabre o arquivo e atualiza os metadados; na IA
 *  gratuita, leva o texto da aula dentro do prompt. */
export async function continuarAula(a) {
  await copiarParaIa("prompt_aula", { arquivo: a.arquivo, usuario: S.usuario?.id });
}

export const ESTADOS = { "em-andamento": ["em andamento", "info"], concluida: ["concluída", "certo"] };

/** Chip do estado da aula (ou "sem vínculo" para aula sem metadados). */
export function chipEstado(a) {
  if (a.erro) return h("span.chip.errado", { title: a.erro }, "metadados com erro");
  const e = ESTADOS[a.estado];
  if (e) return h("span.chip." + e[1], e[0]);
  if (!a.vinculada) return h("span.chip", { title: "Aula sem o bloco summa-aula: não está ligada a questão, assunto nem concurso" }, "sem vínculo");
  return a.estado ? h("span.chip", a.estado) : null;
}

/** Caixa que se preenche sozinha com as aulas da questão (vazia se não houver nenhuma). */
export function caixaAulasDaQuestao(questao, cache = {}) {
  const caixa = h("div");
  const desenhar = (aulas) => {
    if (!aulas.length) return;
    caixa.append(h("div.aulas-q",
      h("div.linha", icone("ia"), h("strong", aulas.length === 1 ? "Esta questão tem 1 aula" : `Esta questão tem ${aulas.length} aulas`)),
      aulas.map((a) => h("div.linha.aula-q",
        h("span", { style: { flex: 1, minWidth: 0 } }, a.titulo, a.continuacao && a.estado !== "concluida" ? h("span.mudo", { style: { fontSize: "12px", marginLeft: "8px" } }, "falta: " + a.continuacao) : null),
        chipEstado(a),
        h("button.btn.peq.prim", { on: { click: () => abrirAula(a) } }, "Abrir"),
        h("button.btn.peq", { on: { click: () => continuarAula(a) } }, icone("copiar"), "Continuar com a IA"),
        botaoTrocarIa("prompt_aula", { arquivo: a.arquivo, usuario: S.usuario?.id })))));
  };
  if (cache.aulas) desenhar(cache.aulas);
  else api("aulas_da_questao", { questao, usuario: S.usuario?.id }).then((v) => { cache.aulas = v; desenhar(v); }).catch(() => {});
  return caixa;
}
