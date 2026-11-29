// REVISÃO — FSRS-6 por questão, mirando o dia da prova.
import { api, h, icone, num } from "../lib/base.js";
import { barrinhas } from "../lib/graficos.js";
import { S } from "../app.js";
import { iniciarSessao } from "./jogar.js";

export async function render(el) {
  const r = await api("revisao", { usuario: S.usuario.id, concurso: S.concurso });
  el.append(
    h("div.grade.g3",
      h("div.card", h("h3", "Vencidas hoje"), h("div.kpi.num", num(r.vencidas)),
        h("button.btn.prim.grande", { style: { marginTop: "14px" }, disabled: !r.vencidas, on: { click: () => iniciarSessao({ modo: "revisao", concurso: S.concurso }) } }, icone("revisao"), r.vencidas ? "Revisar agora" : "Nada vencido hoje")),
      h("div.card", h("h3", "Erros com certeza"), h("div.kpi.num", { style: { color: r.importantes ? "var(--errado)" : "" } }, num(r.importantes)),
        h("p.mudo", "Ideia errada fixada é o erro mais caro na prova. Esses voltam primeiro e com alvo de 95% de lembrança (hipercorreção).")),
      h("div.card", h("h3", "Próximos 14 dias"), barrinhas(r.carga_14_dias, { altura: 70 }), h("div.mudo", { style: { fontSize: "12px", marginTop: "6px" } }, `${num(r.total)} questões na memória`))),
    h("div.card", { style: { marginTop: "16px" } },
      h("h3", "Como funciona"),
      h("p", { style: { color: "var(--texto-2)", lineHeight: 1.7, margin: 0 } },
        "Cada questão que você responde ganha uma memória com estabilidade e dificuldade (FSRS-6, o algoritmo de revisão espaçada mais preciso publicado, treinado em milhões de revisões). ",
        "Ela volta quando a sua chance de lembrar cai para 90%. Sua certeza vira a nota da revisão: errou = de novo; chutou = difícil; dúvida = bom; certeza = fácil. ",
        "Com data de prova, nenhuma revisão fica para depois de 2 dias antes da prova se você chegaria lá lembrando menos de 95%.")));
}
