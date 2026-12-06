// ESTATÍSTICAS (D-054) — o relatório do dia, da semana, do mês, do ano (ou dos últimos N dias),
// a retrospectiva em cartões e "o que funciona para você".
//
// Ordem da tela = ordem de importância. Primeiro o rating, que é o resultado real (horas são o
// meio). Depois o resumo em frases (feedback), os números do período comparados com o período
// anterior ATÉ O MESMO PONTO (segunda-feira contra segunda-feira, não contra a semana inteira),
// e os gráficos. Todo número tem a explicação a um passar de mouse; no fim, o glossário.
// Respiração e meditação aparecem sem placar: não são competição.
import { api, h, icone, limpar, local, erro, modal, num, pct } from "../lib/base.js";
import { S, ir } from "../app.js";
import { colunas, barrasH, linhaDoTempo, mapaCalor, linhaRating, cifra, fmtMin, hora } from "../lib/estat.js";
import { arvoreSVG, fDoTamanho, ESPECIES } from "../lib/arvores.js";
import { cfg as cfgFoco } from "../lib/relogio.js";

// ------------------------------------------------------------ utilidades
const pp = (x, d = 1) => (x == null || isNaN(x) ? "—" : `${x > 0 ? "+" : x < 0 ? "−" : "±"}${Math.abs(x * 100).toFixed(d).replace(".", ",")} p.p.`);
const iso = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const doIso = (s) => new Date(s + "T12:00:00");
const NOMES = { dia: "Dia", semana: "Semana", mes: "Mês", ano: "Ano", dias: "Últimos dias", tudo: "Tudo" };
const ANTERIOR = { dia: "ontem", semana: "a semana passada", mes: "o mês passado", ano: "o ano passado", dias: "o período anterior" };
const DO_PERIODO = { dia: "do dia", semana: "da semana", mes: "do mês", ano: "do ano", dias: "do período", tudo: "de tudo" };
const NOME_PARTE = { madrugada: "da madrugada", manha: "da manhã", tarde: "da tarde", noite: "da noite" };

/** Diferença com o período anterior, já com a cor (sobe = verde, desce = vermelho). */
function comparacao(atual, antes, rotulo) {
  if (antes == null) return null;
  const d = atual - antes;
  if (antes < 1 && atual >= 1) return h("span.mudo", `${rotulo[0].toUpperCase() + rotulo.slice(1)}: sem registro`);
  if (Math.abs(d) < 1) return h("span.mudo", `igual a ${rotulo}`);
  return h("span", h("b" + (d > 0 ? ".sobe" : ".desce"), `${d > 0 ? "+" : "−"}${fmtMin(Math.abs(d))}`), ` vs ${rotulo}`);
}
const titulo = (t, dir = null) => h("h3", t, dir ? h("span.dir.mudo", dir) : null);
const explica = (...x) => h("p.estat-explica", ...x);

// ------------------------------------------------------------ tela
export async function render(el, params = {}) {
  const st = {
    periodo: params.periodo || local.ler("estat-periodo", "semana"),
    n: local.ler("estat-n", 30),
    ref: params.data ? doIso(params.data) : new Date(),
  };
  const cab = h("div.estat-cab"), corpo = h("div.estat-corpo");
  el.append(h("div.estat", cab, corpo));
  let r = null, desc = null, pedido = 0;

  function mover(k) {
    const d = new Date(st.ref);
    if (st.periodo === "dia") d.setDate(d.getDate() + k);
    else if (st.periodo === "semana") d.setDate(d.getDate() + 7 * k);
    else if (st.periodo === "mes") d.setMonth(d.getMonth() + k, 1);
    else if (st.periodo === "ano") d.setFullYear(d.getFullYear() + k);
    else if (st.periodo === "dias") d.setDate(d.getDate() + st.n * k);
    st.ref = d > new Date() ? new Date() : d;
    carregar();
  }

  function desenharCab() {
    const hoje = iso(new Date()), ultimo = !r || r.periodo.ate >= hoje;
    limpar(cab,
      h("div.segmentado.peq", ["dia", "semana", "mes", "ano", "dias", "tudo"].map((k) =>
        h("button" + (st.periodo === k ? ".sel" : ""), { on: { click: () => { st.periodo = k; st.ref = new Date(); local.gravar("estat-periodo", k); carregar(); } } }, NOMES[k]))),
      st.periodo === "dias" ? h("div.linha.estat-n", [7, 14, 30, 90, 180, 365].map((n) =>
        h("span.chip.clicavel.num" + (st.n === n ? ".sel" : ""), { on: { click: () => { st.n = n; local.gravar("estat-n", n); carregar(); } } }, `${n} dias`))) : null,
      h("div.espaco"),
      st.periodo !== "tudo" ? h("div.linha.estat-nav",
        h("button.btn.peq.fantasma", { title: "Anterior", on: { click: () => mover(-1) } }, icone("voltar")),
        h("b.estat-rotulo", r ? r.periodo.rotulo : "…"),
        h("button.btn.peq.fantasma", { title: "Próximo", disabled: ultimo, on: { click: () => mover(1) } }, icone("seta"))) : h("b.estat-rotulo", r ? r.periodo.rotulo : "…"),
      ["dia", "semana", "mes", "ano"].includes(st.periodo) ? h("button.btn", { on: { click: () => r && retrospectiva(r, desc) } }, icone("livro"), "Retrospectiva") : null);
  }

  async function carregar() {
    const meu = ++pedido;
    desenharCab();
    corpo.classList.add("carregando");
    try {
      const [rr, dd] = await Promise.all([
        api("relatorio", { usuario: S.usuario.id, concurso: S.concurso, periodo: st.periodo, n: st.n, data: iso(st.ref) }),
        desc ? Promise.resolve(desc) : api("descobertas", { usuario: S.usuario.id, concurso: S.concurso }).catch(() => null),
      ]);
      if (meu !== pedido || !document.body.contains(el)) return;
      r = rr; desc = dd;
      desenharCab();
      desenhar();
    } catch (e) { erro(e); } finally { corpo.classList.remove("carregando"); }
  }

  function desenhar() {
    const meta = cfgFoco().meta || 240;
    const ant = ANTERIOR[r.periodo.tipo] ? (r.em_andamento ? `${ANTERIOR[r.periodo.tipo]} até aqui` : ANTERIOR[r.periodo.tipo]) : null;
    const antMin = r.anterior ? (r.em_andamento ? r.anterior.ate_mesmo_ponto_min : r.anterior.estudo_min) : null;
    limpar(corpo,
      h("div.estat-topo", cardRating(r), cardResumo(r)),
      cifras(r, ant, antMin),
      cardSerie(r, meta),
      h("div.grade.g2.estat-grade", cardHoras(r), cardRotina(r)),
      r.calendario ? cardCalendario(r, meta) : null,
      h("div.grade.g2.estat-grade", cardFoco(r), cardPausas(r)),
      h("div.grade.g2.estat-grade", cardQuestoes(r), cardDisciplinas(r)),
      h("div.grade.g2.estat-grade", cardCalma(r), cardBosque(r)),
      cardDescobertas(desc),
      glossario());
    if (params.rolar) { corpo.querySelector("#" + params.rolar)?.scrollIntoView({ block: "start" }); params.rolar = null; }
    if (params.retrospectiva) { params.retrospectiva = false; retrospectiva(r, desc); }
  }

  carregar();
}

