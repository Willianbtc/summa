// HISTÓRICO — todas as sessões (partidas), com nota e variação de rating.
// Partida que não foi feita a sério (simulado largado, aberta sem querer) pode ser DESCARTADA:
// sai do rating, do domínio, da revisão e das estatísticas, sem apagar nada (D-027).
// Questão marcada sem ler pode ser DEVOLVIDA (volta a ser inédita), e partida descartada pode ser
// EXCLUÍDA para sempre (D-034).
import { api, h, num, pct, sinal, data, dataHora, confirmarOpcao, modal, erro, toast, limpar } from "../lib/base.js";
import { S, ir, atualizarTopo } from "../app.js";

const MODO = { fluxo: "Fluxo", simulado: "Simulado", "sob-medida": "Sob medida", avulsa: "Ranqueada", materia: "Por matéria", treino: "Treino", fracos: "Pontos fracos", revisao: "Revisão", caderno: "Caderno", aula: "Aula" };
const NAO_LI = "Não li as questões que marquei nesta partida: devolver todas (voltam a ser inéditas e o gabarito delas some)";

// ---------- D-055: trabalho feito a sério não sai das contas sem o atleta ver o que sai ----------

/** "52 min", "1 h 05" */
export function minutos(m) {
  const t = Math.round(m || 0);
  return t < 60 ? `${t} min` : `${Math.floor(t / 60)} h ${String(t % 60).padStart(2, "0")}`;
}

/** Os números de um conjunto de partidas: questões, acerto e tempo de questão. */
export function numerosDoPeso(p) {
  const caixa = (valor, rotulo) => h("div", h("div.kpi.p.num", valor), h("div.rotulo", rotulo));
  return h("div.linha", { style: { gap: "26px", margin: "6px 0 14px", flexWrap: "wrap" } },
    caixa(num(p.respondidas), p.respondidas === 1 ? "questão" : "questões"),
    caixa(pct(p.acerto), `${num(p.acertos)} ${p.acertos === 1 ? "acerto" : "acertos"}`),
    p.minutos >= 1 ? caixa(minutos(p.minutos), "de questão") : null);
}

/** Dias (dd/mm/aaaa) em que as partidas começaram, sem repetir, em português: "06/12 e 08/12". */
export function diasDe(inicios) {
  const d = [...new Set((inicios || []).slice().sort((a, b) => a - b).map((t) => data(t)))];
  return d.length < 2 ? d.join("") : `${d.slice(0, -1).join(", ")} e ${d[d.length - 1]}`;
}

/** Aviso antes de descartar trabalho a sério. Devolve true se o atleta quer descartar mesmo assim. */
function avisoTrabalhoSerio(titulo, peso, texto, rotuloManter, rotuloDescartar) {
  return new Promise((res) => {
    const m = modal([
      h("h2", titulo),
      numerosDoPeso(peso),
      ...texto.map((t) => h("p.mudo", t)),
      h("div.linha", { style: { justifyContent: "flex-end", marginTop: "16px", gap: "8px", flexWrap: "wrap" } },
        h("button.btn.fantasma", { on: { click: () => { m.fechar(); res(true); } } }, rotuloDescartar),
        h("button.btn.prim", { on: { click: () => { m.fechar(); res(false); } } }, rotuloManter)),
    ], { fechar: false });
  });
}

const POR_QUE_FICA = [
  "Descartar serve para o que não foi a sério: partida aberta sem querer, teste, outra pessoa usando a sua conta.",
  "Um dia ruim pode ficar. O Summa já dá mais peso ao que é recente e percebe em poucos dias quando você melhora. Descartar não muda o que você sabe; só tira das contas a prova do que você fez.",
];

/** Restaura de uma vez as partidas a sério que estão descartadas. Devolve true se restaurou. */
export async function restaurarSerias(ids) {
  try {
    const x = await api("restaurar_sessoes", { sessoes: ids });
    S.painel = null;
    atualizarTopo();
    toast(x.restauradas === 1 ? "Partida restaurada: volta a contar" : `${x.restauradas} partidas restauradas: voltam a contar`);
    return true;
  } catch (e) { erro(e); return false; }
}

