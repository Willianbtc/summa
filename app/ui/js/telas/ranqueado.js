// RANQUEADO — visual de liga, régua fixa e justa como a do xadrez.
import { api, h, num, pct } from "../lib/base.js";
import { emblema, linha, CORES_FAIXA } from "../lib/graficos.js";
import { S, ir } from "../app.js";

export async function render(el) {
  const [r, hist, p] = await Promise.all([
    api("rating", { usuario: S.usuario.id, concurso: S.concurso }),
    api("historico_rating", { usuario: S.usuario.id, concurso: S.concurso }),
    S.painel?.concurso?.id === S.concurso ? Promise.resolve(S.painel) : api("painel", { usuario: S.usuario.id, concurso: S.concurso }),
  ]);
  const faixas = p.faixas;
  const f = r.faixa;
  const proxima = f.max != null ? f.max : null;
  const progresso = f.divisao ? f.pdl / 100 : f.max ? (r.r - f.min) / (f.max - f.min) : 1;

  const heroi = h("div.card", { style: { display: "grid", gridTemplateColumns: "180px 1fr", gap: "28px", alignItems: "center" } },
    emblema(f.nivel, 180, r.provisorio),
    h("div",
      h("div.rotulo", r.provisorio ? "Em classificação" : "Faixa atual"),
      h("div", { style: { font: "600 34px var(--f-titulo)", color: CORES_FAIXA[f.nivel] } }, f.rotulo),
      h("div.linha", { style: { alignItems: "baseline", gap: "12px" } }, h("div.kpi.num", num(r.r)), h("span.mudo", `central ${num(r.central)} · ±${num(r.mais_menos)}`)),
      h("div.barra", { style: { marginTop: "12px", height: "8px", maxWidth: "520px" } }, h("i", { style: { width: (progresso * 100).toFixed(1) + "%", background: CORES_FAIXA[f.nivel] } })),
      h("div.mudo", { style: { fontSize: "12.5px", marginTop: "6px" } },
        f.divisao ? `${f.pdl} PDL · faltam ${num(Math.max(0, proxima - r.r))} pontos para a próxima divisão` : proxima ? `faltam ${num(Math.max(0, proxima - r.r))} pontos para a próxima faixa` : "faixa máxima"),
      r.provisorio ? h("div.aviso", { style: { marginTop: "12px", maxWidth: "620px" } }, `O rating fica provisório até a incerteza cair (±${num(r.sd, 2)} logit; precisa ≤ 0,42) e você ter 30 respostas ranqueadas (tem ${r.respostas}). Ele sobe à medida que a medida fica firme: sorte de principiante não sobe ninguém.`) : null));

  const escada = h("div.card",
    h("h3", "A escada", h("span.dir.mudo", "faixas ancoradas em desempenho real, não em porcentagem de jogadores")),
    h("div.escada", faixas.slice().reverse().map((x) => {
      const nivel = faixas.indexOf(x);
      return h("div.degrau" + (nivel === f.nivel ? ".atual" : ""),
        emblema(nivel, 40), h("div", h("div.n", { style: { color: CORES_FAIXA[nivel] } }, x.nome), h("div.mudo", { style: { fontSize: "12px" } }, `acerta ${pct(x.acerto)} das questões médias deste formato (sabe ${pct(x.saber)})`)),
        h("div.num.mudo", num(x.min) + "+"));
    })));

  const regras = h("div.card",
    h("h3", "Por que este rating é justo"),
    h("ol", { style: { margin: 0, paddingLeft: "18px", lineHeight: 1.75, color: "var(--texto-2)" } },
      h("li", h("b", "Mede habilidade, e só isso. "), "Não há MMR escondido, série de promoção, bônus de sequência nem perda amortecida. Os PDL são o próprio rating escrito de outro jeito."),
      h("li", h("b", "Régua fixa. "), "Ouro = acerta 60% das questões médias; Desafiante = 95%; Summa = 98%. Você não precisa derrubar ninguém para subir, e um Diamante de hoje vale o mesmo que o de amanhã."),
      h("li", h("b", "Conservador. "), "O número exibido é o limite inferior de 84% de confiança (θ − 1 desvio), como no TrueSkill. Pouca medida = rating baixo, mesmo acertando tudo."),
      h("li", h("b", "Só a primeira resposta conta. "), "Como nos problemas do chess.com: rever uma questão mede memória do gabarito, não habilidade. Treino e revisão não mexem no rating."),
      h("li", h("b", "Dificuldade descontada. "), "Teoria de Resposta ao Item: acertar a difícil vale mais que acertar a fácil; acertar no chute quase não prova nada; a chance de acerto ao acaso (1/5, 1/2) é descontada."),
      h("li", h("b", "Matéria sem inflar. "), "Na Ranqueada por matéria você escolhe a matéria: conta inteiro no rating dela e, no geral, só pelo peso dela na prova. Ficar forte em uma matéria não sobe as outras por tabela."),
      h("li", h("b", "Honesto com o tempo. "), "Parado, a incerteza cresce e o rating conservador cai devagar. Mestre ou acima exige um simulado completo nos últimos 21 dias.")));

  const discs = h("div.card",
    h("h3", "Por disciplina"),
    h("table.tabela", p.disciplinas.map((d) => h("tr", h("td", { style: { width: "36px" } }, emblema(d.faixa.nivel, 30)), h("td", d.nome), h("td.num", num(d.rating)), h("td", { style: { color: CORES_FAIXA[d.faixa.nivel] } }, d.faixa.rotulo),
      h("td", { style: { textAlign: "right" } }, h("button.btn.peq.fantasma", { title: "Ranqueada só desta matéria: o Summa escolhe cada questão, você para quando quiser", on: { click: () => ir("jogar", { aba: "materia", disciplina: d.id }) } }, "Jogar só esta"))))));

  el.append(heroi,
    h("div.grade.g2", { style: { marginTop: "16px" } }, h("div.card", h("h3", "Histórico"), linha(hist.map((x) => ({ x: x.t, y: x.r })), { altura: 220, faixas: faixas.map((x) => ({ y: x.min, rotulo: x.nome })) })), discs),
    h("div.grade.g2", { style: { marginTop: "16px" } }, escada, regras));
}