// ------------------------------------------------------------ cartões
function cardRating(r) {
  const R = r.rating;
  if (!R || (!R.partidas && !R.pontos?.length)) {
    return h("div.card.estat-rating", titulo("O seu rating", "o resultado que importa"),
      h("div.estat-vazio", h("p", "Nenhuma partida ranqueada neste período."),
        h("p.mudo", "Horas de estudo são o meio; o rating é o placar. Ele só se mexe com questões ranqueadas inéditas, contra a dificuldade de cada uma."),
        h("button.btn.prim", { on: { click: () => ir("ranqueado") } }, icone("raio"), "Ir ao Ranqueado")));
  }
  const d = R.delta || 0;
  return h("div.card.estat-rating", titulo("O seu rating", "o resultado que importa"),
    h("div.estat-rating-num",
      h("b.num", num(R.fim)),
      h("span.estat-delta.num" + (d > 0 ? ".sobe" : d < 0 ? ".desce" : ""), `${d > 0 ? "+" : d < 0 ? "−" : "±"}${num(Math.abs(d))}`),
      h("span.mudo", R.faixa_inicio && R.faixa_inicio !== R.faixa_fim ? `${R.faixa_inicio} → ${R.faixa_fim}` : R.faixa_fim || "")),
    linhaRating(R.pontos || [], { altura: 110, inicio: R.inicio }),
    h("div.mudo.peq-txt", `${R.partidas} partida${R.partidas === 1 ? "" : "s"} ranqueada${R.partidas === 1 ? "" : "s"} · começou em ${num(R.inicio)} · máximo ${num(R.maximo)}`),
    explica("Horas são o meio; o rating é o placar. Ele mede o seu acerto em questão ranqueada inédita, descontada a dificuldade de cada uma: só sobe quando você realmente sabe mais."));
}

function cardResumo(r) {
  return h("div.card.estat-resumo", titulo(`Em resumo`, r.em_andamento && r.anterior ? "o período ainda não acabou" : null),
    r.destaques?.length ? h("ul.estat-destaques", r.destaques.map((t) => h("li", t))) : h("p.mudo", "Nada registrado neste período ainda."),
    r.em_andamento && r.anterior ? explica("Como o período ainda não acabou, a comparação é com o período anterior até o mesmo ponto (até a mesma hora do mesmo dia), não com ele inteiro.") : null);
}

