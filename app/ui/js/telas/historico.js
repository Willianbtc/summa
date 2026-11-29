// HISTÓRICO — todas as sessões (partidas), com nota e variação de rating.
import { api, h, num, sinal, dataHora } from "../lib/base.js";
import { S, ir } from "../app.js";

const MODO = { simulado: "Simulado", "sob-medida": "Sob medida", avulsa: "Ranqueada", treino: "Treino", fracos: "Pontos fracos", revisao: "Revisão", caderno: "Caderno" };

export async function render(el) {
  const ss = await api("sessoes_recentes", { usuario: S.usuario.id, limite: 200 });
  el.append(h("div.card", h("h3", "Partidas", h("span.dir.mudo", `${ss.length} sessões`)),
    ss.length ? h("table.tabela",
      h("tr", h("th", "Quando"), h("th", "Modo"), h("th", "Questões"), h("th", "Acertos"), h("th", "Nota"), h("th", "Rating"), h("th", "Desempenho"), h("th", "")),
      ss.map((s) => {
        const d = s.rating_depois != null && s.rating_antes != null ? s.rating_depois - s.rating_antes : null;
        return h("tr.clicavel", { on: { click: () => (s.estado === "aberta" ? ir("sessao", { id: s.id }) : ir("resultado", { sessao: s.id })) } },
          h("td.num", dataHora(s.inicio)),
          h("td", MODO[s.modo] || s.modo, s.estado === "aberta" ? h("span.chip.info", { style: { marginLeft: "6px" } }, "em andamento") : s.estado === "abandonada" ? h("span.chip", { style: { marginLeft: "6px" } }, "abandonada") : null),
          h("td.num", `${s.respondidas}/${s.itens}`),
          h("td.num", s.respondidas ? `${s.acertos} (${Math.round((100 * s.acertos) / Math.max(1, s.respondidas))}%)` : "—"),
          h("td.num", s.nota ? h("span", { style: { color: s.nota.aprovado ? "var(--certo)" : "var(--errado)" } }, `${num(s.nota.pontos, 1)}/${num(s.nota.max)}`) : "—"),
          h("td.num", s.rating_depois != null ? num(s.rating_depois) : "—", d != null ? h("span.delta.num." + (d >= 0 ? "pos" : "neg"), { style: { marginLeft: "6px", fontSize: "12.5px" } }, sinal(d)) : null),
          h("td.num", s.desempenho != null ? num(s.desempenho) : "—"),
          h("td", s.estado === "aberta" ? h("span.mudo", "continuar →") : ""));
      })) : h("div.vazio", "Nenhuma partida ainda.")));
}