/** Pergunta e descarta uma partida. Devolve true se descartou. */
export async function descartarPartida(id) {
  try {
    const p = await api("peso_das_partidas", { sessao: id });
    if (p.serias?.partidas && !(await avisoTrabalhoSerio("Esta partida foi a sério", p, POR_QUE_FICA, "Manter a partida", "Descartar mesmo assim"))) return false;
  } catch (e) { /* sem o peso, segue a confirmação de sempre */ }
  const r = await confirmarOpcao("Descartar esta partida?",
    "Ela sai do histórico e de todas as contas: rating, domínio dos assuntos, revisão e estatísticas. Dá para restaurar no Histórico (\"mostrar descartadas\"). As questões que você não respondeu, e tudo de um simulado que você não entregou, continuam inéditas. As que você respondeu vendo o gabarito continuam \"já vistas\", a não ser que você as devolva.",
    "Descartar", NAO_LI);
  if (!r) return false;
  try {
    await api("descartar_sessao", { sessao: id });
    if (r.opcao) await api("devolver", { sessao: id });
    S.painel = null;
    atualizarTopo();
    toast(r.opcao ? "Partida descartada e questões devolvidas: voltam como inéditas" : "Partida descartada: não conta mais em nada");
    return true;
  } catch (e) { erro(e); return false; }
}