function cifras(r, ant, antMin) {
  const E = r.estudo, F = r.foco, Q = r.questoes, RT = r.rotina, A = Q.acima_do_esperado;
  const tipo = r.periodo.tipo;
  return h("div.grade.g4.estat-cifras",
    cifra("Estudo", fmtMin(E.min), { sub: comparacao(E.min, antMin, ant), tom: "ouro",
      dica: "Tempo de estudo = blocos de foco (sem as pausas) + o tempo de cada questão, unidos: o mesmo minuto nunca conta duas vezes. Respiração e meditação não entram." }),
    tipo === "dia" ? cifra("Foco", fmtMin(E.foco_min), { sub: `${fmtMin(E.questoes_fora_do_foco_min)} de questões fora do relógio`, dica: "Minutos dentro de blocos de foco (Pomodoro ou livre), sem as pausas." })
      : cifra("Dias com estudo", `${E.dias_estudados} de ${E.dias_decorridos}`, { sub: `constância ${pct(E.constancia)}`,
        dica: "Dia com estudo = 10 min ou mais. Constância = dias com estudo ÷ dias do período que já passaram. Não há sequência (streak): um dia perdido não apaga nada." }),
    tipo === "dia" ? cifra("Começo e fim", RT.inicio_tipico ? `${RT.inicio_tipico}–${RT.fim_tipico}` : "—", { sub: `${RT.episodios} episódio${RT.episodios === 1 ? "" : "s"} de estudo`, dica: "Primeiro e último minuto de estudo do dia. Episódio = estudo separado do anterior por mais de 30 min." })
      : cifra("Média por dia", fmtMin(E.media_por_dia_min), { sub: `${fmtMin(E.media_por_dia_estudado_min)} nos dias com estudo`, dica: "Média sobre todos os dias do período que já passaram; a segunda conta só os dias com estudo." }),
    tipo === "dia" ? cifra("Pausas", `${F.pausas.n}`, { sub: F.pausas.n ? `${fmtMin(F.pausas.min)} parado` : "nenhuma pausa declarada", dica: "Pausas declaradas dentro dos blocos de foco. O tempo parado não conta como estudo." })
      : cifra("Melhor dia", E.melhor_dia ? fmtMin(E.melhor_dia.min) : "—", { sub: E.melhor_dia?.rotulo || "", dica: "O dia com mais tempo de estudo no período." }),
    cifra("Blocos de foco", `${F.concluidos + F.interrompidos}`, { sub: F.planejados ? `${F.cumpridos} de ${F.planejados} Pomodoros até o fim` : `${F.livres} livre${F.livres === 1 ? "" : "s"}`,
      dica: "Blocos de foco terminados (concluídos ou interrompidos antes do fim). Pomodoro até o fim = o tempo planejado foi cumprido." + (F.abandonados ? ` ${F.abandonados} desistência(s) (árvore seca).` : "") }),
    cifra("Maior trecho sem parar", RT.maior_trecho ? fmtMin(RT.maior_trecho.min) : "—", { sub: RT.maior_trecho?.rotulo || "",
      dica: "Trecho = estudo contínuo: sem pausa declarada e sem buraco de mais de 3 min entre questões. Mostra a sua capacidade de foco longo." }),
    cifra("Questões", num(Q.n), { sub: Q.n ? `${pct(Q.acerto)} de acerto · mediana ${Math.round(Q.tempo_mediano_s || 0)} s` : "",
      dica: "Todas as respostas do período (inclusive repetidas). O tempo é a mediana por questão." }),
    cifra("Acima do esperado", A?.n ? pp(A.media) : "—", { tom: A?.n >= 20 ? (A.media - 1.64 * A.ep > 0 ? "sobe" : A.media + 1.64 * A.ep < 0 ? "desce" : "") : "",
      sub: A?.n ? `${A.n} inéditas: ${pct(A.real)} real × ${pct(A.esperado)} esperado` : "sem questões inéditas",
      dica: "Nas questões inéditas, o seu acerto menos a chance que o modelo dava antes de você responder (já descontada a dificuldade e o quanto você sabia). Positivo = você está aprendendo mais rápido do que o modelo previa." + (A?.n ? ` Erro-padrão ±${(A.ep * 100).toFixed(1).replace(".", ",")} p.p.` : "") }));
}

function cardSerie(r, meta) {
  const s = r.serie, tipo = r.periodo.tipo;
  if (!s?.pontos?.length) return null;
  const hojeIso = iso(new Date());
  const destaque = s.pontos.findIndex((p) => p.data === hojeIso);
  const n = s.pontos.length;
  const op = { altura: 190, meta: s.unidade === "dia" ? meta : null, destaque: destaque >= 0 ? destaque : null, cada: s.unidade === "hora" ? 3 : n > 16 ? Math.ceil(n / 12) : 1 };
  const pontos = s.pontos.map((p, i) => ({ ...p,
    dica: s.unidade === "hora" ? `${i}h–${i + 1}h: ${fmtMin(p.min)}` : s.unidade === "mes" ? `${p.rotulo}: ${p.futuro ? "ainda não chegou" : fmtMin(p.min)}` : undefined }));
  const nome = s.unidade === "hora" ? "Hora a hora" : s.unidade === "mes" ? "Mês a mês" : "Dia a dia";
  return h("div.card.estat-serie", titulo(nome, s.unidade === "dia" ? `linha tracejada: sua meta de ${fmtMin(meta)} (muda no Foco)` : null),
    tipo === "dia" ? h("div.estat-ldt", linhaDoTempo(r.linha)) : null,
    colunas(pontos, op),
    tipo === "dia" ? explica("A linha do tempo mostra o dia como ele foi: faixa dourada = estudo, blocos de foco com as pausas hachuradas, questões em azul, respiração e meditação em roxo. Passe o mouse para ver cada trecho.") : null);
}

function cardHoras(r) {
  const H = r.horas || [], tot = H.reduce((a, b) => a + b, 0);
  if (!tot) return h("div.card", titulo("Que horas você estuda"), h("p.mudo", "Nada ainda neste período."));
  const pontos = H.map((m, i) => ({ rotulo: `${i}h`, min: m, dica: `${i}h–${i + 1}h: ${fmtMin(m)} (${pct(m / tot)})` }));
  const maior = [...r.partes].sort((a, b) => b.min - a.min)[0];
  return h("div.card", titulo("Que horas você estuda", r.pico_hora != null ? `pico: ${r.pico_hora}h–${r.pico_hora + 1}h` : null),
    colunas(pontos, { altura: 130, cada: 3, destaque: r.pico_hora }),
    barrasH(r.partes.map((p) => ({ nome: p.nome[0].toUpperCase() + p.nome.slice(1), valor: p.min, texto: `${pct(p.fracao)} · ${fmtMin(p.min)}`,
      dica: `${p.nome}: ${fmtMin(p.min)} (${pct(p.fracao)} do estudo)` }))),
    r.periodo.tipo !== "dia" && r.periodo.dias >= 14 && r.semana ? h("div.estat-sub", h("div.rotulo", "Dia da semana"),
      colunas(r.semana.map((d) => ({ rotulo: d.rotulo, min: d.min, dica: `${d.rotulo}: ${fmtMin(d.min)} no total` })), { altura: 100 })) : null,
    explica(`Você estuda mais ${NOME_PARTE[maior.id] || maior.nome}. Somado o período inteiro, minuto a minuto. Para saber em que horário você ACERTA mais (não só estuda mais), veja "O que funciona para você", abaixo.`));
}

