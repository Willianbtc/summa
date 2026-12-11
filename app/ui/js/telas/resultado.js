// RESULTADO de uma sessão: nota pela regra da banca, rating antes/depois, desempenho e correção.
import { api, h, icone, num, pct, sinal, duracao, dataHora, erro, toast, confirmar } from "../lib/base.js";
import { emblema, CORES_FAIXA } from "../lib/graficos.js";
import { caixaAulasDaQuestao } from "../lib/aulas.js";
import { caixaArmadilha, rotuloArmadilha } from "../lib/base.js";
import { S, ir, atualizarTopo } from "../app.js";
import { iniciarSessao } from "./jogar.js";
import { descartarPartida } from "./historico.js";
import { copiarParaIa } from "../lib/ia.js";

export async function render(el, params) {
  const s = params.dados || (await api("sessao", { sessao: params.sessao }));
  // Fora da prova (treino, caderno, ranqueada, Fluxo), a lista é aberta: a que você não abriu
  // não está "em branco", só ficou para depois (e continua inédita). Contam só as feitas.
  const todos = s.itens || [];
  const itens = s.feedback_imediato ? todos.filter((q) => q.resposta?.id) : todos;
  const naoFeitas = todos.length - itens.length;
  const obj = itens.filter((q) => q.tipo === "me" || q.tipo === "ce");
  const certas = obj.filter((q) => q.resposta?.y === 1).length;
  const erradas = obj.filter((q) => q.resposta?.marcada && q.resposta?.y === 0).length;
  const devolvidas = itens.filter((q) => q.resposta?.devolvida != null).length;
  const brancas = obj.length - certas - erradas - obj.filter((q) => q.resposta?.devolvida != null).length;
  // "Não li" (D-034): partida encerrada, resposta gravada e ainda não devolvida
  const podeDevolver = (q) => s.estado !== "aberta" && q.resposta?.id && q.resposta?.devolvida == null;
  const devolviveis = itens.filter(podeDevolver);
  const tempo = itens.reduce((t, q) => t + (q.resposta?.ms || 0), 0);
  const n = s.nota;
  let ratingNovo = null;
  try { if (s.concurso) ratingNovo = await api("rating", { usuario: S.usuario.id, concurso: s.concurso }); } catch {}
  const delta = s.rating_depois != null && s.rating_antes != null ? s.rating_depois - s.rating_antes : null;
  // D-063: no Fluxo, o próximo passo é o do treinador (o mesmo do painel)
  const fluxo = s.modo === "fluxo";
  let px = null;
  if (fluxo && s.concurso && s.descartada == null) { try { px = await api("proximo_passo", { usuario: S.usuario.id, concurso: s.concurso }); } catch {} }
  // D-063: o que ficou pendente nesta partida (errou, branco, chute): volta na própria questão
  const pendentes = s.feedback_imediato && s.descartada == null
    ? obj.filter((q) => q.resposta?.devolvida == null && (q.resposta?.y !== 1 || q.resposta?.certeza === 0)).length : 0;
  const acaoPx = px && {
    fluxo: () => iniciarSessao({ modo: "fluxo", concurso: s.concurso }),
    revisao: () => iniciarSessao({ modo: "revisao", concurso: s.concurso }),
    avulsa: () => iniciarSessao({ modo: "avulsa", concurso: s.concurso }),
    fim: () => iniciarSessao({ modo: "fluxo", concurso: s.concurso }),
  }[px.acao];

  const topo = h("div.grade.g3",
    h("div.card",
      h("h3", n ? (n.parcial ? "Nota do treino" : "Nota (regra da banca)") : "Resultado"),
      n ? h("div", h("div.linha", { style: { alignItems: "baseline", gap: "10px" } }, h("div.kpi.num", num(n.final_ ?? n.pontos, 2)), h("span.mudo", "de " + num(n.max, 0))),
        // D-042: treino curto (aula, mini simulado) não é prova; os mínimos do edital valem para a prova inteira
        n.parcial
          ? h("div.mudo", { style: { marginTop: "6px", fontSize: "12.5px" } },
            `Treino: ${obj.length} de ${num(n.questoes_edital, 0)} questões da prova. Habilitado ou eliminado só se julga numa prova com pelo menos 80% das questões do edital.`)
          : h("div", { style: { marginTop: "6px", fontWeight: 600, color: n.aprovado ? "var(--certo)" : "var(--errado)" } }, n.aprovado ? (n.pendente ? "Habilitado na objetiva (redação pendente)" : "Habilitado") : "Eliminado"),
        (n.motivos || []).map((m) => h("div.mudo", { style: { fontSize: "12.5px" } }, "· " + m)))
        : h("div.kpi.num", `${certas}/${obj.length}`),
      h("div.linha", { style: { marginTop: "12px", gap: "6px 14px", flexWrap: "wrap", whiteSpace: "nowrap" } },
        h("span.certo.num", `✓ ${certas}`), h("span.errado.num", `✗ ${erradas}`), brancas || !s.feedback_imediato ? h("span.mudo.num", `○ ${brancas} em branco`) : null,
        devolvidas ? h("span.mudo.num", { title: "Questões que você disse não ter lido: fora das contas e inéditas de novo" }, `↩ ${devolvidas} devolvida${devolvidas > 1 ? "s" : ""}`) : null,
        h("span.mudo.num", `⏱ ${duracao(tempo)}`)),
      naoFeitas > 0 ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "8px" } },
        `${naoFeitas} da lista ficaram para depois: não contam em nada e continuam inéditas.`) : null,
      s.nao_alcancadas ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "8px" }, title: "Na psicometria, questão não alcançada não mede o que você sabe" },
        `${s.nao_alcancadas} em branco depois da última que você tocou: contam na nota, como na prova real, mas não no rating nem no domínio (você não chegou nelas). Voltam como inéditas.`) : null),
    h("div.card",
      h("h3", "Rating"),
      ratingNovo ? h("div.linha", { style: { gap: "16px" } }, emblema(ratingNovo.faixa.nivel, 84, ratingNovo.provisorio),
        h("div", h("div.kpi.m.num", num(ratingNovo.r)), delta != null ? h("div.delta.num." + (delta >= 0 ? "pos" : "neg"), sinal(delta) + " nesta sessão") : null,
          h("div", { style: { color: CORES_FAIXA[ratingNovo.faixa.nivel], fontWeight: 600 } }, ratingNovo.faixa.rotulo))) : h("div.mudo", "—"),
      s.desempenho != null ? h("div.mudo", { style: { marginTop: "10px", fontSize: "12.5px" } }, `Rating de desempenho só desta partida: `, h("b.num", { style: { color: "var(--texto)" } }, num(s.desempenho))) : null),
    h("div.card",
      h("h3", "Próximo passo"),
      px ? h("div", { style: { marginBottom: "10px" } }, h("div", { style: { fontWeight: 600 } }, px.titulo), h("div.mudo", { style: { fontSize: "12.5px", marginTop: "4px" } }, px.texto)) : null,
      h("div.col",
        px && acaoPx ? h("button.btn" + (px.acao === "fim" ? "" : ".prim"), { on: { click: acaoPx } }, icone(px.acao === "revisao" ? "revisao" : px.acao === "avulsa" ? "raio" : "jogar"), px.botao) : null,
        !fluxo && erradas + brancas > 0 ? h("button.btn.prim", { title: "Agora, para fixar. A pendência só sai com o acerto com certeza num outro dia", on: { click: () => criarRevisao() } }, icone("revisao"), `Treinar as ${erradas + brancas} que não acertou`) : null,
        h("button.btn" + (px?.acao === "fim" ? ".prim" : ""), { on: { click: () => ir("painel") } }, icone("painel"), "Voltar ao painel"),
        fluxo ? null : h("button.btn.fantasma", { on: { click: () => ir("jogar") } }, icone("jogar"), "Jogar de novo"),
        s.descartada == null ? h("button.btn.fantasma", { title: "Não fez a sério? Tira esta partida de todas as contas", on: { click: async () => { if (await descartarPartida(s.id)) ir("historico"); } } }, "Descartar esta partida") : h("div.mudo", "Partida descartada: não conta em nada."),
        devolviveis.length > 1 ? h("button.btn.fantasma", { title: "Marcou sem ler? As questões voltam a ser inéditas", on: { click: () => devolverTodas() } }, "Não li nenhuma: devolver todas") : null),
      h("div.mudo", { style: { fontSize: "12px", marginTop: "10px" } }, pendentes
        ? [h("b", { style: { color: "var(--texto)" } }, `${pendentes} ${pendentes === 1 ? "ficou pendente" : "ficaram pendentes"}`),
          " (errou, deixou em branco ou chutou): volta, a própria questão, a partir de amanhã, até você acertar com certeza. Sem tempo de entender agora? Ficam na lista de ",
          h("a", { href: "#", on: { click: (e) => { e.preventDefault(); ir("revisao"); } } }, "pendências"), "."]
        : "As erradas já entraram na revisão FSRS: voltam no momento certo.")));

  async function devolver(q, desfazer = false) {
    try {
      await api("devolver", { respostas: [q.resposta.id], desfazer });
      S.painel = null;
      atualizarTopo();
      toast(desfazer ? "Devolução desfeita: a resposta volta a contar" : "Questão devolvida: inédita de novo, fora de todas as contas");
      ir("resultado", { sessao: s.id });
    } catch (e) { erro(e); }
  }

  async function devolverTodas() {
    const ok = await confirmar("Devolver todas as questões desta partida?",
      `As ${devolviveis.length} respostas saem de todas as contas (rating, domínio, revisão, estatísticas), as questões voltam a ser inéditas e o gabarito delas some desta tela. Dá para desfazer uma a uma. Se você leu alguma e lembra do gabarito, devolvê-la só engana o seu próprio rating.`,
      "Devolver todas");
    if (!ok) return;
    try {
      await api("devolver", { sessao: s.id });
      S.painel = null;
      atualizarTopo();
      toast("Questões devolvidas: voltam como inéditas");
      ir("resultado", { sessao: s.id });
    } catch (e) { erro(e); }
  }

  async function criarRevisao() {
    const ids = obj.filter((q) => q.resposta?.y !== 1).map((q) => q.id);
    try {
      const c = await api("criar_caderno", { usuario: S.usuario.id, nome: `Erros — sessão ${s.id} (${dataHora(s.inicio)})`, ids });
      iniciarSessao({ modo: "caderno", caderno: c.id, concurso: s.concurso });
    } catch (e) { erro(e); }
  }

  const discs = n ? Object.entries(n.por_disc || {}) : [];
  const nomeDisc = Object.fromEntries(itens.filter((q) => q.disciplina).map((q) => [q.disciplina, q.disciplina_nome || q.disciplina]));
  const tabelaDisc = discs.length ? h("div.card", { style: { marginTop: "16px" } },
    h("h3", "Por disciplina"),
    h("table.tabela", h("tr", h("th", "Disciplina"), h("th", "Pontos"), h("th", "Acertos"), h("th", "Erros"), h("th", "Branco"), h("th", "Aproveitamento")),
      discs.map(([d, x]) => h("tr", h("td", nomeDisc[d] || d), h("td.num", `${num(x.pontos, 1)} / ${num(x.max)}`), h("td.num.certo", x.acertos), h("td.num.errado", x.erros), h("td.num.mudo", x.brancos),
        h("td", { style: { width: "28%" } }, h("div.barra", h("i", { style: { width: pct(Math.max(0, x.pontos) / Math.max(1, x.max)).replace(",", "."), background: "var(--ouro)" } })))))),
    (n.blocos || []).length ? h("div.linha", { style: { marginTop: "10px", flexWrap: "wrap" } }, n.blocos.map((b) => h("span.chip." + (b.ok ? "certo" : "errado"), `${b.nome}: ${num(b.pontos, 1)} (mín. ${num(b.minimo, 1)})`))) : null) : null;

  // ONDE FOI O TEMPO (D-045): cada disciplina contra o passo da prova
  const orc = s.ritmo?.orcamento_ms;
  const comTempo = obj.map((q, i) => ({ q, i, ms: q.resposta?.ms || 0 })).filter((x) => x.ms > 0 && x.q.resposta?.devolvida == null);
  let cardTempo = null;
  if (orc && comTempo.length) {
    const grupos = new Map();
    for (const x of comTempo) {
      const nome = x.q.disciplina_nome || x.q.disciplina || "—";
      const g = grupos.get(nome) || { n: 0, ms: 0 };
      g.n++; g.ms += x.ms;
      grupos.set(nome, g);
    }
    const ordem = [...grupos.entries()].sort((a, b) => b[1].ms / b[1].n - a[1].ms / a[1].n);
    const lentas = comTempo.filter((x) => x.ms > 2 * orc).map((x) => itens.indexOf(x.q) + 1);
    const cor = (m) => (m > orc * 1.15 ? "var(--errado)" : m > orc ? "var(--ouro)" : "var(--certo)");
    cardTempo = h("div.card", { style: { marginTop: "16px" } },
      h("h3", "Onde foi o tempo"),
      h("p.mudo", { style: { fontSize: "12.5px", marginTop: 0 } },
        `Passo da prova: ${duracao(orc)} por questão${s.ritmo.reserva_ms ? ` (a duração menos ${Math.round(s.ritmo.reserva_ms / 60000)} minutos de reserva para o cartão-resposta, dividida pelas questões)` : " (a duração da prova dividida pelas questões)"}. Verde: dentro do passo. Vermelho: devagar demais para a prova.`),
      h("table.tabela", h("tr", h("th", "Disciplina"), h("th", "Questões"), h("th", "Tempo"), h("th", "Por questão"), h("th", "")),
        ordem.map(([nome, g]) => {
          const m = g.ms / g.n;
          return h("tr", h("td", nome), h("td.num", g.n), h("td.num.mudo", duracao(g.ms)),
            h("td.num", { style: { color: cor(m), fontWeight: 600 } }, duracao(m)),
            h("td", { style: { width: "28%" } }, h("div.barra", h("i", { style: { width: Math.min(100, (m / (2 * orc)) * 100).toFixed(1) + "%", background: cor(m) } }))));
        })),
      lentas.length ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "10px" } },
        `Passaram do dobro do passo: ${lentas.map((k) => "#" + k).join(", ")}. Na prova, a questão que trava assim se pula: marque um palpite, anote o número e volte no fim.`) : null);
  }

  const lista = h("div.card", { style: { marginTop: "16px" } },
    h("h3", "Correção questão a questão"),
    devolviveis.length || devolvidas ? h("p.mudo", { style: { fontSize: "12.5px", marginTop: 0 } },
      "Marcou alguma sem ler? Use \"Não li\": a resposta sai de todas as contas e a questão volta a ser inédita (o gabarito dela some daqui). Só vale para a que você não leu de verdade; se leu e lembra do gabarito, devolver engana só o seu rating.") : null,
    h("table.tabela", h("tr", h("th", "#"), h("th", "Assunto"), h("th", "Sua"), h("th", "Gabarito"), h("th", "Tempo"), h("th", "")),
      itens.map((q, i) => h("tr.clicavel", { on: { click: () => verQuestao(q) } },
        h("td.num", i + 1),
        h("td", q.assunto_nome || q.taxon_caminho?.slice(-1)[0] || "—"),
        h("td.num", { style: { color: q.resposta?.devolvida != null ? "var(--mudo)" : q.resposta?.y === 1 ? "var(--certo)" : q.resposta?.marcada ? "var(--errado)" : "var(--mudo)" } }, q.tipo === "disc" || q.tipo === "red" ? "texto" : q.resposta?.marcada || "—"),
        h("td.num", q.correta || "—"),
        h("td.num", { style: { color: orc && q.resposta?.ms > 2 * orc ? "var(--errado)" : "var(--mudo)" } }, q.resposta?.ms ? duracao(q.resposta.ms) : "—"),
        h("td", { style: { textAlign: "right", whiteSpace: "nowrap" } },
          q.resposta?.certeza === 0 && q.resposta?.devolvida == null ? h("span.chip", "chute") : null,
          q.resposta?.devolvida != null
            ? [h("span.chip", { style: { marginLeft: "6px" } }, "devolvida"),
               h("button.btn.peq.fantasma", { title: "A resposta volta a contar", on: { click: (e) => { e.stopPropagation(); devolver(q, true); } } }, "Desfazer")]
            : podeDevolver(q) ? h("button.btn.peq.fantasma", { title: "Marquei sem ler: devolver a questão (volta a ser inédita)", on: { click: (e) => { e.stopPropagation(); devolver(q); } } }, "Não li") : null)))));

  function verQuestao(q) {
    import("../lib/base.js").then(({ modal, texto }) => {
      modal([h("div.mudo", { style: { fontSize: "12px" } }, [q.banca, q.ano, q.disciplina_nome].filter(Boolean).join(" · ")),
        q.texto?.conteudo ? h("details", h("summary.mudo", "Texto-base"), h("div.texto-base", { style: { maxHeight: "260px", position: "static" } }, texto(q.texto.conteudo, { numerar: true }))) : null,
        h("div.enunciado", { style: { marginTop: "10px" } }, texto(q.enunciado)),
        q.alternativas ? h("div.alts", Object.entries(q.alternativas).map(([L, t]) => h("div.alt.trava" + (L === q.correta ? ".certa" : L === q.resposta?.marcada ? ".errada" : ""), h("span.letra", L), h("span", texto(t))))) : null,
        caixaArmadilha(rotuloArmadilha(q.extra?.distratores, q.resposta?.y === 0 ? q.resposta?.marcada : null)),
        q.comentario ? h("div.feedback", h("div.comentario", texto(q.comentario)), q.base ? h("div.mudo", { style: { fontSize: "12px" } }, "Base: " + q.base) : null) : null,
        // a aula contém o gabarito: só quando ele está à mostra (não em pulada nem em devolvida)
        q.correta != null ? caixaAulasDaQuestao(q.id) : null,
        q.correta != null ? h("div.acoes-q", h("button.btn", { on: { click: () => copiarParaIa("prompt_estudo", { questao: q.id, usuario: S.usuario.id }) } }, icone("ia"), "Engenharia reversa com a IA")) : null]);
    });
  }

  el.append(...[topo, tabelaDisc, cardTempo, lista].filter(Boolean)); // sem tabela por disciplina, não escreve "null"
}
