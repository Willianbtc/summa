// REVISÃO — FSRS-6 por questão, mirando o dia da prova; e as PENDÊNCIAS (D-063).
import { api, h, icone, num, data } from "../lib/base.js";
import { barrinhas } from "../lib/graficos.js";
import { copiarParaIa } from "../lib/ia.js";
import { S } from "../app.js";
import { iniciarSessao } from "./jogar.js";

const MOTIVO = { erro: ["errou", "errado"], branco: ["em branco", ""], chute: ["chutou", "ouro"], ajuda: ["com dicas", "info"] };
const MOSTRAR = 40;

export async function render(el) {
  const [r, pd] = await Promise.all([
    api("revisao", { usuario: S.usuario.id, concurso: S.concurso }),
    api("pendencias", { usuario: S.usuario.id, concurso: S.concurso }).catch(() => null),
  ]);
  const quando = (p) => (p.hoje ? "volta hoje" : p.vence ? "volta " + data(p.vence) : "—");
  const cardPend = pd ? h("div.card", { style: { marginTop: "16px" } },
    h("h3", "Pendências", h("span.dir.mudo", pd.total ? `${num(pd.total)} · ${num(pd.hoje)} ${pd.hoje === 1 ? "volta" : "voltam"} hoje` : "")),
    h("p.mudo", { style: { fontSize: "12.5px", marginTop: 0 } },
      "Questão que você errou, deixou em branco, chutou ou acertou com dicas da IA. Ela volta, ela mesma (não uma irmã), no dia que o FSRS marcar, e sai da lista só quando você acerta com certeza, num outro dia e sem dicas: acerto no chute ou com dúvida não prova que você sabe, e no mesmo dia pode ser só memória da letra. Sem tempo de entender o erro na hora? Estude por aqui quando puder; o reteste vem sozinho, dentro do Fluxo."),
    pd.total
      ? [h("div.linha", { style: { gap: "6px", flexWrap: "wrap", marginBottom: "6px" } },
          Object.entries(pd.por_motivo).filter(([, n]) => n).map(([k, n]) => h("span.chip" + (MOTIVO[k]?.[1] ? "." + MOTIVO[k][1] : ""), `${MOTIVO[k]?.[0] || k}: ${num(n)}`)),
          h("div", { style: { flex: 1 } }),
          pd.hoje ? h("button.btn.prim.peq", { on: { click: () => iniciarSessao({ modo: "revisao", concurso: S.concurso }) } }, icone("revisao"), "Refazer as de hoje") : null),
        pd.itens.slice(0, MOSTRAR).map((p) => h("div.pend-linha",
          h("span.chip" + (MOTIVO[p.motivo]?.[1] ? "." + MOTIVO[p.motivo][1] : ""), { title: `Desde ${data(p.desde)} · ${p.falhas} ${p.falhas === 1 ? "falha" : "falhas"}${p.quase ? ` · ${p.quase} ${p.quase === 1 ? "acerto que ainda não quitou" : "acertos que ainda não quitaram"}` : ""}` }, MOTIVO[p.motivo]?.[0] || p.motivo),
          h("div", { style: { minWidth: 0 } },
            h("div", { style: { fontSize: "13px" } }, [p.disciplina, p.assunto].filter(Boolean).join(" · ") || p.questao, h("span.mudo", { style: { marginLeft: "8px", fontSize: "12px" } }, quando(p))),
            h("div.trecho", { title: p.trecho }, p.trecho)),
          h("button.btn.peq.fantasma", { title: "Entender o erro com a sua IA (engenharia reversa)", on: { click: () => copiarParaIa("prompt_estudo", { questao: p.questao, usuario: S.usuario.id }) } }, icone("ia"), "Estudar"))),
        pd.total > MOSTRAR ? h("div.mudo", { style: { fontSize: "12px", marginTop: "6px" } }, `Mostrando as ${MOSTRAR} que voltam primeiro, de ${num(pd.total)}.`) : null]
      : h("div.mudo", "Nenhuma pendência: tudo o que você errou ou chutou já foi refeito com certeza.")) : null;
  el.append(
    h("div.grade.g3",
      h("div.card", h("h3", "Vencidas hoje"), h("div.kpi.num", num(r.vencidas)),
        h("button.btn.prim.grande", { style: { marginTop: "14px" }, disabled: !r.vencidas, on: { click: () => iniciarSessao({ modo: "revisao", concurso: S.concurso }) } }, icone("revisao"), r.vencidas ? "Revisar agora" : "Nada vencido hoje")),
      h("div.card", h("h3", "Erros com certeza"), h("div.kpi.num", { style: { color: r.importantes ? "var(--errado)" : "" } }, num(r.importantes)),
        h("p.mudo", "Ideia errada fixada é o erro mais caro na prova. Esses voltam primeiro e com alvo de 95% de lembrança (hipercorreção).")),
      h("div.card", h("h3", "Próximos 14 dias"), barrinhas(r.carga_14_dias, { altura: 70 }), h("div.mudo", { style: { fontSize: "12px", marginTop: "6px" } }, `${num(r.total)} questões na memória`))),
    ...[cardPend].filter(Boolean),
    h("div.card", { style: { marginTop: "16px" } },
      h("h3", "Como funciona"),
      h("p", { style: { color: "var(--texto-2)", lineHeight: 1.7, margin: 0 } },
        "Cada questão que você responde ganha uma memória com estabilidade e dificuldade (FSRS-6, o algoritmo de revisão espaçada mais preciso publicado, treinado em milhões de revisões). ",
        "Ela volta quando a sua chance de lembrar cai para 90%. Sua certeza vira a nota da revisão: errou = de novo; chutou = difícil; dúvida = bom; certeza = fácil. ",
        "Erros e chutes voltam na própria questão até o acerto com certeza (pendências); o resto volta como questão irmã inédita do mesmo assunto, para a lembrança valer em questão nova. ",
        "Com data de prova, nenhuma revisão fica para depois de 2 dias antes da prova se você chegaria lá lembrando menos de 95%.")));
}