function cardRotina(r) {
  const R = r.rotina, F = r.foco;
  const linha = (rot, val, dica) => h("div.estat-linha", { "data-dica": dica }, h("span", rot), h("b.num", val));
  return h("div.card", titulo("A sua rotina"),
    linha("Começa por volta de", R.inicio_tipico || "—", "Mediana do primeiro minuto de estudo de cada dia estudado."),
    linha("Termina por volta de", R.fim_tipico || "—", "Mediana do último minuto de estudo de cada dia estudado."),
    linha("Episódios de estudo por dia", R.episodios_por_dia ? num(R.episodios_por_dia, 1) : "—", "Episódio = um período de estudo; se você ficar mais de 30 min sem estudar, o próximo é outro episódio. Muitos episódios curtos = dia fragmentado."),
    linha("Duração típica de um episódio", R.episodio_mediano_min ? fmtMin(R.episodio_mediano_min) : "—", "Mediana da duração dos episódios (pausas curtas no meio contam dentro do episódio)."),
    linha("Trecho típico sem parar", R.trecho_mediano_min ? fmtMin(R.trecho_mediano_min) : "—", "Mediana dos trechos contínuos: sem pausa declarada e sem buraco de mais de 3 min. É quanto tempo, de verdade, você fica sem parar."),
    linha("Foco em trechos de 25 min ou mais", F.min ? pct(F.fracao_trechos_longos) : "—", "Fração do tempo de foco passada em trechos contínuos de 25 min ou mais. Alto = foco profundo; baixo = estudo picado."),
    explica("Fragmentado ou contínuo? Compare o trecho típico com o tamanho dos seus blocos: se o trecho é bem menor, algo está interrompendo (veja as pausas e as distrações)."));
}

function cardCalendario(r, meta) {
  return h("div.card", titulo("Calendário", "cada quadrado é um dia; a cor, quanto você estudou"),
    h("div.estat-calendario", mapaCalor(r.calendario, { meta })),
    explica(`Mais escuro = menos estudo; o dourado claro é a sua meta (${fmtMin(meta)}) ou mais. Constância vale mais que dias heroicos: o cérebro consolida a memória entre um dia e outro.`));
}

function cardFoco(r) {
  const F = r.foco;
  if (!F.blocos) return h("div.card", titulo("Blocos de foco"), h("p.mudo", "Nenhum bloco de foco neste período."), h("button.btn", { on: { click: () => ir("foco", { aba: "pomodoro" }) } }, icone("foco"), "Começar um"));
  const notas = F.notas || [0, 0, 0, 0, 0], totN = notas.reduce((a, b) => a + b, 0);
  return h("div.card", titulo("Blocos de foco", `${fmtMin(F.min)} de foco`),
    h("div.estat-chips",
      h("span.chip", { "data-dica": "Blocos que chegaram ao fim (Pomodoro cumprido ou bloco livre terminado)" }, `${F.concluidos} concluído${F.concluidos === 1 ? "" : "s"}`),
      F.interrompidos ? h("span.chip", { "data-dica": "Pomodoros terminados antes do tempo planejado" }, `${F.interrompidos} terminado${F.interrompidos === 1 ? "" : "s"} antes`) : null,
      F.abandonados ? h("span.chip", { "data-dica": "Desistências: a árvore secou. O tempo de foco que houve conta como estudo." }, `${F.abandonados} desistência${F.abandonados === 1 ? "" : "s"}`) : null,
      h("span.chip", `${F.pomodoros} Pomodoro${F.pomodoros === 1 ? "" : "s"} · ${F.livres} livre${F.livres === 1 ? "" : "s"}`)),
    h("div.estat-linha", { "data-dica": "Distrações que você marcou (D) sem sair da cadeira, por hora de foco." }, h("span", "Distrações marcadas"), h("b.num", `${F.distracoes} · ${num(F.distracoes_por_hora || 0, 1)} por hora`)),
    h("div.estat-linha", { "data-dica": "Mediana dos trechos de foco sem pausa." }, h("span", "Trecho típico de foco"), h("b.num", fmtMin(F.trecho_mediano_min))),
    h("div.estat-linha", { "data-dica": "A nota (1 a 5) que você deu ao próprio foco no fim de cada bloco." }, h("span", "Nota média do foco"), h("b.num", F.nota_media ? num(F.nota_media, 1) : "—")),
    totN ? h("div.estat-notas", notas.map((n, i) => h("div", { "data-dica": `Nota ${i + 1}: ${n} bloco${n === 1 ? "" : "s"}` },
      h("i", { style: { height: `${Math.max(n ? 3 : 0, (100 * n) / Math.max(...notas))}%` } }), h("span", String(i + 1))))) : null,
    explica("A nota é a sua sensação; as descobertas lá embaixo dizem se ela acompanha o acerto. Distração marcada não é falha: perceber que a atenção fugiu é o próprio treino."));
}

function cardPausas(r) {
  const P = r.foco.pausas;
  return h("div.card", titulo("O que interrompeu você", P.n ? `${P.n} pausa${P.n === 1 ? "" : "s"} · ${fmtMin(P.min)}` : null),
    P.n ? [barrasH(P.motivos.map((m) => ({ nome: m.motivo, valor: m.min, texto: `${m.n}× · ${fmtMin(m.min)}`, dica: `${m.motivo}: ${m.n} pausa${m.n === 1 ? "" : "s"}, ${fmtMin(m.min)} no total` })), { cor: "var(--texto-2)" }),
      h("div.estat-linha", { "data-dica": "Pausas por hora de foco. Uma a cada Pomodoro é normal; muito mais que isso é um estudo picado." }, h("span", "Pausas por hora de foco"), h("b.num", num(P.por_hora || 0, 1)))]
      : h("p.mudo", "Nenhuma pausa declarada neste período."),
    explica("Pausa honesta: o motivo que você escolheu quando parou. O tempo parado não conta como estudo. Se \"Celular\" ou \"Me chamaram\" lideram, o ambiente é o primeiro lugar a mexer."));
}

