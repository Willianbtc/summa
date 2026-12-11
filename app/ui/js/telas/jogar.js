// JOGAR — escolha do modo: ranqueada, simulado, sob medida, pontos fracos, treino, revisão.
import { api, h, icone, num, erro, limpar, local } from "../lib/base.js";
import { S, ir } from "../app.js";

export async function iniciarSessao(opcoes) {
  try {
    const s = await api("iniciar_sessao", { usuario: S.usuario.id, opcoes });
    ir("sessao", { sessao: s });
  } catch (e) { erro(e); }
}

// Pontos fracos com filtro de origem (D-026): o algoritmo vale em qualquer recorte.
export const ORIGENS_FRACOS = [["", "Todas as origens"], ["oficial", "Só oficiais"], ["professor", "Só de professor"], ["ia", "Só feitas por IA"], ["adaptada", "Só adaptadas"]];
export const origemFracos = () => local.ler("fracos-origem", "");
export function opcoesFracos(concurso, quantidade = 20) {
  const o = origemFracos();
  return { modo: "fracos", concurso, quantidade, filtro: o ? { origem: o } : null };
}

export async function render(el, params = {}) {
  const c = S.concurso;
  const modos = [
    { ic: "jogar", t: "Fluxo", tag: h("span.chip.ouro", "recomendado"), d: "Um botão e o Summa decide tudo: o tamanho do bloco (o que falta da sua meta do dia, no seu ritmo), cada questão (o assunto que mais rende agora, na dificuldade certa) e as revisões. Erros e chutes voltam na própria questão até você acertar com certeza. O bloco termina sozinho e diz o próximo passo.", f: () => iniciarSessao({ modo: "fluxo", concurso: c }), destaque: true },
    { ic: "raio", t: "Ranqueada", tag: h("span.chip.ouro", "conta no rating"), d: "Uma questão inédita por vez, escolhida na dificuldade que mais mede o seu nível e sorteada pela composição do edital. O rating muda na hora.", f: () => iniciarSessao({ modo: "avulsa", concurso: c }) },
    { ic: "alvo", t: "Ranqueada por matéria", tag: h("span.chip.ouro", "conta no rating"), d: "Você escolhe a matéria (ou um assunto); o Summa continua escolhendo cada questão. Uma por vez: pare quando quiser, até depois de 1. Conta cheio no rating da matéria; no geral, só pelo peso dela na prova.", f: () => abrirMateria() },
    { ic: "prova", t: "Simulado", tag: h("span.chip.ouro", "conta no rating"), d: "Prova completa com relógio, sem gabarito até o fim. Correção pela regra da banca: mínimos, eliminatórias, nota de corte.", f: () => abrirSimulados() },
    { ic: "alvo", t: "Pontos fracos", tag: h("span.chip", "treino"), d: "Uma lista fechada pela mesma ordem do tutor, com filtro de origem (só oficiais, só de professor…), na dificuldade desejável (≈75% de acerto).", f: () => abrirFracos() },
    { ic: "revisao", t: "Revisão do dia", tag: h("span.chip", "treino"), d: "FSRS: as questões que você está prestes a esquecer. Erros com certeza vêm primeiro. Antes da prova, tudo é puxado para 2 dias antes.", f: () => iniciarSessao({ modo: "revisao", concurso: c }) },
    { ic: "filtro", t: "Treino livre", tag: h("span.chip", "treino"), d: "Monte o seu treino com o super filtro: disciplina, assunto, banca, ano, origem, dificuldade, erradas, não resolvidas.", f: () => ir("banco") },
    { ic: "livro", t: "Sob medida", tag: h("span.chip.ouro", "conta no rating"), d: "Prova montada na hora pela composição do edital, com questões inéditas para você. Escolha o tamanho.", f: () => sobMedida() },
  ];
  const corpo = h("div");
  el.append(h("div.modos", modos.map((m) => h("div.modo" + (m.destaque ? ".destaque" : ""), { on: { click: m.f } }, m.tag ? h("div.tag", m.tag) : null, h("div.ic", icone(m.ic)), h("h4", m.t), h("p", m.d)))), corpo);

  async function abrirSimulados() {
    const provas = await api("provas", { concurso: c, usuario: S.usuario.id });
    limpar(corpo, h("div.card", { style: { marginTop: "18px" } },
      h("h3", "Simulados deste concurso", h("span.dir.mudo", `${provas.length} provas`)),
      provas.length ? h("table.tabela",
        h("tr", h("th", "Prova"), h("th", "Questões"), h("th", "Duração"), h("th", "Sua nota"), h("th", "")),
        provas.map((p) => h("tr",
          h("td", h("div", { style: { fontWeight: 600 } }, p.titulo), p.descricao ? h("div.mudo", { style: { fontSize: "12px" } }, p.descricao) : null),
          h("td.num", num(p.questoes)),
          h("td.num", p.duracao_min ? Math.floor(p.duracao_min / 60) + "h" + String(Math.round(p.duracao_min % 60)).padStart(2, "0") : "—"),
          h("td.num", p.feita?.nota ? h("span", { style: { color: p.feita.nota.parcial ? "var(--texto)" : p.feita.nota.aprovado ? "var(--certo)" : "var(--errado)" } }, `${num(p.feita.nota.pontos, 1)} / ${num(p.feita.nota.max)}`) : h("span.mudo", "—")),
          h("td", { style: { textAlign: "right" } },
            p.feita ? h("button.btn.peq.fantasma", { on: { click: () => ir("resultado", { sessao: p.feita.sessao }) } }, "Ver correção") : null,
            h("button.btn.peq" + (p.feita ? "" : ".prim"), { on: { click: () => iniciarSessao({ modo: "simulado", prova: p.id, concurso: c }) } }, p.feita ? "Refazer" : "Iniciar"))))) : h("div.vazio", "Nenhum simulado fixo. Use \"Sob medida\" ou peça à sua IA um simulado inédito."),
      h("div.mudo", { style: { fontSize: "12.5px", marginTop: "10px" } }, "No simulado, só as questões que você nunca viu contam para o rating (refazer mede memória, não habilidade).")));
    corpo.scrollIntoView({ behavior: "smooth" });
  }

  // D-059: ranqueada numa matéria escolhida. A medida não deixa a matéria escolhida inflar o resto: a
  // resposta mede a matéria e entra no geral só pelo peso dela na prova.
  async function abrirMateria(disciplina) {
    const sp = await api("spec", { concurso: c }).catch(() => null);
    const discs = sp?.disciplinas || [];
    if (!discs.length) { limpar(corpo, h("div.card", { style: { marginTop: "18px" } }, h("div.vazio", "Escolha um concurso com edital para jogar por matéria."))); return; }
    const ult = local.ler("materia-ultima", null) || {};
    const selD = h("select", discs.map((d) => h("option", { value: d.id }, d.nome)));
    selD.value = disciplina || ult.disciplina || discs[0].id;
    if (!selD.value) selD.value = discs[0].id;
    const selA = h("select");
    const montar = (manter) => {
      const d = discs.find((x) => x.id === selD.value);
      limpar(selA, h("option", { value: "" }, "A matéria inteira"), (d?.assuntos || []).map((a) => h("option", { value: a.id }, a.nome)));
      selA.value = manter && ult.disciplina === selD.value ? ult.assunto || "" : "";
    };
    selD.addEventListener("change", () => montar(false));
    montar(!disciplina);
    limpar(corpo, h("div.card", { style: { marginTop: "18px" } },
      h("h3", "Ranqueada por matéria"),
      h("p.mudo", "Você escolhe o que treinar; o Summa escolhe cada questão: inédita, na dificuldade que mais mede o seu nível, com o assunto sorteado pelo peso dele dentro da matéria. Só a 1ª resposta a cada questão conta."),
      h("p.mudo", "Como conta: no rating da matéria, inteiro. No rating geral, só o peso dessa matéria na prova, porque ficar bom em uma matéria não diz nada sobre as outras. Para medir a prova inteira, a Ranqueada comum e o Simulado continuam sendo o caminho."),
      h("div.linha", { style: { gap: "8px", flexWrap: "wrap" } }, selD, selA,
        h("button.btn.prim", { on: { click: () => {
          const foco = selA.value ? { assunto: selA.value } : { disciplina: selD.value };
          local.gravar("materia-ultima", { disciplina: selD.value, assunto: selA.value || null });
          iniciarSessao({ modo: "materia", concurso: c, foco });
        } } }, icone("jogar"), "Jogar"))));
    corpo.scrollIntoView({ behavior: "smooth" });
  }

  function abrirFracos() {
    const selO = h("select", ORIGENS_FRACOS.map(([v, t]) => h("option", { value: v }, t)));
    selO.value = origemFracos();
    const selN = h("select", [10, 20, 30, 50].map((n) => h("option", { value: n }, `${n} questões`)));
    selN.value = "20";
    limpar(corpo, h("div.card", { style: { marginTop: "18px" } },
      h("h3", "Pontos fracos"),
      h("p.mudo", "O tutor escolhe, só entre as questões da origem que você quiser, as que mais rendem por minuto: assunto (peso na prova, seu domínio, sua prática recente, seu tempo por questão, data da prova), dificuldade certa para você e inéditas primeiro."),
      h("div.linha", { style: { gap: "8px", flexWrap: "wrap" } }, selO, selN,
        h("button.btn.prim", { on: { click: () => { local.gravar("fracos-origem", selO.value); iniciarSessao(opcoesFracos(c, Number(selN.value))); } } }, icone("jogar"), "Começar"))));
    corpo.scrollIntoView({ behavior: "smooth" });
  }

  function sobMedida() {
    const opts = [["Prova completa", null], ["Meia prova", 0.5], ["Rápida (20 questões)", 20]];
    limpar(corpo, h("div.card", { style: { marginTop: "18px" } },
      h("h3", "Simulado sob medida"),
      h("p.mudo", "Montado agora pela composição do edital; prioriza questões que você nunca viu."),
      h("div.linha", opts.map(([t, q]) => h("button.btn", { on: { click: async () => {
        let quantidade = null;
        if (q === 0.5) { const sp = await api("spec", { concurso: c }); quantidade = Math.round(sp.disciplinas.reduce((s, d) => s + (d.questoes || 0), 0) / 2); }
        else if (q) quantidade = q;
        iniciarSessao({ modo: "sob-medida", concurso: c, quantidade });
      } } }, t)))));
  }

  if (params.aba === "simulados") abrirSimulados();
  if (params.aba === "fracos") abrirFracos();
  if (params.aba === "materia") abrirMateria(params.disciplina);
}
