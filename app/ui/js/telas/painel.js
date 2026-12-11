// PAINEL — a sala de controle do atleta.
import { api, h, icone, pct, num, sinal, data, erro, toast, duracao, local } from "../lib/base.js";
import { emblema, linha, histograma, barrinhas, corDominio, CORES_FAIXA } from "../lib/graficos.js";
import { S, ir } from "../app.js";
import { iniciarSessao, opcoesFracos, origemFracos, ORIGENS_FRACOS } from "./jogar.js";
import { cartaoRetro } from "./estatisticas.js";
import { numerosDoPeso, diasDe, restaurarSerias } from "./historico.js";

const FASES = { base: "Base", construcao: "Construção", "reta-final": "Reta final", "semana-da-prova": "Semana da prova", vespera: "Véspera" };

// Incerteza (logit) acima da qual o assunto ainda não foi medido: o número seria só o ponto
// de partida do modelo (o candidato médio), e número não medido não se mostra (Visão, princípio 1).
const POUCO_MEDIDO = 0.9;

export async function render(el) {
  if (!S.concurso) {
    el.append(h("div.card", h("div.vazio", "Nenhum concurso no banco ainda. Vá em ", h("a", { href: "#", on: { click: () => ir("ia") } }, "IA e pasta"), " para importar questões e specs.")));
    return;
  }
  const p = await api("painel", { usuario: S.usuario.id, concurso: S.concurso });
  S.painel = p;
  const r = p.rating, hz = p.horizonte, hoje = p.previsao_hoje, dia = p.previsao_dia_da_prova;

  // ---------- linha 1: rating, chance, nota ----------
  const cardRating = h("div.card",
    h("h3", "Rating ranqueado", h("span.dir.mudo", r.provisorio ? "em classificação" : "")),
    h("div.rating-card",
      emblema(r.faixa.nivel, 112, r.provisorio),
      h("div",
        h("div.r.num", num(r.r)),
        h("div.faixa", { style: { color: CORES_FAIXA[r.faixa.nivel] } }, r.faixa.rotulo, r.faixa.divisao ? h("span.mudo.num", { style: { fontSize: "13px", marginLeft: "8px" } }, r.faixa.pdl + " PDL") : null),
        r.respostas
          ? [h("div.mudo", { style: { fontSize: "12.5px", marginTop: "6px" } }, `estimativa central ${num(r.central)} · ±${num(r.mais_menos)}`),
            h("div.mudo", { style: { fontSize: "12.5px" } }, `${num(r.respostas)} respostas ranqueadas`)]
          : h("div.mudo", { style: { fontSize: "12.5px", marginTop: "6px", maxWidth: "34ch" } }, "Todo mundo começa aqui. O rating anda com a questão ranqueada e os simulados; o Fluxo e a revisão não mexem nele."),
        r.travado ? h("div.chip.info", { style: { marginTop: "6px" } }, "Mestre+ exige simulado nos últimos 21 dias") : null)),
  );

  const faixasDesf = [
    ["Eliminado", hoje.p_elim, "#EF5350"],
    ["Habilitado fora da lista", Math.max(0, 1 - hoje.p_elim - hoje.p_aprov), "#5A5F68"],
    ["Cadastro de reserva", Math.max(0, hoje.p_aprov - hoje.p_imed), "#5BA7E8"],
    ["Vaga imediata", hoje.p_imed, "#3DBE84"],
  ];
  // só a 1ª resposta a cada questão mede: repetir questão não deixa a previsão confiável; e só
  // contam as respostas nos assuntos DESTA prova (D-062): o que se respondeu para outro concurso
  // mexe no nível geral, mas não mede as disciplinas que só esta prova cobra
  const medidas = p.numeros.medidas ?? p.numeros.respondidas;
  const semMedidaDisc = p.numeros.sem_medida || [];
  const poucos = !(p.numeros.previsao_firme ?? medidas >= 30);
  // com quase nada medido o número seria só o chute inicial do modelo (candidato médio):
  // não se mostra número que não foi medido (princípio 1 da Visão)
  const semMedida = !(p.numeros.previsao_mostrar ?? medidas >= 10);
  const fracSem = semMedidaDisc.reduce((s, d) => s + d.fracao, 0);
  const avisoProvisoria = [
    medidas < 30 ? `com ${medidas} respostas inéditas nos assuntos desta prova o modelo ainda parte do candidato médio. Responda pelo menos 30 questões novas (o ideal é um simulado completo) para o número valer.` : null,
    semMedidaDisc.length ? `${semMedidaDisc.map((d) => d.nome).join(", ")} (${pct(fracSem)} da prova) ainda ${semMedidaDisc.length > 1 ? "estão" : "está"} sem nenhuma resposta sua: ali o Summa supõe o candidato médio, ajustado pelo seu nível geral.` : null,
  ].filter(Boolean).join(" ");
  const kp = (v, d = 0) => (semMedida ? "—" : pct(v, d));
  const cardChance = h("div.card" + (poucos ? ".provisoria" : ""),
    h("h3", "Chance de aprovação", h("span.dir.mudo", "Monte Carlo · " + num(hoje.n) + " provas simuladas")),
    h("div.linha", { style: { alignItems: "flex-end", gap: "28px" } },
      h("div", h("div.rotulo", "Hoje"), h("div.kpi.num", kp(hoje.p_aprov))),
      h("div", h("div.rotulo", { title: "Projeção pelo seu ritmo de melhora" }, "Dia da prova"), h("div.kpi.m.num", { style: { color: "var(--ouro-claro)" } }, kp(dia.p_aprov))),
      h("div", h("div.rotulo", "1º lugar"), h("div.kpi.p.num", kp(hoje.p1, 1))),
      h("div", h("div.rotulo", "Gabaritar"), h("div.kpi.p.num", kp(hoje.p_max, 1)))),
    semMedida ? h("div", { style: { marginTop: "12px" } }, h("div.rotulo", `Medindo: ${medidas} de 30 respostas inéditas nos assuntos desta prova`),
      h("div.barra", { style: { marginTop: "6px" } }, h("i", { style: { width: Math.min(100, (medidas / 30) * 100).toFixed(0) + "%", background: "var(--ouro)" } }))) : null,
    semMedida ? null : h("div.desfechos", faixasDesf.map(([n, v, c]) => h("i", { title: `${n}: ${pct(v, 1)}`, style: { width: (v * 100).toFixed(2) + "%", background: c } }))),
    semMedida ? null : h("div.legenda", faixasDesf.map(([n, v, c]) => h("span", { style: { "--c": c } }, `${n} ${pct(v)}`))),
    poucos && !semMedida ? h("div.aviso", { style: { marginTop: "10px", fontSize: "12.5px" } }, `Previsão provisória: ${avisoProvisoria}`) : null,
    !semMedida && Object.keys(hoje.elim_por || {}).length ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "8px" } },
      "Maior risco de eliminação: ", Object.entries(hoje.elim_por).sort((a, b) => b[1] - a[1]).slice(0, 2).map(([k, v]) => `${k} (${pct(v)})`).join(" · ")) : null,
    !semMedida && hoje.p_portao > 0.0005 ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "4px" } },
      `Barrado em ${hoje.meta?.portao?.nome || "etapa intermediária"}: ${pct(hoje.p_portao)}`) : null,
    hoje.redacao ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "4px" } },
      `Redação: ${pct(hoje.redacao.p_ok)} de chance de passar no mínimo (${num(hoje.redacao.minimo)} de ${num(hoje.redacao.pontos)})`,
      hoje.redacao.medida ? ` · ${hoje.redacao.n} corrigida${hoje.redacao.n > 1 ? "s" : ""}` : " · suposição: nenhuma redação corrigida") : null,
    blocoMetaNota(hoje.meta));

  function blocoMetaNota(m) {
    if (!m) return null;
    const linhaMeta = (rotulo, pts, max, dica) => h("div.linha.entre", { style: { fontSize: "13px" }, title: dica },
      h("span", rotulo), h("b.num", `${num(Math.ceil(pts - 1e-9))} de ${num(max)}`));
    return h("div", { style: { marginTop: "12px", paddingTop: "10px", borderTop: "1px solid var(--borda)" } },
      h("div.rotulo", { style: { marginBottom: "6px" } }, "Meta conservadora", h("span.mudo", { style: { textTransform: "none", letterSpacing: 0, marginLeft: "6px" } }, "90% de segurança sobre o corte estimado")),
      linhaMeta("Para ficar nas vagas + cadastro", m.aprovacao, m.max, "O corte só se sabe no resultado: esta é a nota que passa do corte estimado em 9 de cada 10 cenários."),
      linhaMeta("Para as vagas imediatas", m.imediatas, m.max),
      m.portao ? linhaMeta(m.portao.nome, m.portao.pontos, m.portao.max, "Etapa do edital antes da classificação final") : null,
      m.redacao_minimo != null ? h("div.linha.entre", { style: { fontSize: "13px" } }, h("span", "Redação (elimina abaixo de)"), h("b.num", num(m.redacao_minimo))) : null,
      h("div.mudo", { style: { fontSize: "11.5px", marginTop: "4px" } }, p.concurso.classificacao?.fonte || "Cortes estimados na spec."));
  }

  const cardNota = h("div.card" + (poucos ? ".provisoria" : ""),
    h("h3", "Nota provável"),
    h("div.linha", { style: { alignItems: "baseline", gap: "10px" } },
      h("div.kpi.num", semMedida ? "—" : num(hoje.quantis.p50, hoje.max > 100 ? 0 : 1)), h("span.mudo", "de " + num(hoje.max))),
    h("div.mudo", { style: { fontSize: "12.5px" } }, semMedida ? "Aparece depois das primeiras respostas inéditas." : `80% das provas simuladas entre ${num(hoje.quantis.p10, 1)} e ${num(hoje.quantis.p90, 1)}`),
    semMedida ? null : histograma(hoje.hist, { corte: hoje.corte, primeiro: hoje.primeiro, max: hoje.max }),
    h("div.mudo", { style: { fontSize: "12px" } }, `Corte estimado ${num(hoje.corte, 1)} · 1º lugar ${num(hoje.primeiro, 1)} — `, h("span", { title: p.concurso.classificacao?.fonte || "" }, "estimativas da spec")));

  // ---------- próximo passo: o tutor decide (D-049) ----------
  const tu = p.tutor || { indices: [] };
  const tarefaFluxo = p.plano.tarefas.find((t) => t.tipo === "fluxo");
  const maxNota = Math.max(1e-12, ...tu.indices.map((x) => x.nota));
  const rende = (x) => (tu.por_aprovacao && x.aprov_hora > 1e-5 ? `+${num(x.aprov_hora * 100, 2)} p.p./h` : `+${num(x.pontos_hora, 1)} pt/h`);
  const dicaRende = tu.por_aprovacao
    ? "Estimativa de quanto a sua chance de aprovação sobe por hora de questões neste assunto, agora (curva de aprendizagem × o seu tempo por questão × o peso na prova). A ordem é robusta; o valor absoluto é estimativa."
    : "Estimativa de quantos pontos de prova uma hora de questões neste assunto rende, agora. A ordem é robusta; o valor absoluto é estimativa.";
  const linhaTutor = (x, i, compacta) => h("div.tutor-linha" + (compacta ? ".compacta" : ""), { title: x.porque },
    h("span.pos.num", String(i + 1)),
    h("div", { style: { minWidth: 0 } },
      h("div.nome", x.nome),
      h("div.sub", `${x.disc_nome || x.disc} · ${x.sd > POUCO_MEDIDO ? "ainda não medido" : "você acerta " + pct(x.dominio)} · ${num(x.esperadas, 1)} q. na prova`),
      h("div.barra", h("i", { style: { width: ((x.nota / maxNota) * 100).toFixed(1) + "%" } }))),
    h("span.rende.num", { title: dicaRende }, rende(x)),
    compacta ? null : x.a === p.id_redacao
      ? h("button.btn.peq", { title: "Como treinar a redação", on: { click: () => toast("Escreva uma redação no tempo da prova e peça a correção à sua IA (habilidade summa-corrigir). Cada redação corrigida entra no seu nível de redação.") } }, "Como")
      : h("button.btn.peq", { title: "Treinar só este assunto", on: { click: () => iniciarSessao({ modo: "treino", concurso: S.concurso, quantidade: 15, filtro: { assunto: x.a, estado: null } }) } }, "Treinar"));
  // ---------- D-063: o próximo passo é do treinador (o mesmo no fim de cada bloco) ----------
  let px = p.proximo || { acao: "fluxo", dia: { meta: tarefaFluxo?.quantidade || 30, feitas: p.numeros.hoje }, pendencias: {} };
  // a meta que até a 1.6 ficava só neste computador passa para o perfil, uma vez
  const metaAntiga = Number(local.ler("fluxo-meta", 0));
  if (metaAntiga && !px.dia.escolhida) {
    try {
      await api("definir_meta", { usuario: S.usuario.id, meta: metaAntiga });
      px = await api("proximo_passo", { usuario: S.usuario.id, concurso: S.concurso });
    } catch { /* fica a da fase */ }
  }
  if (metaAntiga) local.gravar("fluxo-meta", 0);
  const dd = px.dia;
  const meta = dd.meta;
  const metas = [15, 30, 45, 60];
  if (dd.escolhida && !metas.includes(meta)) metas.push(meta), metas.sort((a, b) => a - b);
  const definirMeta = async (m) => {
    try { await api("definir_meta", { usuario: S.usuario.id, meta: m }); S.painel = null; ir("painel"); } catch (e) { erro(e); }
  };
  const chipsMeta = h("div.linha", { style: { gap: "6px", flexWrap: "wrap" } },
    h("span.rotulo", { style: { marginRight: "4px" } }, "Meta de hoje"),
    h("span.chip.clicavel" + (!dd.escolhida ? ".sel" : ""), { title: `A da fase do seu plano (${FASES[hz.fase] || hz.fase}): ${dd.padrao} questões de estudo por dia`, on: { click: () => definirMeta(null) } }, `Automática · ${dd.padrao}`),
    ...metas.map((m) => h("span.chip.clicavel.num" + (dd.escolhida && m === meta ? ".sel" : ""), { on: { click: () => definirMeta(m) } }, String(m))));
  const feitasHoje = dd.feitas;
  const hojeBox = h("div.hoje-meta",
    h("div.linha.entre", h("span.mudo", { title: "Questões de estudo de hoje (Fluxo, revisão, treino). Ranqueada e simulado têm a tarefa deles no plano." }, "Hoje"),
      h("span.num", h("b", num(feitasHoje)), h("span.mudo", feitasHoje >= meta ? ` de ${num(meta)} · meta cumprida` : ` de ${num(meta)} questões`))),
    h("div.barra", h("i", { style: { width: Math.min(100, (feitasHoje / Math.max(1, meta)) * 100).toFixed(1) + "%", background: feitasHoje >= meta ? "var(--certo)" : "" } })));
  const pend = px.pendencias || {};
  const linhaPend = pend.total ? h("div.mudo", { style: { fontSize: "12.5px" } },
    h("b", { style: { color: "var(--texto)" } }, `${num(pend.total)} ${pend.total === 1 ? "pendência" : "pendências"}`),
    ` (erros e chutes que ainda voltam na própria questão)${pend.hoje ? ` · ${num(pend.hoje)} ${pend.hoje === 1 ? "vence" : "vencem"} hoje` : ""} · `,
    h("a", { href: "#", on: { click: (e) => { e.preventDefault(); ir("revisao"); } } }, "ver")) : null;
  // a ação principal do próximo passo (tecla F)
  const comecarFluxo = () => iniciarSessao({ modo: "fluxo", concurso: S.concurso });
  const acaoProxima = {
    fluxo: comecarFluxo,
    revisao: () => iniciarSessao({ modo: "revisao", concurso: S.concurso }),
    avulsa: () => iniciarSessao({ modo: "avulsa", concurso: S.concurso }),
    fim: comecarFluxo,
  }[px.acao] || comecarFluxo;
  const vespera = hz.fase === "vespera";
  const diag = p.plano.diagnostico;
  // D-055: trabalho a sério fora das contas — um aviso, com os números, e depois respeita a escolha
  const gd = p.guardado;
  const chaveGd = gd ? `guardado-visto:${S.usuario.id}:${(gd.ids || []).join(",")}` : null;
  const avisoGuardado = gd && !local.ler(chaveGd, false) ? h("div.guardado-aviso",
    h("div", h("b", `${num(gd.respondidas)} questões feitas a sério estão fora das contas`),
      h("span.mudo", ` (descartadas; feitas em ${diasDe(gd.inicios)}). `),
      h("span.mudo", medidas < 30 ? "Com elas de volta o Summa já conhece você melhor." : "Restaurar devolve a medida delas.")),
    numerosDoPeso(gd),
    h("div.linha", { style: { gap: "8px", flexWrap: "wrap" } },
      h("button.btn.peq.prim", { on: { click: async () => { if (await restaurarSerias(gd.ids)) ir("painel"); } } }, "Restaurar"),
      h("button.btn.peq.fantasma", { on: { click: () => ir("historico") } }, "Ver no histórico"),
      h("button.btn.peq.fantasma", { on: { click: (e) => { local.gravar(chaveGd, true); e.target.closest(".guardado-aviso")?.remove(); } } }, "Deixar como está"))) : null;
  const cardProximo = h("div.card.proximo",
    h("div.proximo-esq",
      h("div.rotulo", "Próximo passo"),
      avisoGuardado,
      vespera
        ? [h("h2", "Véspera: descanse"), h("p", p.plano.tarefas[0]?.porque || "Sono consolida a memória. Revisão leve, no máximo 20 minutos."),
          h("div.linha", h("button.btn.prim.grande", { on: { click: () => ir("foco", { aba: "respiracao" }) } }, icone("respirar"), "Respirar e desligar"))]
        : [h("h2", diag ? "Primeiro, deixe o Summa conhecer você" : px.titulo || "Estudar agora"),
          h("p", diag
            ? "Uma prova anterior completa, no tempo da prova, mede todas as disciplinas de uma vez e destrava o resto. Prefere começar leve? O Fluxo também aprende com você, questão a questão."
            : px.texto || ""),
          chipsMeta, hojeBox, linhaPend,
          h("div.linha", { style: { gap: "10px", marginTop: "4px", flexWrap: "wrap" } },
            diag ? h("button.btn.prim.grande", { on: { click: () => ir("jogar", { aba: "simulados" }) } }, icone("prova"), "Simulado diagnóstico") : null,
            diag
              ? h("button.btn.grande", { on: { click: comecarFluxo } }, icone("jogar"), px.bloco ? `Começar pelo Fluxo (${px.bloco})` : "Começar pelo Fluxo")
              : px.acao === "fim"
                ? h("button.btn.grande", { title: "Opcional: um bloco curto, uns 20 minutos", on: { click: comecarFluxo } }, icone("jogar"), px.botao || "Mais um bloco curto", h("span.tecla", "F"))
                : h("button.btn.prim.grande", { on: { click: acaoProxima } }, icone(px.acao === "revisao" ? "revisao" : px.acao === "avulsa" ? "raio" : "jogar"), px.botao || "Começar o Fluxo", h("span.tecla", "F")),
            !diag && px.acao !== "fluxo" && px.acao !== "fim" ? h("button.btn.fantasma", { on: { click: comecarFluxo } }, "Fluxo") : null),
          semMedida ? h("ul.primeiros-passos",
            h("li", "Cada questão inédita que você responde mede você por assunto. O que você aprende vale em todo concurso que cobra o mesmo assunto."),
            h("li", `A chance de aprovação e a nota aparecem com 10 respostas inéditas nos assuntos desta prova e ficam firmes com 30 (você tem ${num(medidas)}).`),
            h("li", "Marque a certeza em cada questão: erro com certeza volta primeiro na revisão, e o Summa aprende quando você chuta.")) : null]),
    h("div.proximo-dir",
      h("div.linha.entre", { style: { marginBottom: "6px" } }, h("div.rotulo", "Agora rende mais"), h("span.mudo", { style: { fontSize: "12px" }, title: dicaRende }, "por hora de estudo, estimativa")),
      tu.indices.length ? tu.indices.slice(0, 4).map((x, i) => linhaTutor(x, i, true)) : h("div.mudo", "Sem assuntos no edital deste concurso."),
      h("div.mudo", { style: { fontSize: "11.5px", marginTop: "6px" } }, diag ? "Por enquanto a ordem vem do peso na prova e do seu tempo: o tutor ainda não mediu você." : "Praticou há pouco? O assunto rende menos agora e o tutor intercala outro.")));
  // atalho F: começa o Fluxo (só no painel, fora de campos de texto)
  const teclaF = (e) => {
    if (!document.body.contains(cardProximo)) return document.removeEventListener("keydown", teclaF);
    if (e.ctrlKey || e.metaKey || e.altKey || document.querySelector(".modal-fundo, .paleta-fundo")) return;
    if (["INPUT", "TEXTAREA", "SELECT"].includes(document.activeElement?.tagName)) return;
    if (e.key.toLowerCase() === "f" && !vespera) { e.preventDefault(); diag ? comecarFluxo() : acaoProxima(); }
  };
  document.addEventListener("keydown", teclaF);

  // ---------- plano do dia ----------
  const iconeTarefa = { fluxo: "jogar", redacao: "caderno", diagnostico: "prova", revisao: "revisao", fracos: "alvo", avulsa: "raio", simulado: "prova", ensaio: "prova", descanso: "respirar", logistica: "pasta" };
  const acaoTarefa = {
    diagnostico: () => ir("jogar", { aba: "simulados" }),
    redacao: () => toast("Peça à sua IA um tema no estilo da banca, escreva à mão no tempo da prova e peça a correção (habilidade summa-corrigir): a nota entra sozinha pela pasta entrada/."),
    revisao: () => iniciarSessao({ modo: "revisao", concurso: S.concurso }),
    fracos: (t) => iniciarSessao(opcoesFracos(S.concurso, t.quantidade || 20)),
    fluxo: () => iniciarSessao({ modo: "fluxo", concurso: S.concurso }),
    avulsa: () => iniciarSessao({ modo: "avulsa", concurso: S.concurso }),
    simulado: () => ir("jogar", { aba: "simulados" }),
  };
  const cardPlano = h("div.card",
    h("h3", "Plano de hoje", h("span.dir.mudo", `${FASES[hz.fase] || hz.fase} · ${num(Math.max(0, hz.dias))} dias · ${hz.oficial ? "data oficial " + data(hz.prova) : "data fictícia conservadora " + data(hz.prova)}`)),
    hz.passou ? h("div.aviso", { style: { marginBottom: "10px", fontSize: "13px" } },
      `A prova de ${data(hz.passou)} já passou; o plano segue com uma data fictícia. `,
      h("a", { href: "#", on: { click: (e) => { e.preventDefault(); ir("concursos"); } } }, "Escolher o próximo concurso →")) : null,
    p.plano.tarefas.map((t) => h("div.tarefa" + (t.feito ? ".feita" : ""),
      h("div.ic", icone(iconeTarefa[t.tipo] || "alvo")),
      h("div", h("div.t", t.titulo,
          t.feito ? h("span.chip.certo", { style: { marginLeft: "8px" } }, "✓ feito")
            : t.progresso && t.quantidade ? h("span.chip.num", { style: { marginLeft: "8px" } }, `${num(t.progresso)} de ${num(t.quantidade)}`) : null),
        t.detalhe ? h("div.d", t.detalhe) : null, h("div.d", { style: { fontStyle: "italic" } }, t.porque),
        t.tipo === "fracos" ? h("div.d", "Questões: " + (ORIGENS_FRACOS.find(([v]) => v === origemFracos())?.[1] || "Todas as origens").toLowerCase() + " · ",
          h("a", { href: "#", on: { click: (e) => { e.preventDefault(); ir("jogar", { aba: "fracos" }); } } }, "mudar")) : null),
      acaoTarefa[t.tipo] && !t.feito ? h("button.btn.peq" + (t.tipo === "diagnostico" || t.tipo === "revisao" || ((t.tipo === "fracos" || t.tipo === "fluxo") && !p.plano.diagnostico) ? ".prim" : ""), { on: { click: () => acaoTarefa[t.tipo](t) } }, "Começar") : null)),
    h("div.mudo", { style: { fontSize: "12px", marginTop: "8px" } }, `Hoje: ${p.numeros.hoje} questões · ${p.numeros.dias_ativos_30} dias de estudo nos últimos 30`));

  // ---------- onde o estudo rende mais: o ranking inteiro do tutor ----------
  const cardValor = h("div.card",
    h("h3", "Onde o estudo rende mais", h("span.dir.mudo", { title: dicaRende }, "por hora, agora")),
    p.plano.diagnostico ? h("div.mudo", { style: { fontSize: "12.5px", marginBottom: "8px" } }, "Por enquanto a ordem vem do peso de cada assunto na prova e do seu tempo: o modelo ainda não mediu seus pontos fracos. Faça o simulado diagnóstico.") : null,
    tu.indices.slice(0, 8).map((x, i) => linhaTutor(x, i, false)));

  // ---------- mapa do edital ----------
  const cardMapa = h("div.card.span2",
    h("h3", "Mapa do edital", h("span.dir.mudo", "cada quadrado é um assunto; cor = chance de acertar questão média")),
    h("div.grade.g2", { style: { gap: "4px 28px" } }, p.disciplinas.map((d) => h("div.mapa-disc",
      h("div.cab", h("b", d.nome), h("span.mudo.num", { style: { fontSize: "12px" } }, `${num(d.questoes_prova)} q. · `,
        semMedida || d.medidas === 0 ? "não medido" : [`${pct(d.dominio)} · `, h("span", { style: { color: CORES_FAIXA[d.faixa.nivel] } }, d.faixa.rotulo)])),
      h("div.mapa-celulas", d.assuntos.map((a) => {
        // sem medida no assunto, a cor seria só o ponto de partida do modelo: quadrado neutro
        const medido = a.sd <= POUCO_MEDIDO && !semMedida;
        return h("i", {
          title: `${a.nome}\n${medido ? `Domínio: ${pct(a.dominio)} (±${num(a.sd, 2)} logit)` : "Ainda não medido: responda questões deste assunto"}\nQuestões esperadas na prova: ${num(a.esperadas, 1)}${a.edital ? "\nEdital: " + a.edital : ""}`,
          style: { background: medido ? corDominio(a.dominio) : "var(--borda)", width: Math.max(14, Math.min(34, 10 + a.esperadas * 8)) + "px" },
        });
      }))))),
    h("div.mudo", { style: { fontSize: "12px", marginTop: "6px" } }, "Quadrado cinza = ainda não medido. Largura = peso na prova."));

  // ---------- revisão, metacognição, histórico ----------
  const rv = p.revisao;
  const cardRevisao = h("div.card",
    h("h3", "Revisão (FSRS)"),
    h("div.linha", { style: { alignItems: "baseline", gap: "18px" } },
      h("div", h("div.kpi.m.num", num(rv.hoje)), h("div.rotulo", "vencidas hoje")),
      h("div", h("div.kpi.p.num", { style: { color: rv.importantes ? "var(--errado)" : "" } }, num(rv.importantes)), h("div.rotulo", "erros com certeza")),
      h("div", h("div.kpi.p.num", num(rv.total)), h("div.rotulo", "na memória"))),
    h("button.btn" + (rv.hoje ? ".prim" : ""), { style: { marginTop: "12px" }, disabled: !rv.hoje, on: { click: () => iniciarSessao({ modo: "revisao", concurso: S.concurso }) } }, icone("revisao"), rv.hoje ? "Revisar agora" : "Nada vencido"));

  const mc = p.metacognicao;
  const nomesCz = ["Chute", "Dúvida", "Certeza"];
  const cardMeta = h("div.card",
    h("h3", "Você sabe o que sabe?"),
    mc.por.some((x) => x.n) ? h("div.col", mc.por.map((x, i) => h("div",
      h("div.linha.entre", h("span", nomesCz[i]), h("span.num.mudo", x.n ? `${pct(x.taxa)} de acerto · ${x.n}` : "—")),
      h("div.barra", h("i", { style: { width: (x.taxa * 100).toFixed(0) + "%", background: i === 2 && x.taxa < 0.85 && x.n >= 5 ? "var(--errado)" : "var(--ouro)" } }))))) : h("div.mudo", "Marque sua certeza nas questões para medir."),
    mc.excesso_confianca != null ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "10px" } },
      mc.excesso_confianca > 0.08 ? "Confiança acima do acerto: desconfie do \"tenho certeza\"." : mc.excesso_confianca < -0.08 ? "Você sabe mais do que acha: confie mais." : "Confiança bem calibrada.") : null,
    mc.erros_com_certeza ? h("div.chip.errado", { style: { marginTop: "8px" } }, `${mc.erros_com_certeza} erros com certeza (voltam primeiro na revisão)`) : null);

  const hist = (p.historico_rating || []).map((x) => ({ x: x.t, y: x.r }));
  const cardHist = h("div.card.span2",
    h("h3", "Evolução do rating"),
    hist.length < 2 ? h("div.mudo", { style: { fontSize: "13px", padding: "18px 0" } }, "O gráfico aparece depois das primeiras partidas ranqueadas (questão ranqueada ou simulado).") : linha(hist, { faixas: [{ y: 1000, rotulo: "Ouro" }, { y: 1400, rotulo: "Esmeralda" }, { y: 1800, rotulo: "Mestre" }, { y: 2200, rotulo: "Desafiante" }] }));

  const aud = p.numeros.auditoria;
  const cardNumeros = h("div.card",
    h("h3", "Números"),
    h("div.grade.g2", { style: { gap: "12px" } },
      h("div", h("div.kpi.p.num", num(p.numeros.respondidas)), h("div.rotulo", "respondidas")),
      h("div", h("div.kpi.p.num", pct(p.numeros.acerto)), h("div.rotulo", "acerto geral")),
      h("div", h("div.kpi.p.num", num(p.numeros.disponiveis_ineditas)), h("div.rotulo", { title: p.numeros.disponiveis_mesma_banca ? `Inclui ${num(p.numeros.disponiveis_mesma_banca)} de outros concursos da mesma banca, nos assuntos do seu edital` : "Questões que você nunca viu" }, "inéditas p/ você"),
        p.numeros.disponiveis_mesma_banca ? h("div.mudo.num", { style: { fontSize: "11.5px" } }, `${num(p.numeros.disponiveis_mesma_banca)} da mesma banca`) : null,
        p.numeros.disponiveis_reserva ? h("div.mudo.num", { style: { fontSize: "11.5px" }, title: "Inéditas de outras bancas (ou de outro formato) nos mesmos assuntos do seu edital. O Fluxo as usa num assunto quando as da sua banca acabam ali. Não entram na ranqueada nem no simulado." }, `+${num(p.numeros.disponiveis_reserva)} de outras bancas`) : null),
      h("div", h("div.kpi.p.num", aud ? num(aud.brier, 3) : "—"), h("div.rotulo", { title: "Erro de Brier das previsões do próprio modelo (menor é melhor; 0,25 = chute)" }, "auditoria do modelo"))),
    linhaDificuldade(p.numeros.auditoria_dificuldade));

  // ---------- ritmo: o seu tempo por questão contra o passo da prova (D-045) ----------
  const rt = p.ritmo;
  const SIT = { lento: ["lento", "errado", "risco de faltar tempo"], "no-limite": ["no limite", "ouro", "sem folga"], folga: ["com folga", "certo", "sobra tempo"], pouco: ["poucas", "", "menos de 5 respostas com tempo"] };
  const cardRitmo = rt?.orcamento_s ? h("div.card",
    h("h3", rt.prova_no_seu_ritmo_min != null ? "Seu ritmo" : "Tempo da prova", h("span.dir.mudo", { title: `A prova tem ${num(rt.duracao_min)} minutos; tirando ${num(rt.reserva_min)} de reserva para o cartão-resposta, sobra este tempo para cada questão` }, `${duracao(rt.orcamento_s * 1000)} / questão`)),
    rt.prova_no_seu_ritmo_min != null
      ? h("div", { style: { marginBottom: "8px" } },
        h("div.linha", { style: { alignItems: "baseline", gap: "8px" } },
          h("div.kpi.p.num", { style: { whiteSpace: "nowrap", color: rt.prova_no_seu_ritmo_min > rt.duracao_min - rt.reserva_min ? "var(--errado)" : "var(--certo)" } }, `${num(rt.prova_no_seu_ritmo_min)} min`),
          h("span.mudo", `para a prova inteira (ela tem ${num(rt.duracao_min)})`)),
        h("div.mudo", { style: { fontSize: "12px" } }, "No seu passo dos últimos 60 dias: o tempo do meio (mediana) de cada disciplina × as questões dela na prova."))
      : h("div.mudo", { style: { fontSize: "12.5px", marginBottom: "8px" } }, `A prova dá ${duracao(rt.orcamento_s * 1000)} por questão (${num(rt.duracao_min)} minutos, tirando ${num(rt.reserva_min)} para o cartão-resposta). O seu passo aparece aqui depois das primeiras respostas com tempo; um simulado cronometrado mostra o de verdade.`),
    (rt.disciplinas || []).map((d) => {
      const [rot, cls, dica] = SIT[d.situacao] || SIT.pouco;
      return h("div.linha.entre", { style: { padding: "5px 0", borderBottom: "1px solid var(--borda)" } },
        h("span", d.nome),
        h("div.linha", { style: { gap: "8px" } },
          h("span.num.mudo", { style: { fontSize: "12.5px" }, title: `tempo do meio entre ${d.n} respostas` }, duracao(d.mediana_s * 1000)),
          h("span.chip" + (cls ? "." + cls : ""), { title: dica }, rot)));
    })) : null;

  // ---------- certo/errado: quando responder (D-032) ----------
  const ce = p.estrategia_ce;
  const cardCe = ce ? h("div.card",
    h("h3", "Responder ou deixar em branco?"),
    h("div.mudo", { style: { fontSize: "12px", marginBottom: "6px" } }, `A errada desconta: responder compensa acima de ${pct(ce.equilibrio)} de acerto.`),
    ce.niveis.map((nv) => h("div.linha.entre", { style: { padding: "5px 0" } },
      h("span", nv.nivel[0].toUpperCase() + nv.nivel.slice(1)),
      h("span.mudo.num", { style: { fontSize: "12.5px" } }, `${pct(nv.acerto)} de acerto${nv.n ? ` · ${nv.n} resp.` : ""}`),
      h("b", { style: { color: nv.responder ? "var(--certo)" : "var(--errado)" } }, nv.responder ? "Responda" : "Em branco"))),
    h("div.mudo", { style: { fontSize: "12px", marginTop: "6px" } },
      ce.medida ? `Seguir esta regra vale cerca de ${num(ce.ganho_por_100, 1)} ponto(s) a cada 100 itens, contra responder tudo.`
        : `Provisório: com ${ce.n} respostas inéditas neste formato a regra ainda vem quase toda do padrão. Marque a certeza em toda questão para ela virar a sua.`)) : null;

  // ---------- armadilhas: o equívoco por trás dos erros ----------
  const arms = p.armadilhas || [];
  const cardArmadilhas = arms.length ? h("div.card.span2",
    h("h3", "Armadilhas em que você cai", h("span.dir.mudo", "o equívoco por trás do erro")),
    arms.slice(0, 6).map((a) => h("div.linha.entre", { style: { padding: "6px 0", borderBottom: "1px solid var(--borda)" } },
      h("div", h("div", a.armadilha), h("div.mudo", { style: { fontSize: "12px" } }, a.no || "")),
      h("div.linha", { style: { gap: "8px" } },
        a.com_certeza ? h("span.chip.errado", { title: "Vezes em que caiu com certeza" }, `${a.com_certeza} com certeza`) : null,
        h("span.num", `${a.vezes}×`)))),
    h("div.mudo", { style: { fontSize: "12px", marginTop: "8px" } }, "Peça à sua IA questões contra estas armadilhas: o relatório da pasta saida/ já as traz.")) : null;

  el.append(
    cartaoRetro(),
    cardProximo,
    h("div.heroi", { style: { marginTop: "16px" } }, cardRating, cardChance, cardNota),
    h("div.grade.g3", { style: { marginTop: "16px" } }, h("div.span2", cardPlano), cardRevisao),
    h("div.grade.g3", { style: { marginTop: "16px" } }, cardMapa, cardValor),
    h("div.grade.g3", { style: { marginTop: "16px" } }, cardHist, cardMeta),
    h("div.grade.g3", { style: { marginTop: "16px" } }, cardNumeros, cardRitmo, cardCe, cardArmadilhas));
}