function cardQuestoes(r) {
  const Q = r.questoes, A = Q.acima_do_esperado;
  return h("div.card", titulo("Questões"),
    h("div.grade.g2.estat-mini",
      cifra("Respondidas", num(Q.n), { sub: Q.n ? `${pct(Q.acerto)} de acerto` : "", dica: "Todas as respostas do período, inclusive repetidas (revisão)." }),
      cifra("Inéditas", num(Q.ineditas), { sub: Q.ineditas ? `${pct(Q.acerto_ineditas)} de acerto` : "", dica: "Primeira vez que você viu a questão: é o acerto que mede o que você sabe de verdade." }),
      cifra("No relógio do Foco", Q.n ? pct(Q.no_foco / Q.n) : "—", { sub: `${num(Q.no_foco)} dentro de blocos`, dica: "Respostas dadas com um bloco de foco rodando (fora das pausas)." }),
      cifra("Acima do esperado", A?.n ? pp(A.media) : "—", { sub: A?.n ? `${pct(A.real)} × ${pct(A.esperado)}` : "", dica: "Acerto real nas inéditas menos o que o modelo previa antes de cada resposta." })),
    explica("Acerto cru engana: questão fácil infla, difícil derruba. \"Acima do esperado\" desconta a dificuldade de cada questão e o quanto você sabia no dia, por isso é a medida justa de progresso."));
}

function cardDisciplinas(r) {
  const D = r.foco.por_disciplina || [], I = r.questoes.ineditas_por_disciplina || [];
  return h("div.card", titulo("Onde foi o tempo"),
    D.length ? barrasH(D.map((d) => ({ nome: d.nome, valor: d.min, texto: fmtMin(d.min), dica: `${d.nome}: ${fmtMin(d.min)} de foco` }))) : h("p.mudo", "Escolha a disciplina ao começar um bloco de foco e o tempo de cada uma aparece aqui."),
    I.length ? h("div.estat-sub", h("div.rotulo", "Inéditas por disciplina (acerto · acima do esperado)"),
      barrasH(I.map((d) => ({ nome: d.nome, valor: d.n, texto: `${d.n} · ${pct(d.acerto)} · ${pp(d.acima, 0)}`, dica: `${d.nome}: ${d.n} inéditas, ${pct(d.acerto)} de acerto, ${pp(d.acima)} contra o esperado` })), { cor: "var(--info)" })) : null);
}

function cardCalma(r) {
  const C = r.calma;
  const bloco = (nome, x, aba) => h("div.estat-calma", h("div.rotulo", nome),
    x.sessoes ? [h("div.estat-linha", h("span", "Sessões"), h("b.num", `${x.sessoes} em ${x.dias} dia${x.dias === 1 ? "" : "s"}`)),
      h("div.estat-linha", h("span", "Tempo"), h("b.num", fmtMin(x.min))),
      x.horario_tipico ? h("div.estat-linha", h("span", "Horário típico"), h("b.num", x.horario_tipico)) : null,
      Object.keys(x.padroes || {}).length ? h("div.mudo.peq-txt", "Padrões: " + Object.entries(x.padroes).map(([k, n]) => `${k} (${n})`).join(", ")) : null]
      : h("p.mudo", h("a.link", { on: { click: () => ir("foco", { aba }) } }, "Nenhuma sessão: experimentar →")));
  return h("div.card", titulo("Calma", "sem placar"),
    h("div.grade.g2", bloco("Respiração", C.respiracao, "respiracao"), bloco("Meditação", C.meditacao, "meditacao")),
    explica("Respiração e meditação não competem com nada nem com ninguém: aqui é só o registro. A única pergunta que o Summa faz é se elas mudam o seu acerto, nas descobertas abaixo."));
}

function cardBosque(r) {
  const B = r.bosque || [];
  const vivas = B.filter((a) => !a.seca).length;
  return h("div.card", titulo(`Bosque ${DO_PERIODO[r.periodo.tipo] || ""}`, B.length ? `${vivas} viva${vivas === 1 ? "" : "s"}${B.length - vivas ? ` · ${B.length - vivas} seca${B.length - vivas === 1 ? "" : "s"}` : ""}` : null),
    B.length ? h("div.estat-bosque", B.slice(-80).map((a) => h("span", { "data-dica": `${ESPECIES[a.especie]?.nome || "Árvore"}${a.seca ? " seca" : ""} · ${a.disciplina || "outra coisa"} · ${fmtMin(a.min)} · ${new Date(a.inicio).toLocaleDateString("pt-BR", { day: "numeric", month: "short" })} ${hora(a.inicio)}`,
      html: arvoreSVG(a.especie, { f: a.seca ? 0.7 : fDoTamanho(a.tamanho), seca: a.seca, semente: a.id }) })))
      : h("p.mudo", "Cada bloco de foco planta uma árvore."),
    h("a.link", { on: { click: () => ir("foco", { aba: "bosque" }) } }, "ver o bosque inteiro →"));
}

// ------------------------------------------------------------ o que funciona para você
const VEREDITO = { melhor: ["melhor", "certo"], pior: ["pior", "errado"], igual: ["sem diferença clara", ""], medindo: ["medindo", ""] };
function linhaEfeito(e) {
  const [rot, cls] = VEREDITO[e.veredito] || ["", ""];
  if (e.veredito === "medindo" || e.efeito == null) {
    const falta = Math.max(0, (e.min || 30) - (e.n || 0));
    return h("div.efeito.medindo", { "data-dica": e.explica },
      h("div.ef-nome", e.titulo, h("span.mudo", ` · ${e.n || 0} resposta${e.n === 1 ? "" : "s"}`)),
      h("div.ef-eixo", h("div.ef-progresso", h("i", { style: { width: `${Math.min(100, (100 * (e.n || 0)) / (e.min || 30))}%` } }))),
      h("span.ef-val.mudo", falta ? `faltam ${falta}` : "—"),
      h("span.chip", "medindo"));
  }
  const L = 0.15, X = (v) => `${(100 * (Math.max(-L, Math.min(L, v)) + L)) / (2 * L)}%`;
  return h("div.efeito", { "data-dica": `${e.explica} Diferença crua ${pp(e.bruto)}; depois do encolhimento ${pp(e.efeito)} (90%: ${pp(e.baixo)} a ${pp(e.alto)}). ${e.n} respostas no grupo, ${e.n_resto} no resto.` },
    h("div.ef-nome", e.titulo, h("span.mudo", ` · ${num(e.n)} resp.`)),
    h("div.ef-eixo", h("i.ef-zero"), h("i.ef-int" + (cls ? "." + cls : ""), { style: { left: X(e.baixo), width: `calc(${X(e.alto)} - ${X(e.baixo)})` } }), h("i.ef-ponto" + (cls ? "." + cls : ""), { style: { left: X(e.efeito) } })),
    h("span.ef-val.num", pp(e.efeito)),
    h("span.chip" + (cls ? "." + cls : ""), rot));
}

