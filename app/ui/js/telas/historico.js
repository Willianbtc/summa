// HISTÓRICO — todas as sessões (partidas), com nota e variação de rating.
// Partida que não foi feita a sério (simulado largado, aberta sem querer) pode ser DESCARTADA:
// sai do rating, do domínio, da revisão e das estatísticas, sem apagar nada (D-027).
import { api, h, num, sinal, dataHora, confirmar, erro, toast, limpar } from "../lib/base.js";
import { S, ir, atualizarTopo } from "../app.js";

const MODO = { simulado: "Simulado", "sob-medida": "Sob medida", avulsa: "Ranqueada", treino: "Treino", fracos: "Pontos fracos", revisao: "Revisão", caderno: "Caderno" };

/** Pergunta e descarta uma partida. Devolve true se descartou. */
export async function descartarPartida(id) {
  const ok = await confirmar("Descartar esta partida?",
    "Ela sai do histórico e de todas as contas: rating, domínio dos assuntos, revisão e estatísticas. As questões que ficaram em branco voltam a ser inéditas. Nada é apagado: dá para restaurar no Histórico (\"mostrar descartadas\").",
    "Descartar");
  if (!ok) return false;
  try {
    await api("descartar_sessao", { sessao: id });
    S.painel = null;
    atualizarTopo();
    toast("Partida descartada: não conta mais em nada");
    return true;
  } catch (e) { erro(e); return false; }
}

export async function render(el) {
  let mostrarDescartadas = false;
  const caixa = h("div");
  el.append(caixa);
  await desenhar();

  async function desenhar() {
    const todas = await api("sessoes_recentes", { usuario: S.usuario.id, limite: 500 });
    const descartadas = todas.filter((s) => s.descartada != null);
    const ss = mostrarDescartadas ? todas : todas.filter((s) => s.descartada == null);
    const ativas = todas.length - descartadas.length;
    limpar(caixa, h("div.card",
      h("h3", "Partidas", h("span.dir.mudo", `${ativas} sessões${descartadas.length ? ` · ${descartadas.length} descartadas` : ""}`)),
      h("div.linha", { style: { flexWrap: "wrap", gap: "8px", marginBottom: "10px" } },
        h("div.mudo", { style: { fontSize: "12.5px", flex: 1, minWidth: "260px" } }, "Abriu e não fez a sério? Descarte a partida: ela deixa de contar no rating, no domínio, na revisão e nas estatísticas."),
        descartadas.length ? h("button.btn.peq.fantasma", { on: { click: () => { mostrarDescartadas = !mostrarDescartadas; desenhar(); } } }, mostrarDescartadas ? "Esconder descartadas" : `Mostrar descartadas (${descartadas.length})`) : null,
        ativas ? h("button.btn.peq", { on: { click: () => zerar(ativas) } }, "Descartar todo o histórico") : null),
      ss.length ? h("table.tabela",
        h("tr", h("th", "Quando"), h("th", "Modo"), h("th", "Questões"), h("th", "Acertos"), h("th", "Nota"), h("th", "Rating"), h("th", "Desempenho"), h("th", "")),
        ss.map((s) => {
          const fora = s.descartada != null;
          const d = s.rating_depois != null && s.rating_antes != null ? s.rating_depois - s.rating_antes : null;
          const acao = fora
            ? h("button.btn.peq.fantasma", { on: { click: async (e) => { e.stopPropagation(); try { await api("restaurar_sessao", { sessao: s.id }); S.painel = null; atualizarTopo(); toast("Partida restaurada: volta a contar"); desenhar(); } catch (er) { erro(er); } } } }, "Restaurar")
            : h("button.btn.peq.fantasma", { title: "Tirar do histórico e das contas", on: { click: async (e) => { e.stopPropagation(); if (await descartarPartida(s.id)) desenhar(); } } }, "Descartar");
          return h("tr.clicavel", { style: fora ? { opacity: 0.5 } : null, on: { click: () => (s.estado === "aberta" && !fora ? ir("sessao", { id: s.id }) : ir("resultado", { sessao: s.id })) } },
            h("td.num", dataHora(s.inicio)),
            h("td", MODO[s.modo] || s.modo,
              fora ? h("span.chip", { style: { marginLeft: "6px" } }, "descartada")
                : s.estado === "aberta" ? h("span.chip.info", { style: { marginLeft: "6px" } }, "em andamento")
                : s.estado === "abandonada" ? h("span.chip", { style: { marginLeft: "6px" } }, "abandonada") : null),
            h("td.num", `${s.respondidas}/${s.itens}`),
            h("td.num", s.respondidas ? `${s.acertos} (${Math.round((100 * s.acertos) / Math.max(1, s.respondidas))}%)` : "—"),
            h("td.num", s.nota ? h("span", { style: { color: s.nota.aprovado ? "var(--certo)" : "var(--errado)" } }, `${num(s.nota.pontos, 1)}/${num(s.nota.max)}`) : "—"),
            h("td.num", s.rating_depois != null ? num(s.rating_depois) : "—", d != null ? h("span.delta.num." + (d >= 0 ? "pos" : "neg"), { style: { marginLeft: "6px", fontSize: "12.5px" } }, sinal(d)) : null),
            h("td.num", s.desempenho != null ? num(s.desempenho) : "—"),
            h("td", { style: { textAlign: "right", whiteSpace: "nowrap" } }, s.estado === "aberta" && !fora ? h("span.mudo", { style: { marginRight: "8px" } }, "continuar →") : null, acao));
        })) : h("div.vazio", descartadas.length ? "Nenhuma partida valendo. As descartadas estão escondidas." : "Nenhuma partida ainda.")));
  }

  async function zerar(n) {
    const ok = await confirmar("Descartar todo o histórico?",
      `As ${n} partidas saem de todas as contas e você recomeça do zero (rating, domínio, revisão e estatísticas). As questões que você respondeu de verdade continuam "já vistas" para o rating ser justo; as que ficaram em branco voltam a ser inéditas. Nada é apagado: cada partida pode ser restaurada depois.`,
      "Descartar tudo");
    if (!ok) return;
    try {
      const r = await api("descartar_historico", { usuario: S.usuario.id });
      S.painel = null;
      atualizarTopo();
      toast(`${r.descartadas} partidas descartadas: recomeço do zero`);
      desenhar();
    } catch (e) { erro(e); }
  }
}
