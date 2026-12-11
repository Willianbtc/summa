// CONCURSOS — "Qual concurso?" (D-056). O Summa mede o atleta por assunto (nó da taxonomia),
// não por concurso: o que ele sabe vale em todos. Esta tela mostra cada concurso do banco com a
// mesma medida de hoje (acerto previsto, chance quando há medida), as inéditas à disposição e
// quanto de cada prova cai nos mesmos assuntos do concurso ativo.
// Perfil novo (D-058): sem concurso escolhido, a mesma tela vira "Para qual concurso você vai
// estudar?": prova com data primeiro, prova já aplicada por último, e em cada um para quais
// outros o mesmo estudo serve.
import { api, h, num, pct, data, erro } from "../lib/base.js";
import { S, trocarConcurso } from "../app.js";

export async function render(el) {
  const c = await api("comparar_concursos", { usuario: S.usuario.id });
  const ativo = c.concursos.find((x) => x.ativo);
  const escolher = !ativo;
  const passou = (x) => (x.horizonte?.passou ? 1 : 0);
  const porId = Object.fromEntries(c.concursos.map((x) => [x.id, x]));
  // o ativo primeiro; prova que já passou por último; no meio, o que mais se parece com o ativo
  // (sem ativo: a prova mais próxima primeiro, as sem data depois)
  const quando = (x) => (x.data_prova && !x.horizonte?.passou ? x.horizonte.dias : 1e9);
  const lista = c.concursos.slice().sort((a, b) =>
    (b.ativo - a.ativo) || (passou(a) - passou(b))
    || (escolher ? quando(a) - quando(b) : ((b.sobreposicao ?? -1) - (a.sobreposicao ?? -1)))
    || a.nome.localeCompare(b.nome, "pt-BR"));
  const semMedida = c.medidas < 10;

  el.append(h("div.card", { style: { marginBottom: "16px" } },
    h("h3", escolher ? "Para qual concurso você vai estudar?" : "Qual concurso?"),
    h("p", { style: { margin: "0 0 6px", color: "var(--texto-2)", maxWidth: "75ch" } },
      escolher
        ? "Escolha um para começar: o plano, o Fluxo e os simulados passam a mirar a prova dele. Dá para trocar quando quiser (botão Comparar, no topo) sem perder nada: o Summa mede você por assunto, então o que você aprende para um vale em todo concurso que cobra o mesmo assunto."
        : "O Summa mede você por assunto, não por concurso: o que você sabe de crase vale em qualquer prova que cobre crase. Aqui cada concurso do banco aparece com a sua medida de hoje."),
    semMedida
      ? (escolher ? null : h("div.aviso", { style: { fontSize: "13px", marginTop: "8px" } },
        `O seu acerto e a chance de aprovação aparecem com 10 respostas inéditas (você tem ${num(c.medidas)}). Até lá dá para comparar o tamanho, as regras e o conteúdo de cada prova.`))
      : c.concursos.some((x) => !x.previsao_firme)
        ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "6px", maxWidth: "75ch" } },
          "O seu nível geral vale em todos, mas a chance de cada concurso só conta as respostas nos assuntos dele: fica provisória até 30 delas e enquanto parte grande da prova não tiver nenhuma resposta sua.")
        : null));

  el.append(h("div.grade.g2.concursos", lista.map((x) => cartao(x))));

  function cartao(x) {
    const hz = x.horizonte;
    const quando = hz.passou ? h("span.chip", `prova feita em ${data(hz.passou)}`)
      : x.data_prova ? h("span.chip.info", `prova em ${data(hz.prova)} · ${num(Math.max(0, Math.ceil(hz.dias)))} dias`)
      : h("span.chip", { title: "Sem edital com data: o plano usa uma data fictícia conservadora" }, "sem data oficial");
    const pv = x.previsao;
    // D-062: o número de cada concurso só aparece com 10 respostas nos assuntos DELE
    const semX = semMedida || !pv;
    const sem = x.sem_medida || [];
    const provisoria = pv && !x.previsao_firme
      ? (x.medidas < 30 ? `Provisória: ${num(x.medidas)} respostas nos assuntos deste edital (firme com 30).` : "Provisória.")
        + (sem.length ? ` Sem nenhuma resposta sua: ${sem.map((d) => d.nome).join(", ")} (${pct(sem.reduce((a, d) => a + d.fracao, 0))} da prova).` : "")
      : null;
    const kpi = (valor, rotulo, dica) => h("div", { title: dica || "" }, h("div.kpi.p.num", valor), h("div.rotulo", rotulo));
    const regras = [
      `${num(x.questoes_prova)} questões`,
      `${num(x.disciplinas)} disciplinas`,
      x.errada_desconta ? "errada desconta" : null,
      x.redacao ? "com redação" : null,
    ].filter(Boolean).join(" · ");
    // para quais outros (com prova por vir) o mesmo estudo serve
    const parecidos = (x.parecidos || []).filter((o) => o.sobreposicao >= 0.1 && !porId[o.id]?.horizonte?.passou);
    return h("div.card" + (x.ativo ? ".concurso-ativo" : hz.passou ? ".concurso-passou" : ""),
      h("div.linha.entre", { style: { alignItems: "flex-start", gap: "10px" } },
        h("div", { style: { minWidth: 0 } },
          h("div", { style: { font: "600 18px var(--f-titulo)" } }, x.curto || x.nome),
          h("div.mudo", { style: { fontSize: "12.5px" } }, [x.banca, x.cargo].filter(Boolean).join(" · "))),
        x.ativo ? h("span.chip.certo", "treinando para este")
          : h("button.btn.peq" + (escolher && !hz.passou ? ".prim" : ""), { on: { click: async () => { try { await trocarConcurso(x.id, "painel"); } catch (e) { erro(e); } } } }, escolher ? "Começar por este" : "Treinar para este")),
      h("div.linha", { style: { gap: "6px", flexWrap: "wrap", margin: "10px 0 12px" } }, quando, h("span.mudo", { style: { fontSize: "12.5px" } }, regras)),
      semMedida ? h("div.kpis-concurso",
        kpi(num(x.ineditas), "questões para treinar", x.ineditas_da_banca ? `Do próprio concurso e ${num(x.ineditas_da_banca)} de outros concursos da mesma banca, nos assuntos deste edital` : "Questões deste concurso no banco"),
        x.ineditas_reserva ? kpi(`+${num(x.ineditas_reserva)}`, "de outras bancas", "Mesmos assuntos do edital, outra banca ou outro formato. O Fluxo as usa num assunto quando as da banca acabam ali; não entram na ranqueada nem no simulado.") : null,
        x.data_prova && !hz.passou ? kpi(num(Math.max(0, Math.ceil(hz.dias))), "dias até a prova", "Data oficial da prova") : null)
      : h("div.kpis-concurso",
        kpi(semX ? "—" : pct(x.dominio), "você acerta", semX ? `Aparece com 10 respostas inéditas nos assuntos deste edital (você tem ${num(x.medidas ?? 0)}): antes disso seria só o ponto de partida do modelo` : "Chance de acertar uma questão média deste edital, pesada pelo que cai na prova"),
        kpi(pv ? pct(pv.p_aprov) : "—", "chance de aprovação", pv ? `Monte Carlo com as regras deste edital (${num(2000)} provas simuladas)` : `Aparece com 10 respostas inéditas nos assuntos deste edital (você tem ${num(x.medidas ?? 0)})`),
        kpi(pv ? `${num(pv.nota, pv.max > 100 ? 0 : 1)}` : "—", pv ? `nota provável de ${num(pv.max)} · corte ${num(pv.corte, 1)}` : "nota provável",
          x.errada_desconta ? "Neste edital cada errada anula uma certa: a nota é menor que o acerto faz parecer" : "Mediana das provas simuladas"),
        kpi(num(x.ineditas), "inéditas para você", (x.ineditas_da_banca ? `Inclui ${num(x.ineditas_da_banca)} de outros concursos da mesma banca, nos assuntos deste edital.` : "Questões deste concurso que você nunca viu.")
          + (x.ineditas_reserva ? ` Fora essas, ${num(x.ineditas_reserva)} de outras bancas nos mesmos assuntos, que o Fluxo usa quando as da banca acabam num assunto.` : ""))),
      provisoria && !semMedida ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "10px" } }, provisoria) : null,
      hz.passou ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "12px" } },
        "A prova já foi aplicada. As questões dela continuam no banco e entram nos outros concursos quando o assunto é o mesmo.") : null,
      escolher && parecidos.length && !hz.passou ? h("div.parecidos", { title: "Quanto dos pontos das duas provas cai nos mesmos assuntos, com o peso de cada assunto nas duas" },
        "O mesmo estudo serve também para: ", parecidos.map((o) => `${o.curto} (${pct(o.sobreposicao)} em comum)`).join(" · ")) : null,
      x.sobreposicao != null && ativo ? h("div", { style: { marginTop: "14px", paddingTop: "10px", borderTop: "1px solid var(--borda)" } },
        h("div.linha.entre", { style: { fontSize: "13px" }, title: "Quanto dos pontos desta prova cai em assuntos que também caem na outra, já contando o peso de cada assunto nas duas. 100% = mesmo conteúdo com o mesmo peso." },
          h("span", `Peso em comum com ${ativo.curto || ativo.nome}`),
          h("b.num", pct(x.sobreposicao))),
        h("div.barra", { style: { margin: "6px 0" } }, h("i", { style: { width: (x.sobreposicao * 100).toFixed(1) + "%" } })),
        h("div.mudo", { style: { fontSize: "12px" } },
          x.em_comum.length
            ? ["Da prova deste concurso, cai nos mesmos assuntos: ", x.em_comum.map((d) => `${d.nome} (${pct(d.cobertura)})`).join(" · "), "."]
            : "Quase nada desta prova cai nos mesmos assuntos; o que você estuda lá ajuda aqui só pela base geral."))
        : null);
  }
}