function cardDescobertas(D) {
  if (!D) return null;
  const grupo = (nome, itens, nota) => itens?.length ? h("div.ef-grupo", h("div.rotulo", nome), itens.map(linhaEfeito), nota ? h("div.mudo.peq-txt", nota) : null) : null;
  const eixo = h("div.efeito.ef-escala", h("div"), h("div.ef-eixo", ["−15", "−10", "−5", "0", "+5", "+10", "+15"].map((t, i) => h("span", { style: { left: `${(100 * i) / 6}%` } }, t))), h("span.mudo", "p.p."), h("span"));
  const sug = [D.sugestao_horario, D.sugestao_pausa].filter(Boolean);
  return h("div.card.estat-descobertas#descobertas",
    titulo("O que funciona para você", `${num(D.n)} respostas inéditas analisadas · todo o histórico`),
    sug.length ? h("div.estat-sugestoes", sug.map((s) => h("div.estat-sugestao", icone("alvo"), h("span", s)))) : null,
    h("p.estat-explica", D.como_ler),
    eixo,
    grupo("Hora do dia", D.partes_do_dia),
    grupo("Cansaço", D.cansaco),
    grupo("Hábitos", D.habitos),
    cardSemanas(D.semanas));
}

/** Horas por semana × variação do rating na semana (dispersão) + a correlação com intervalo. */
function cardSemanas(W) {
  if (!W) return null;
  const pts = (W.pontos || []).filter((p) => p.delta_rating != null);
  const C = W.correlacao;
  const cx = h("div.ef-grupo", h("div.rotulo", "Mais horas = mais rating?"));
  if (pts.length < 3) {
    cx.append(h("p.mudo", `Precisa de pelo menos ${W.min_semanas} semanas com partidas ranqueadas (há ${pts.length}).`));
    return cx;
  }
  const W0 = 520, H0 = 200, p = 30;
  const xs = pts.map((x) => x.horas), ys = pts.map((x) => x.delta_rating);
  // escala vertical robusta: uma semana fora da curva não achata as outras (ela fica na borda; a dica diz o valor)
  const abs = ys.map(Math.abs).sort((a, b) => a - b), q90 = abs[Math.min(abs.length - 1, Math.floor(abs.length * 0.9))];
  const x0 = 0, x1 = Math.max(...xs) * 1.08 || 1, yM = Math.max(10, q90 * 1.35);
  const X = (v) => p + ((W0 - 2 * p) * (v - x0)) / (x1 - x0), Y = (v) => H0 / 2 - ((H0 / 2 - 14) * Math.max(-yM, Math.min(yM, v))) / yM;
  const caixa = h("div.estat-dispersao");
  let svg = `<svg viewBox="0 0 ${W0} ${H0}" preserveAspectRatio="none"><line x1="${p}" x2="${W0 - p}" y1="${Y(0)}" y2="${Y(0)}" class="zero"/>`;
  for (let hh = 0; hh <= x1; hh += x1 > 40 ? 10 : 5) svg += `<line x1="${X(hh)}" x2="${X(hh)}" y1="8" y2="${H0 - 14}" class="grade"/><text x="${X(hh)}" y="${H0 - 2}">${hh} h</text>`;
  svg += `<text x="${p - 4}" y="${Y(yM * 0.8)}" class="ey">+${Math.round(yM * 0.8)}</text><text x="${p - 4}" y="${Y(-yM * 0.8)}" class="ey">−${Math.round(yM * 0.8)}</text></svg>`;
  caixa.innerHTML = svg;
  for (const q of pts) caixa.append(h("i.disp-ponto", { style: { left: `${(100 * X(q.horas)) / W0}%`, top: `${(100 * Y(q.delta_rating)) / H0}%` },
    "data-dica": `Semana de ${new Date(q.semana + "T12:00").toLocaleDateString("pt-BR", { day: "numeric", month: "short" })}: ${num(q.horas, 1)} h de estudo, rating ${q.delta_rating > 0 ? "+" : ""}${num(q.delta_rating)}` }));
  cx.append(caixa,
    C ? h("div.estat-linha", h("span", `Correlação (${C.n} semanas)`), h("b.num", `r = ${num(C.r, 2)} (90%: ${num(C.baixo, 2)} a ${num(C.alto, 2)})`)) : null,
    h("p.estat-explica", C?.leitura || `Precisa de ${W.min_semanas} semanas com partidas ranqueadas para calcular.`, " Cada ponto é uma semana: horas de estudo (eixo horizontal) e quanto o rating mudou nela (vertical). r perto de +1 = semanas com mais horas são semanas de mais rating; perto de 0 = as horas, sozinhas, não explicam (aí pesa COMO você estuda)."));
  return cx;
}

