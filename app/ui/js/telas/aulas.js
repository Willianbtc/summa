// AULAS — as aulas visuais que a IA cria em `aulas/` (HTML com animações e simulações).
import { api, h, icone, dataHora, nativo, copiar } from "../lib/base.js";
import { S } from "../app.js";

export async function render(el) {
  const aulas = await api("aulas");
  const pedido = `Use a habilidade summa-aula: me dê uma aula visual e interativa sobre o assunto em que estou mais fraco no Summa (summa desempenho --usuario ${S.usuario.id}), com uma simulação ou animação, e salve em aulas/.`;
  el.append(
    h("div.card",
      h("h3", "Suas aulas", h("span.dir.mudo", `${aulas.length} em aulas/`)),
      aulas.length ? h("table.tabela", aulas.map((a) => h("tr",
        h("td", { style: { fontWeight: 600 } }, a.nome),
        h("td.num.mudo", dataHora(a.modificado)),
        h("td", { style: { textAlign: "right" } }, nativo.temApp ? h("button.btn.peq.prim", { on: { click: () => nativo.abrir(a.caminho) } }, "Abrir") : h("span.mono.mudo", a.caminho)))))
        : h("div.vazio", "Nenhuma aula ainda. Peça uma à sua IA (abaixo): ela cria um HTML interativo em aulas/ e ele aparece aqui.")),
    h("div.card", { style: { marginTop: "16px" } },
      h("h3", "Pedir uma aula"),
      h("p.mudo", { style: { margin: "0 0 10px" } }, pedido),
      h("button.btn.prim", { on: { click: () => copiar(pedido) } }, icone("copiar"), "Copiar pedido"),
      h("p.mudo", { style: { fontSize: "12.5px", marginTop: "10px" } }, "Depois de errar uma questão, o botão \"Engenharia reversa com a IA\" copia uma aula sob medida daquela questão.")));
}