/** Exclui para sempre uma partida descartada (ou todas). Devolve true se excluiu. */
export async function excluirPartidas({ sessao = null, usuario = null }) {
  try {
    const v = await api("vistas_ao_excluir", sessao != null ? { sessao } : { usuario });
    if (!v.partidas) return false;
    const umaSo = v.partidas === 1;
    const r = await confirmarOpcao(umaSo ? "Excluir esta partida para sempre?" : `Excluir as ${v.partidas} partidas descartadas para sempre?`,
      (umaSo ? "Somem a partida, as respostas, as notas e os pontos dela no gráfico. " : "Somem as partidas, as respostas, as notas e os pontos delas no gráfico. ") +
      "Não dá para restaurar. " +
      (v.vistas
        ? `Você respondeu ${v.vistas === 1 ? "1 questão" : `${v.vistas} questões`} vendo o gabarito: fica só a marca "já vista" (sem resposta e sem nota), para o rating continuar justo. `
        : "Nenhuma questão fica marcada como vista. ") +
      "Por segurança, uma cópia do banco vai para a pasta backups e some sozinha no rodízio de 14 cópias.",
      "Excluir para sempre",
      v.vistas ? `Eu não li ${v.vistas === 1 ? "essa questão" : `essas ${v.vistas} questões`}: devolver também (voltam a ser inéditas, sem marca nenhuma)` : null);
    if (!r) return false;
    const x = sessao != null
      ? await api("excluir_sessao", { sessao, devolver: r.opcao })
      : await api("excluir_descartadas", { usuario, devolver: r.opcao });
    S.painel = null;
    atualizarTopo();
    toast(x.excluidas === 1 ? "Partida excluída" : `${x.excluidas} partidas excluídas`);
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
    if (!descartadas.length) mostrarDescartadas = false;
    const ss = mostrarDescartadas ? todas : todas.filter((s) => s.descartada == null);
    const ativas = todas.length - descartadas.length;
    // D-055: trabalho feito a sério que está descartado tem volta, com os números à vista
    let guardado = null;
    if (descartadas.length) {
      try { guardado = (await api("peso_das_partidas", { usuario: S.usuario.id, quais: "descartadas" })).serias; } catch (e) { guardado = null; }
    }
    const quando = guardado?.respondidas ? diasDe(guardado.inicios) : "";
    const cardGuardado = guardado?.respondidas ? h("div.card.guardado", { style: { marginBottom: "16px" } },
      h("h3", "Trabalho fora das contas"),
      h("p", { style: { margin: "0 0 4px" } }, `${guardado.partidas === 1 ? "1 partida feita a sério está descartada" : `${guardado.partidas} partidas feitas a sério estão descartadas`} (feitas em ${quando}). Elas não contam em nada agora: nem no rating, nem no que o Summa sabe de você.`),
      numerosDoPeso(guardado),
      h("div.linha", { style: { gap: "10px", flexWrap: "wrap", alignItems: "center" } },
        h("button.btn.prim", { on: { click: async () => { if (await restaurarSerias(guardado.ids)) desenhar(); } } }, guardado.partidas === 1 ? "Restaurar esta partida" : `Restaurar as ${guardado.partidas}`),
        h("span.mudo", { style: { fontSize: "12.5px" } }, "A sério = 3 ou mais respostas e, no meio delas, 15 s ou mais por questão. As outras descartadas continuam como estão."))) : null;
    limpar(caixa, cardGuardado, h("div.card",
      h("h3", "Partidas", h("span.dir.mudo", `${ativas} sessões${descartadas.length ? ` · ${descartadas.length} descartadas` : ""}`)),
      h("div.linha", { style: { flexWrap: "wrap", gap: "8px", marginBottom: "10px" } },
        h("div.mudo", { style: { fontSize: "12.5px", flex: 1, minWidth: "260px" } },
          "Abriu e não fez a sério? Descarte a partida: ela deixa de contar no rating, no domínio, na revisão e nas estatísticas. Marcou uma questão sem ler? Abra a partida e use \"Não li\": a questão volta a ser inédita."),
        descartadas.length ? h("button.btn.peq.fantasma", { on: { click: () => { mostrarDescartadas = !mostrarDescartadas; desenhar(); } } }, mostrarDescartadas ? "Esconder descartadas" : `Mostrar descartadas (${descartadas.length})`) : null,
        mostrarDescartadas && descartadas.length ? h("button.btn.peq.perigo", { title: "Apaga de verdade as partidas descartadas", on: { click: async () => { if (await excluirPartidas({ usuario: S.usuario.id })) desenhar(); } } }, descartadas.length === 1 ? "Excluir a descartada" : `Excluir as ${descartadas.length} descartadas`) : null,
        ativas ? h("button.btn.peq.fantasma", { title: "Tira todas as partidas das contas (dá para restaurar)", on: { click: () => zerar(todas.filter((s) => s.descartada == null)) } }, "Descartar todo o histórico") : null),
      ss.length ? h("table.tabela",
        h("tr", h("th", "Quando"), h("th", "Modo"), h("th", "Questões"), h("th", "Acertos"), h("th", "Nota"), h("th", "Rating"), h("th", "Desempenho"), h("th", "")),
        ss.map((s) => {
          const fora = s.descartada != null;
          const d = s.rating_depois != null && s.rating_antes != null ? s.rating_depois - s.rating_antes : null;
          const acao = fora
            ? [h("button.btn.peq.fantasma", { on: { click: async (e) => { e.stopPropagation(); try { await api("restaurar_sessao", { sessao: s.id }); S.painel = null; atualizarTopo(); toast("Partida restaurada: volta a contar"); desenhar(); } catch (er) { erro(er); } } } }, "Restaurar"),
               h("button.btn.peq.fantasma", { title: "Apagar de verdade (não dá para restaurar)", style: { color: "var(--errado)" }, on: { click: async (e) => { e.stopPropagation(); if (await excluirPartidas({ sessao: s.id })) desenhar(); } } }, "Excluir")]
            : h("button.btn.peq.fantasma", { title: "Tirar do histórico e das contas", on: { click: async (e) => { e.stopPropagation(); if (await descartarPartida(s.id)) desenhar(); } } }, "Descartar");
          return h("tr.clicavel", { style: fora ? { opacity: 0.5 } : null, on: { click: () => (s.estado === "aberta" && !fora ? ir("sessao", { id: s.id }) : ir("resultado", { sessao: s.id })) } },
            h("td.num", dataHora(s.inicio)),
            h("td", MODO[s.modo] || s.modo,
              fora ? h("span.chip", { style: { marginLeft: "6px" } }, "descartada")
                : s.estado === "aberta" ? h("span.chip.info", { style: { marginLeft: "6px" } }, "em andamento")
                : s.estado === "abandonada" ? h("span.chip", { style: { marginLeft: "6px" } }, "abandonada") : null,
              s.devolvidas ? h("span.chip", { style: { marginLeft: "6px" }, title: "Questões que você disse não ter lido: fora das contas e inéditas de novo" }, s.devolvidas === 1 ? "1 devolvida" : `${s.devolvidas} devolvidas`) : null),
            h("td.num", ["simulado", "sob-medida"].includes(s.modo) ? `${s.respondidas}/${s.itens}` : num(s.respondidas)),
            h("td.num", s.respondidas ? `${s.acertos} (${Math.round((100 * s.acertos) / Math.max(1, s.respondidas))}%)` : "—"),
            h("td.num", s.nota ? h("span", { style: { color: s.nota.parcial ? "var(--texto)" : s.nota.aprovado ? "var(--certo)" : "var(--errado)" } }, `${num(s.nota.pontos, 1)}/${num(s.nota.max)}`) : "—"),
            h("td.num", s.rating_depois != null ? num(s.rating_depois) : "—", d != null ? h("span.delta.num." + (d >= 0 ? "pos" : "neg"), { style: { marginLeft: "6px", fontSize: "12.5px" } }, sinal(d)) : null),
            h("td.num", s.desempenho != null ? num(s.desempenho) : "—"),
            h("td", { style: { textAlign: "right", whiteSpace: "nowrap" } }, s.estado === "aberta" && !fora ? h("span.mudo", { style: { marginRight: "8px" } }, "continuar →") : null, acao));
        })) : h("div.vazio", descartadas.length ? "Nenhuma partida valendo. As descartadas estão escondidas." : "Nenhuma partida ainda.")));
  }

  async function zerar(ativas) {
    try {
      const p = await api("peso_das_partidas", { usuario: S.usuario.id, quais: "ativas" });
      const sr = p.serias;
      if (sr?.respondidas) {
        const seguir = await avisoTrabalhoSerio(
          sr.partidas === 1 ? "Recomeçar tira das contas 1 partida a sério" : `Recomeçar tira das contas ${sr.partidas} partidas a sério`,
          sr,
          [`Feitas em ${diasDe(sr.inicios)}. Recomeçar não muda o que você sabe; muda só o que o Summa sabe sobre você: o painel volta a dizer "medindo" e o tutor volta a escolher pelo peso do edital, não pelos seus pontos fracos.`,
           "Se o que incomoda é um começo ruim, ele já pesa cada vez menos: o Summa dá mais peso ao que é recente e percebe em poucos dias quando você melhora."],
          "Manter tudo", "Recomeçar mesmo assim");
        if (!seguir) return;
      }
    } catch (e) { /* sem o peso, segue a confirmação de sempre */ }
    const r = await confirmarOpcao("Descartar todo o histórico?",
      `As ${ativas.length} partidas saem de todas as contas e você recomeça do zero (rating, domínio, revisão e estatísticas). As questões que você respondeu vendo o gabarito continuam "já vistas" para o rating ser justo; as que ficaram em branco voltam a ser inéditas. Nada é apagado: cada partida pode ser restaurada depois.`,
      "Descartar tudo",
      "Não li as questões que marquei nessas partidas: devolver todas (voltam a ser inéditas)");
    if (!r) return;
    try {
      const x = await api("descartar_historico", { usuario: S.usuario.id });
      // descartar encerra as abertas, então todas aceitam a devolução
      if (r.opcao) for (const s of ativas) await api("devolver", { sessao: s.id });
      S.painel = null;
      atualizarTopo();
      toast(`${x.descartadas} partidas descartadas: recomeço do zero`);
      desenhar();
    } catch (e) { erro(e); }
  }
}