function glossario() {
  const itens = [
    ["Tempo de estudo", "União dos blocos de foco (menos as pausas) com o tempo de cada questão respondida. Se você responde questões dentro de um Pomodoro, aquele minuto conta uma vez só. Questão sem tempo registrado conta 1 min; nenhuma conta mais de 10."],
    ["Dia com estudo", "10 min ou mais de estudo entre a meia-noite e a meia-noite seguinte."],
    ["Episódio", "Um período de estudo. Mais de 30 min sem estudar começa outro episódio."],
    ["Trecho", "Estudo contínuo: sem pausa declarada e sem buraco de mais de 3 min entre questões."],
    ["Até o mesmo ponto", "Com o período em andamento, a comparação é com o período anterior cortado no mesmo ponto (terça às 15h contra terça às 15h da semana passada)."],
    ["Acima do esperado", "Acerto nas questões inéditas menos a chance que o modelo do Summa dava ANTES de você responder. Já desconta a dificuldade da questão e o quanto você sabia naquele dia."],
    ["Encolhimento e intervalo de 90%", "Com poucas respostas, qualquer diferença pode ser sorte. O Summa puxa cada diferença para zero na medida da incerteza e só diz \"melhor\" ou \"pior\" quando o intervalo de 90% inteiro fica de um lado do zero."],
    ["Por que não há sequência (streak)", "Sequência de dias é mecânica de vício: faz estudar para não perder o número, e um dia perdido desanima. O Summa mede constância (fração de dias) e o que importa: o rating."],
  ];
  return h("details.card.estat-glossario", h("summary", icone("livro"), "Como cada número é calculado"),
    h("dl", itens.map(([t, d]) => [h("dt", t), h("dd", d)])));
}

// ------------------------------------------------------------ retrospectiva (cartões)
// "Relembrar como foi": o período contado em cartões, um número grande por vez.
export function retrospectiva(r, desc = null) {
  const E = r.estudo, F = r.foco, Q = r.questoes, R = r.rating, tipo = r.periodo.tipo;
  const nomeP = { dia: "O seu dia", semana: "A sua semana", mes: "O seu mês", ano: "O seu ano" }[tipo] || "O seu período";
  const cart = [];
  const add = (rot, grande, ...resto) => cart.push(h("div.retro-cartao", h("div.rotulo", rot), h("div.retro-grande.num", grande), ...resto));
  // capa
  cart.push(h("div.retro-cartao.capa", h("img.retro-logo", { src: "img/summa-simbolo.svg", alt: "" }), h("div.rotulo", "Retrospectiva"), h("h2", nomeP), h("p.retro-sub", r.periodo.rotulo),
    h("p.mudo", "Use ← → ou clique nas laterais.")));
  if (!E.min) {
    add("Estudo", "0 min", h("p", "Nada registrado neste período. O próximo começa com um bloco de foco."));
  } else {
    add("Tempo de estudo", fmtMin(E.min), h("p", tipo === "dia" ? `das ${r.rotina.inicio_tipico || "?"} às ${r.rotina.fim_tipico || "?"}` : `em ${E.dias_estudados} dia${E.dias_estudados === 1 ? "" : "s"} com estudo, de ${E.dias_decorridos}`),
      r.anterior ? h("p.mudo", comparacao(E.min, r.em_andamento ? r.anterior.ate_mesmo_ponto_min : r.anterior.estudo_min, ANTERIOR[tipo])) : null,
      r.serie?.pontos?.length > 1 ? colunas(r.serie.pontos, { altura: 120, cada: r.serie.unidade === "hora" ? 4 : r.serie.pontos.length > 16 ? Math.ceil(r.serie.pontos.length / 8) : 1 }) : null);
    if (tipo !== "dia" && E.melhor_dia) add("O seu melhor dia", fmtMin(E.melhor_dia.min), h("p", E.melhor_dia.rotulo));
    if (r.serie?.unidade === "mes") {
      const m = [...r.serie.pontos].filter((p) => !p.futuro).sort((a, b) => b.min - a.min)[0];
      if (m?.min) add("O mês mais forte", new Date(m.data + "T12:00").toLocaleDateString("pt-BR", { month: "long" }), h("p", fmtMin(m.min) + " de estudo"));
    }
    const maior = [...r.partes].sort((a, b) => b.min - a.min)[0];
    add("O seu horário", r.pico_hora != null ? `${r.pico_hora}h` : "—", h("p", `Você estudou mais ${NOME_PARTE[maior.id] || maior.nome} (${pct(maior.fracao)} do tempo).`),
      colunas(r.horas.map((m, i) => ({ rotulo: `${i}h`, min: m })), { altura: 100, cada: 6, destaque: r.pico_hora }));
    if (F.blocos) add("Foco", `${F.concluidos + F.interrompidos} bloco${F.concluidos + F.interrompidos === 1 ? "" : "s"}`,
      h("p", r.rotina.maior_trecho ? `Maior trecho sem parar: ${fmtMin(r.rotina.maior_trecho.min)} (${r.rotina.maior_trecho.rotulo}).` : ""),
      F.nota_media ? h("p.mudo", `Nota média do seu foco: ${num(F.nota_media, 1)} de 5.`) : null);
    if (F.pausas.n) {
      const m = F.pausas.motivos[0];
      add("O que mais interrompeu", m.motivo, h("p", `${m.n} pausa${m.n === 1 ? "" : "s"}, ${fmtMin(m.min)}. No total, ${F.pausas.n} pausas e ${fmtMin(F.pausas.min)} parado.`));
    }
  }
  if (Q.n) add("Questões", num(Q.n), h("p", `${pct(Q.acerto)} de acerto${Q.ineditas ? `; nas ${num(Q.ineditas)} inéditas, ${pct(Q.acerto_ineditas)}` : ""}.`),
    Q.acima_do_esperado?.n ? h("p.mudo", `${pp(Q.acima_do_esperado.media)} contra o que o modelo esperava.`) : null);
  if (r.bosque?.length) {
    const vivas = r.bosque.filter((a) => !a.seca).length;
    add("O seu bosque", `${vivas} árvore${vivas === 1 ? "" : "s"}`, h("div.retro-bosque", r.bosque.slice(-60).map((a) => h("span", { html: arvoreSVG(a.especie, { f: a.seca ? 0.7 : fDoTamanho(a.tamanho), seca: a.seca, semente: a.id }) }))));
  }
  if (R && (R.partidas || R.pontos?.length)) {
    add("O resultado que importa", `${num(R.inicio)} → ${num(R.fim)}`, h("p" + (R.delta > 0 ? ".sobe" : R.delta < 0 ? ".desce" : ""), `${R.delta > 0 ? "+" : R.delta < 0 ? "−" : "±"}${num(Math.abs(R.delta))} de rating · ${R.faixa_inicio === R.faixa_fim ? R.faixa_fim : `${R.faixa_inicio} → ${R.faixa_fim}`}`),
      linhaRating(R.pontos || [], { altura: 100, inicio: R.inicio }));
  }
  const prox = desc?.sugestao_horario || desc?.sugestao_pausa;
  cart.push(h("div.retro-cartao.fim", h("div.rotulo", "Para o próximo"), h("ul.estat-destaques", (r.destaques || []).slice(0, 4).map((t) => h("li", t))),
    prox ? h("div.estat-sugestao", icone("alvo"), h("span", prox)) : null));

  let i = 0;
  const barras = h("div.retro-barras", cart.map(() => h("i")));
  const palco = h("div.retro-palco");
  const m = modal([barras, palco, h("div.retro-nav",
    h("button.btn.fantasma", { on: { click: () => ir_(-1) } }, icone("voltar"), "Anterior"),
    h("span.mudo.num", ""),
    h("button.btn.prim", { on: { click: () => ir_(1) } }, "Próximo", icone("seta")))]);
  m.caixa.classList.add("modal-retro");
  const contador = m.caixa.querySelector(".retro-nav .num"), proxBtn = m.caixa.querySelector(".retro-nav .btn.prim");
  function mostrar() {
    palco.replaceChildren(cart[i]);
    cart[i].classList.remove("entra"); void cart[i].offsetWidth; cart[i].classList.add("entra");
    barras.querySelectorAll("i").forEach((b, k) => b.classList.toggle("cheia", k <= i));
    contador.textContent = `${i + 1} / ${cart.length}`;
    limpar(proxBtn, i === cart.length - 1 ? "Fechar" : ["Próximo", icone("seta")]);
  }
  function ir_(d) {
    if (i + d >= cart.length) return sair();
    i = Math.max(0, i + d); mostrar();
  }
  palco.addEventListener("click", (e) => ir_(e.clientX - palco.getBoundingClientRect().left < palco.clientWidth / 3 ? -1 : 1));
  function tecla(e) {
    if (!document.body.contains(m.caixa)) return document.removeEventListener("keydown", tecla, true);
    if (e.key === "ArrowRight" || e.key === " ") { e.preventDefault(); e.stopPropagation(); ir_(1); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); e.stopPropagation(); ir_(-1); }
    else if (e.key === "Escape") { e.preventDefault(); sair(); }
  }
  function sair() { document.removeEventListener("keydown", tecla, true); m.fechar(); }
  document.addEventListener("keydown", tecla, true);
  mostrar();
}