// Dificuldade das questões classificada pela IA com protocolo (D-046): ela ajuda a prever o
// seu acerto? O Summa compara as previsões com e sem a classificação (Brier: menor é melhor).
function linhaDificuldade(ad) {
  if (!ad) return null;
  const VER = {
    ajuda: ["ajuda", "certo", "a classificação melhora a previsão do seu acerto"],
    atrapalha: ["atrapalha", "errado", "a classificação piora a previsão: a régua da IA precisa de ajuste"],
    empate: ["sem diferença clara", "", "ainda não dá para dizer se ajuda"],
    medindo: ["medindo", "", `precisa de ${ad.min || 30} respostas inéditas a questões classificadas`],
  };
  const [rot, cls, dica] = VER[ad.veredito] || VER.medindo;
  const det = ad.n ? ` · com ${num(ad.brier_com, 3)} × sem ${num(ad.brier_sem, 3)} em ${num(ad.n)} respostas` : "";
  return h("div.mudo", { style: { fontSize: "12px", marginTop: "10px" }, title: `Brier das previsões com e sem a dificuldade dada pela IA (menor é melhor). ${dica}.` },
    `Dificuldade pela IA: ${num(ad.classificadas)} questões classificadas · `, h(`span.chip${cls ? "." + cls : ""}`, { style: { fontSize: "11px", padding: "1px 7px" } }, rot), det);
}