// ------------------------------------------------------------ cartão no painel
// Uma vez por período: ontem (todo dia), a semana passada (segunda e terça), o mês passado (dias
// 1 a 3), o ano passado (1 a 7 de janeiro). Mostra o mais largo que ainda não foi visto.
export function cartaoRetro() {
  const caixa = h("div.retro-painel");
  caixa.hidden = true;
  (async () => {
    if (!S.usuario) return;
    const hoje = new Date(), ontem = new Date(hoje.getFullYear(), hoje.getMonth(), hoje.getDate() - 1);
    const cands = [];
    if (hoje.getMonth() === 0 && hoje.getDate() <= 7) cands.push(["ano", new Date(hoje.getFullYear() - 1, 11, 31)]);
    if (hoje.getDate() <= 3) cands.push(["mes", new Date(hoje.getFullYear(), hoje.getMonth(), 0)]);
    if ([1, 2].includes(hoje.getDay())) cands.push(["semana", new Date(hoje.getFullYear(), hoje.getMonth(), hoje.getDate() - ((hoje.getDay() + 6) % 7) - 1)]);
    cands.push(["dia", ontem]);
    for (const [tipo, d] of cands) {
      const chave = `retro-visto:${S.usuario.id}:${tipo}:${iso(d)}`;
      if (local.ler(chave, false)) continue;
      let r;
      try { r = await api("relatorio", { usuario: S.usuario.id, concurso: S.concurso, periodo: tipo, data: iso(d) }); } catch { return; }
      if (!r.estudo.min && !r.questoes.n) continue;
      const visto = () => { local.gravar(chave, true); caixa.remove(); };
      const nome = { dia: "Como foi ontem", semana: "Como foi a sua semana", mes: "Como foi o seu mês", ano: "Como foi o seu ano" }[tipo];
      const R = r.rating;
      limpar(caixa, h("div.card.retro-cartao-painel",
        h("div.retro-p-texto", h("div.rotulo", nome), h("b", r.periodo.rotulo),
          h("div.retro-p-nums",
            h("span", h("b.num", fmtMin(r.estudo.min)), " de estudo"),
            tipo !== "dia" ? h("span", h("b.num", `${r.estudo.dias_estudados}`), ` de ${r.estudo.dias_decorridos} dias`) : null,
            r.questoes.n ? h("span", h("b.num", num(r.questoes.n)), ` questões · ${pct(r.questoes.acerto)}`) : null,
            R?.partidas ? h("span", h("b.num" + (R.delta > 0 ? ".sobe" : R.delta < 0 ? ".desce" : ""), `${R.delta > 0 ? "+" : R.delta < 0 ? "−" : "±"}${num(Math.abs(R.delta))}`), " de rating") : null)),
        h("div.linha",
          h("button.btn.prim", { on: { click: () => { visto(); retrospectiva(r); } } }, icone("livro"), "Relembrar"),
          h("button.btn", { on: { click: () => { visto(); ir("estatisticas", { periodo: tipo, data: iso(d) }); } } }, icone("grafico"), "Relatório"),
          h("button.btn.fantasma.peq", { title: "Dispensar", on: { click: visto } }, "×"))));
      caixa.hidden = false;
      return;
    }
  })();
  return caixa;
}
