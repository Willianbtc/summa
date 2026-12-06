// FOCO — estudo com relógio (Pomodoro ou livre), o bosque, respiração guiada e meditação.
//
// Estudo (D-053): o bloco é do banco, não da tela. Começo, cada pausa com o motivo honesto
// (louça, rua, me chamaram…), as distrações que você marca, a nota que dá ao próprio foco: tudo
// gravado na hora, e o relógio continua quando você sai daqui para responder questões (o chip
// no topo mostra o tempo). Cada bloco planta uma árvore: a espécie vem da disciplina, ela cresce
// enquanto você estuda e seca se você desistir no meio.
//
// Respiração: a contagem na tela É a respiração. Inspirando, os números sobem (1, 2, 3, 4);
// soltando, descem (4, 3, 2, 1); segurando, pontos acendem um por segundo. Toda fase dura um
// número inteiro de segundos, para a contagem ser exata. A bolha segue o volume do pulmão numa
// curva de seno; o anel em volta é o ciclo inteiro. Um único relógio (acumulado só enquanto
// roda) move tudo: pausar congela no ponto exato.
import { api, h, icone, limpar, duracao, nativo, toast, local, confirmar, erro } from "../lib/base.js";
import { S } from "../app.js";
import { tom, sino, somLigado } from "../lib/som.js";
import * as relogio from "../lib/relogio.js";
import { arvoreSVG, ESPECIES, fDoTamanho } from "../lib/arvores.js";
import { fmtMin, linhaDoTempo, hora, colunas } from "../lib/estat.js";

const minTxt = fmtMin;

// ------------------------------------------------------------ o que a ciência diz
// Curto, honesto e com a fonte: o que se sabe, o tamanho do efeito e o que ainda não se sabe.
const CIENCIA = {
  pomodoro: [
    ["Pausas curtas funcionam", "Uma meta-análise de 22 estudos (Albulescu et al., 2022, PLOS ONE) achou que micropausas de até 10 min aumentam a disposição e diminuem a fadiga; o ganho no desempenho é pequeno, e maior em tarefas repetitivas do que nas que exigem raciocínio."],
    ["Pausa marcada × pausa quando der vontade", "Estudantes que pararam em horários fixos (Pomodoro) relataram menos cansaço e mais concentração do que os que pararam quando sentiam vontade, com o mesmo tanto de matéria feito no mesmo tempo (Biwer et al., 2023, British Journal of Educational Psychology). O Pomodoro protege você do \"só mais um pouco\" que vira exaustão."],
    ["Pausa boa é pausa sem tela", "Na pausa, levantar, andar, beber água e olhar longe descansam; rede social e mensagens continuam gastando a mesma atenção que o estudo usa. Por isso o Summa pergunta o motivo de cada pausa: você descobre o que mais interrompe o seu estudo."],
    ["E o bloco livre?", "No bloco livre (às vezes chamado de Flowtime) o relógio sobe e você para quando a concentração cai; o intervalo é 1/5 do tempo focado. Bom para leitura longa e redação. A evidência é menor que a do Pomodoro: use o que, nas suas estatísticas, rende mais acerto."],
  ],
  coerente: [
    ["O que é", "Respirar 5,5 a 6 vezes por minuto deixa o ritmo do coração subir e descer junto com a respiração (ressonância). A variabilidade do coração, que mede o freio do estresse, aumenta (Lehrer & Gevirtz, 2014, Frontiers in Psychology)."],
    ["Quanto ajuda", "Uma meta-análise de 223 estudos (Laborde et al., 2022, Neuroscience & Biobehavioral Reviews) confirma: respirar devagar aumenta a variabilidade cardíaca já durante a prática, e o efeito fica um pouco depois. É o padrão mais estudado e o mais seguro."],
    ["Na prática", "Serve a qualquer hora, inclusive entre blocos. Não precisa encher demais: o ritmo importa mais que o volume."],
  ],
  suspiro: [
    ["O estudo", "Num estudo randomizado com 111 pessoas, 5 minutos por dia durante um mês de suspiro cíclico (expiração longa) melhoraram o humor e baixaram a frequência respiratória de repouso mais do que a meditação de atenção plena (Balban et al., 2023, Cell Reports Medicine)."],
    ["Por que deve funcionar", "A explicação proposta: o segundo gole de ar reabre alvéolos que fecharam, e a expiração longa puxa o freio do coração (nervo vago). Na prática, um ou dois ciclos já baixam a tensão: bom antes de uma prova."],
    ["O que não se sabe", "Foi um estudo, com pessoas saudáveis, e o efeito no humor foi moderado. Não é tratamento de ansiedade: é uma ferramenta."],
  ],
  quadrada: [
    ["O que é", "Quatro tempos iguais. É usada por militares e atletas para manter a calma sob pressão."],
    ["Evidência", "Há poucos estudos sobre ela especificamente. O que se sabe vem da respiração lenta em geral (≈ 4 respirações por minuto aqui): mais variabilidade cardíaca e atenção presa na contagem. Se segurar o ar incomodar, use a coerente."],
  ],
  r478: [
    ["O que é", "Inspire 4, segure 7, solte 8: ≈ 3 respirações por minuto, com a expiração mais longa que a inspiração."],
    ["Evidência", "Estudos pequenos mostram queda da frequência cardíaca e da pressão logo depois; não há grandes ensaios. Use para relaxar ou para dormir na véspera, não para entrar em foco. Faltou ar? Use a coerente."],
  ],
  sua: [
    ["Regra que vale para todas", "Soltar mais devagar do que inspira acalma (expiração longa ativa o freio do coração); tempos iguais mantêm o alerta. Entre 4,5 e 6,5 respirações por minuto fica a faixa mais estudada."],
  ],
  meditacao: [
    ["O que se sabe", "Uma revisão da JAMA Internal Medicine com 47 ensaios (Goyal et al., 2014) achou efeito moderado da meditação de atenção plena sobre ansiedade e depressão, parecido com o de um antidepressivo em atenção primária, e pouca evidência sobre atenção e sono."],
    ["Para estudar", "Duas semanas de treino (45 min, 4 vezes por semana, mais 10 min diários em casa) aumentaram a nota de leitura num exame do tipo GRE e a memória de trabalho, e diminuíram a mente que divaga (Mrazek et al., 2013, Psychological Science). Em quem nunca meditou, 13 min por dia por 8 semanas melhoraram atenção, memória e humor (Basso et al., 2019, Behavioural Brain Research)."],
    ["O que é exagero", "Muitos estudos são pequenos e sem grupo de controle ativo; o efeito real costuma ser menor que o anunciado (Van Dam et al., 2018, Perspectives on Psychological Science). Meditação não substitui sono nem horas de questão: é treino de voltar a atenção para onde você quer."],
  ],
};
const blocoCiencia = (chave, aberto = false) => CIENCIA[chave] ? h("details.ciencia", aberto ? { open: true } : {},
  h("summary", icone("livro"), "O que a ciência diz"), CIENCIA[chave].map(([t, x]) => h("div.ciencia-item", h("b", t), h("p", x)))) : null;

// ------------------------------------------------------------ padrões de respiração
// tipo de fase → rótulo, como a contagem anda, volume do pulmão ao fim (0 vazio … 1 cheio), cor
const TIPOS = {
  inspira: { rotulo: "Inspire", conta: "sobe", vol: 1, cor: "#D9A441" },
  mais: { rotulo: "Mais um pouco", conta: "mais", vol: 1, cor: "#F3CD74" },
  segura: { rotulo: "Segure", conta: "pontos", cor: "#BFA36A" },
  solta: { rotulo: "Solte", conta: "desce", vol: 0, cor: "#7B95FF" },
  vazio: { rotulo: "Segure vazio", conta: "pontos", cor: "#5A6AB0" },
};
const PADROES = {
  coerente: {
    nome: "Coerente", fases: [["inspira", 5], ["solta", 5]],
    desc: "Seis respirações por minuto, sem pausa: o ritmo em que o coração entra em ressonância com a respiração. A qualquer hora, inclusive entre blocos de estudo.",
    dicas: { inspira: "pelo nariz, enchendo a barriga", solta: "devagar, sem empurrar" },
  },
  suspiro: {
    nome: "Suspiro cíclico", fases: [["inspira", 3, 0.8], ["mais", 1], ["solta", 6]],
    desc: "Inspire pelo nariz, complete com um gole curto de ar e solte longo pela boca. Um dos jeitos mais rápidos de baixar a tensão.",
    dicas: { inspira: "pelo nariz", mais: "mais um gole de ar, pelo nariz", solta: "longo, pela boca" },
  },
  quadrada: {
    nome: "Quadrada", fases: [["inspira", 4], ["segura", 4], ["solta", 4], ["vazio", 4]],
    desc: "Quatro tempos iguais: inspire, segure cheio, solte, segure vazio. Prende a atenção na contagem; bom para entrar em foco ou antes da prova.",
    dicas: { inspira: "pelo nariz", segura: "sem travar a garganta", solta: "devagar", vazio: "ombros soltos" },
  },
  r478: {
    nome: "4-7-8", fases: [["inspira", 4], ["segura", 7], ["solta", 8]],
    desc: "Inspire 4, segure 7, solte 8. Para relaxar ou dormir na véspera.",
    dicas: { inspira: "pelo nariz, em silêncio", segura: "cheio, sem forçar", solta: "pela boca, num sopro" },
  },
  sua: {
    nome: "Sua", fases: null,
    desc: "Monte o seu ritmo. Pausa 0 = sem pausa.",
    dicas: {},
  },
};
const SUA_PADRAO = { inspira: 4, segura: 0, solta: 6, vazio: 0 };

function fasesDe(chave) {
  let cru = PADROES[chave].fases;
  if (!cru) {
    const s = { ...SUA_PADRAO, ...local.ler("resp-sua", {}) };
    cru = [["inspira", Math.max(1, s.inspira)], ["segura", s.segura], ["solta", Math.max(1, s.solta)], ["vazio", s.vazio]].filter(([, n]) => n > 0);
  }
  let ini = 0;
  const F = cru.map(([tipo, s, vol]) => {
    const f = { tipo, s, ...TIPOS[tipo], vol: vol ?? TIPOS[tipo].vol, iniMs: ini * 1000, fimMs: (ini + s) * 1000, iniSeg: ini };
    ini += s;
    return f;
  });
  for (let k = 0; k < 2 * F.length; k++) {
    const i = k % F.length, ant = F[(i + F.length - 1) % F.length];
    if (F[i].vol == null) F[i].vol = ant.vol ?? 0;
  }
  F.forEach((f, i) => (f.vIni = F[(i + F.length - 1) % F.length].vol));
  return F;
}
const rotuloRitmo = (F) => F.map((f) => (f.tipo === "mais" ? "+" + f.s : f.s)).join(" · ").replace(" · +", " + ");

// ------------------------------------------------------------ pausas honestas
const MOTIVOS = [
  ["Água/banheiro", "💧"], ["Casa", "🧺"], ["Rua", "🚪"], ["Me chamaram", "🗣️"], ["Celular", "📱"], ["Cansaço", "😮‍💨"], ["Fome", "🍽️"], ["Outro", "•"],
];
const DICAS_INTERVALO = [
  "Levante e ande um pouco: o corpo parado cansa a cabeça.",
  "Beba água.",
  "Olhe para longe (uma janela, o fim do corredor): os olhos descansam do perto.",
  "Nada de rede social: ela gasta a mesma atenção que o estudo usa.",
  "Respire devagar por um minuto (aba Respiração).",
  "Alongue o pescoço e os ombros.",
];

// ------------------------------------------------------------ tela
export async function render(el, params) {
  const tituloOriginal = document.title;
  const palco = h("div.foco-palco");
  const abas = h("div.foco-abas");
  const hoje = h("div.foco-hoje-caixa");
  el.append(h("div.foco-topo", abas, h("button.btn.fantasma.peq", { title: "Tela cheia", on: { click: () => nativo.telaCheia() } }, icone("cheia"), "Tela cheia")), palco, hoje);

  let resumo = null;
  async function atualizarHoje() {
    try {
      resumo = await api("resumo_foco", { usuario: S.usuario.id, concurso: S.concurso });
      desenharHoje();
    } catch { hoje.replaceChildren(); }
  }
  function desenharHoje() {
    if (!resumo) return;
    const r = resumo, c = relogio.cfg();
    const meta = c.meta || 240, feito = r.estudo_hoje_min || 0;
    const calma = [(r.hoje.respiracao || 0) > 0.5 ? `${minTxt(r.hoje.respiracao)} respirando` : null, (r.hoje.meditacao || 0) > 0.5 ? `${minTxt(r.hoje.meditacao)} meditando` : null].filter(Boolean);
    const passoMeta = (d) => { const n = { ...relogio.cfg(), meta: Math.max(30, Math.min(720, meta + d)) }; local.gravar("pomodoro", n); desenharHoje(); };
    limpar(hoje,
      h("div.foco-hoje-topo",
        h("div", h("div.rotulo", "Hoje"),
          h("div.foco-hoje-num", h("b.num", minTxt(feito)), h("span.mudo", ` de estudo · meta ${minTxt(meta)}`),
            h("span.meta-passo", h("button.btn.peq.fantasma", { title: "Meta menor", on: { click: () => passoMeta(-30) } }, "−"), h("button.btn.peq.fantasma", { title: "Meta maior", on: { click: () => passoMeta(30) } }, "+"))),
          h("div.meta-barra", { "data-dica": `${Math.round((100 * feito) / meta)}% da meta de hoje` }, h("i", { style: { width: Math.min(100, (100 * feito) / meta) + "%" } })),
          h("div.mudo.peq-txt", [`${r.blocos} bloco${r.blocos === 1 ? "" : "s"} de foco`, ...calma].join(" · "), " · ",
            h("a.link", { on: { click: () => import("../app.js").then((m) => m.ir("estatisticas", { periodo: "dia" })) } }, "relatório do dia →"))),
        h("div.foco-7", { title: "" }, colunas(r.dias.map((d, i) => ({ rotulo: d.rotulo, min: d.min, data: d.data })), { altura: 92, meta, destaque: 6 }))),
      linhaDoTempo(r.linha));
  }

  const opcoes = [["pomodoro", "Estudo", "foco"], ["bosque", "Bosque", "arvore"], ["respiracao", "Respiração", "respirar"], ["meditacao", "Meditação", "alvo"]];
  let atual = null, ctl = { parar() {} };
  function trocar(k) {
    ctl.parar(); atual = k; local.gravar("foco-aba", k);
    limpar(abas, opcoes.map(([v, t, ic]) => h("button" + (v === atual ? ".sel" : ""), { on: { click: () => trocar(v) } }, icone(ic), t)));
    ctl = { respiracao, pomodoro, meditacao, bosque }[k]();
  }

  // teclado: espaço começa/pausa; no estudo D = distraí, T = terminar, + = 5 min a mais
  function tecla(e) {
    if (!document.body.contains(el)) return document.removeEventListener("keydown", tecla);
    if (e.ctrlKey || e.metaKey || e.altKey || document.querySelector(".modal-fundo, .paleta-fundo")) return;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) return;
    const k = e.key.toLowerCase();
    // o botão focado não pode receber o mesmo espaço (seria um clique a mais, desfazendo)
    if (k === " ") { e.preventDefault(); if (e.target !== document.body) e.target.blur?.(); ctl.alternar?.(); }
    else if (k === "r") ctl.reiniciar?.();
    else if (k === "s") ctl.pular?.();
    else if (k === "d") ctl.distrai?.();
    else if (k === "t") ctl.terminar?.();
    else if (k === "+" || k === "=") ctl.mais?.();
  }
  document.addEventListener("keydown", tecla);

  function botaoSom() {
    const b = h("button.btn.fantasma", { title: "Som (liga/desliga)" });
    const pintar = () => limpar(b, icone(somLigado() ? "som" : "mudo"), somLigado() ? "Som" : "Mudo");
    b.addEventListener("click", () => { local.gravar("foco-som", !somLigado()); pintar(); if (somLigado()) tom(440, 523, 0.5, 0.1); });
    pintar();
    return b;
  }
  const registrar = (tipo, ms, extra = {}) => ms >= 15000 && api("foco_registrar", { usuario: S.usuario.id, tipo, ms: Math.round(ms), extra }).then(atualizarHoje).catch(() => {});
  const vivo = (n) => document.body.contains(n);

  // ---------------------------------------------------------- estudo (Pomodoro / livre)
  function pomodoro() {
    const R = relogio.R;
    let estadoAnt = null, fAnt = -1;
    const discs = () => resumo?.disciplinas || [];
    const nomeDisc = (id) => discs().find((d) => d.id === id)?.nome || id;
    const especieDe = (id) => discs().find((d) => d.id === id)?.especie || "ipe-amarelo";

    const raiz = h("div.estudo");
    const RR = 168, C = 2 * Math.PI * RR;
    function anel() {
      const a = h("div.estudo-anel");
      a.innerHTML = `<svg viewBox="0 0 380 380"><circle cx="190" cy="190" r="${RR}" class="trilho"/><circle cx="190" cy="190" r="${RR}" class="arco" stroke-dasharray="${C}" stroke-dashoffset="${C}"/></svg>`;
      a.append(h("div.estudo-arvore"));
      return a;
    }

    // ---- preparação
    function vistaPreparo() {
      const c = relogio.cfg();
      let modo = local.ler("foco-modo", "pomodoro"), disc = local.ler("foco-disc:" + S.concurso, null);
      if (disc && !discs().some((d) => d.id === disc)) disc = null;
      const a = anel();
      const tempo = h("div.estudo-tempo.num");
      const intencao = h("input.estudo-intencao", { type: "text", maxlength: 200, placeholder: "O que você vai fazer neste bloco? (opcional: \"30 questões de crase\", \"ler a aula de juros\")" });
      const caixaModo = h("div.segmentado"), caixaPreset = h("div.linha.resp-duracoes"), caixaAjuste = h("div.resp-sua"), caixaDisc = h("div.estudo-discs");
      caixaAjuste.hidden = true;
      const pintarArvore = () => { a.querySelector(".estudo-arvore").innerHTML = arvoreSVG(especieDe(disc), { f: 0.06, semente: 7 }); };
      function pintar() {
        const cc = relogio.cfg();
        limpar(caixaModo, [["pomodoro", "Pomodoro", "tempo marcado, intervalo sozinho"], ["livre", "Livre", "o relógio sobe; você para quando quiser"]].map(([k, t, d]) =>
          h("button" + (modo === k ? ".sel" : ""), { title: d, on: { click: () => { modo = k; local.gravar("foco-modo", k); pintar(); } } }, h("b", t), h("span", d))));
        caixaPreset.hidden = modo !== "pomodoro";
        const iguais = (f, p) => cc.foco === f && cc.pausa === p;
        limpar(caixaPreset, h("span.rotulo", "Blocos"), [[25, 5], [50, 10], [90, 20]].map(([f, p]) =>
          h("span.chip.clicavel.num" + (iguais(f, p) ? ".sel" : ""), { on: { click: () => salvar({ foco: f, pausa: p, longa: Math.min(30, p * 3) }) } }, `${f}/${p}`)),
          h("span.chip.clicavel" + (!caixaAjuste.hidden ? ".sel" : ""), { on: { click: () => { caixaAjuste.hidden = !caixaAjuste.hidden; pintar(); } } }, icone("ajustar"), "ajustar"));
        const campo = (k, rot, min, max, passo) => h("div.passo", h("span.rotulo", rot),
          h("button.btn.peq", { on: { click: () => salvar({ [k]: Math.max(min, cc[k] - passo) }) } }, "−"), h("b.num", String(cc[k])),
          h("button.btn.peq", { on: { click: () => salvar({ [k]: Math.min(max, cc[k] + passo) }) } }, "+"));
        const liga = (k, rot) => h("label.liga", h("input", { type: "checkbox", checked: !!cc[k], on: { change: (e) => salvar({ [k]: e.target.checked }) } }), rot);
        limpar(caixaAjuste, campo("foco", "Foco (min)", 5, 180, 5), campo("pausa", "Intervalo", 1, 60, 1), campo("longa", "Intervalo longo", 5, 60, 5), campo("cada", "Longo a cada", 2, 8, 1),
          h("div.ligas", liga("autoPausa", "O intervalo começa sozinho"), liga("autoBloco", "O próximo bloco começa sozinho")));
        limpar(caixaDisc, h("span.rotulo", "Em quê?"),
          discs().map((d) => h("button.disc" + (disc === d.id ? ".sel" : ""), { title: `${d.nome} · ${ESPECIES[d.especie]?.nome}`, on: { click: () => { disc = disc === d.id ? null : d.id; local.gravar("foco-disc:" + S.concurso, disc); pintar(); } } },
            h("span.disc-arvore", { html: arvoreSVG(d.especie, { f: 0.85, semente: 3 }) }), d.nome)),
          h("button.disc" + (disc == null ? ".sel" : ""), { on: { click: () => { disc = null; local.gravar("foco-disc:" + S.concurso, null); pintar(); } } }, h("span.disc-arvore", { html: arvoreSVG("ipe-amarelo", { f: 0.85, semente: 3 }) }), "Outra coisa"));
        tempo.textContent = modo === "pomodoro" ? duracao(cc.foco * 60000) : "0:00";
        pintarArvore();
      }
      function salvar(mud) { local.gravar("pomodoro", { ...relogio.cfg(), ...mud }); pintar(); desenharHoje(); }
      async function comecar() {
        const cc = relogio.cfg();
        try {
          await relogio.comecar({ tipo: modo, planejado_min: modo === "pomodoro" ? cc.foco : null, disciplina: disc, intencao: intencao.value.trim() || null, concurso: S.concurso });
        } catch (e) { erro(e); }
      }
      pintar();
      raiz.dataset.discs = String(discs().length);
      const n = relogio.noCiclo(), c2 = relogio.cfg();
      limpar(raiz, h("div.estudo-preparo", caixaModo, caixaDisc, intencao,
        h("div.estudo-centro", a, h("div.estudo-sob", tempo, h("div.mudo", modo === "pomodoro" && n ? `${n} bloco${n > 1 ? "s" : ""} hoje · intervalo longo a cada ${c2.cada}` : "uma semente espera"))),
        h("div.linha.resp-botoes", h("button.btn.prim.grande", { on: { click: comecar } }, icone("jogar"), "Começar", h("span.tecla", "Espaço")), botaoSom()),
        caixaPreset, caixaAjuste,
        h("p.foco-desc", "O relógio continua se você for responder questões: o tempo aparece no topo. Pausou? Diga o motivo, sem culpa: o tempo parado não conta como estudo, e você descobre o que mais interrompe o seu dia."),
        blocoCiencia("pomodoro")));
      return { alternar: comecar };
    }

    // ---- bloco em andamento (ou pausado)
    function vistaBloco() {
      const b = R.bloco;
      const a = anel();
      const tempo = h("div.estudo-tempo.num"), sub = h("div.mudo"), info = h("div.estudo-info");
      const motivos = h("div.motivos");
      const titulo = h("div.estudo-titulo",
        b.disciplina ? h("span.chip.ouro", nomeDisc(b.disciplina)) : null,
        b.intencao ? h("span.estudo-int", "“" + b.intencao + "”") : null,
        h("span.mudo", `${b.tipo === "livre" ? "bloco livre" : "Pomodoro"} · começou às ${hora(b.inicio)}`));
      const pausarBtn = h("button.btn.prim.grande", { on: { click: () => alternar() } });
      const distBtn = h("button.btn", { title: "Me distraí sem sair da cadeira (D)", on: { click: () => distrai() } }, "Me distraí", h("span.tecla", "D"));
      const maisBtn = b.tipo === "pomodoro" ? h("button.btn", { title: "5 minutos a mais (+)", on: { click: () => mais() } }, "+5 min") : null;
      const fimBtn = h("button.btn", { title: "Terminar e guardar (T)", on: { click: () => terminar() } }, icone("bandeira"), b.tipo === "livre" ? "Terminar" : "Terminar agora", h("span.tecla", "T"));
      const desisteBtn = h("button.btn.fantasma", { title: "A árvore seca; o tempo de foco que houve continua contando", on: { click: () => desistir() } }, "Desistir");
      function desenhar() {
        const agora = Date.now(), bb = R.bloco;
        if (!bb) return;
        const p = relogio.pausado(bb), f = relogio.crescimento(bb, agora);
        a.classList.toggle("pausado", p);
        a.querySelector(".arco").setAttribute("stroke-dashoffset", (C * (1 - f)).toFixed(2));
        if (Math.abs(f - fAnt) > 0.004 || p !== a._p) {
          fAnt = f; a._p = p;
          a.querySelector(".estudo-arvore").innerHTML = arvoreSVG(especieDe(bb.disciplina), { f: Math.max(0.03, f), semente: bb.id });
        }
        const rest = relogio.restanteMs(bb, agora);
        if (p) {
          tempo.textContent = duracao(relogio.pausaAtualMs(bb, agora));
          sub.textContent = "em pausa (não conta como estudo)";
        } else if (rest != null) {
          tempo.textContent = duracao(Math.max(0, rest));
          sub.textContent = `restam · ${minTxt(relogio.focoMs(bb, agora) / 60000)} de foco`;
        } else {
          tempo.textContent = duracao(relogio.focoMs(bb, agora));
          sub.textContent = f < 1 ? "de foco · a árvore fica adulta com 90 min" : "de foco · árvore adulta";
        }
        const np = bb.pausas.length, pms = bb.pausas.reduce((s, x) => s + ((x.fim ?? agora) - x.ini), 0);
        info.textContent = [np ? `${np} pausa${np > 1 ? "s" : ""} (${minTxt(pms / 60000)})` : "sem pausas", bb.distracoes ? `${bb.distracoes} distraç${bb.distracoes > 1 ? "ões" : "ão"}` : null,
          bb.extra?.estendido_min ? `+${bb.extra.estendido_min} min` : null].filter(Boolean).join(" · ");
        limpar(pausarBtn, p ? [icone("jogar"), "Voltar"] : [icone("pausa"), "Pausar"], h("span.tecla", "Espaço"));
        distBtn.disabled = p;
        if (maisBtn) maisBtn.disabled = p;
        motivos.hidden = !p;
        if (p) {
          const atualM = bb.pausas.at(-1).motivo;
          if (motivos.dataset.m !== atualM) {
            motivos.dataset.m = atualM;
            limpar(motivos, h("div.rotulo", "O que foi? (fica nas suas estatísticas)"), h("div.motivos-lista", MOTIVOS.map(([m, e]) =>
              h("button.motivo" + (m === atualM ? ".sel" : ""), { on: { click: () => relogio.pausar(m).catch(erro) } }, h("span", e), m))));
          }
        }
      }
      async function alternar() {
        try { if (relogio.pausado(R.bloco)) { await relogio.retomar(); tom(523, 659, 0.3, 0.06); } else { await relogio.pausar("Outro"); tom(523, 392, 0.3, 0.06); } } catch (e) { erro(e); }
      }
      async function distrai() {
        if (!R.bloco || relogio.pausado(R.bloco)) return;
        try { await relogio.distracao(); toast("Anotado. Volte para a questão: perceber já é metade do treino."); } catch (e) { erro(e); }
      }
      async function mais() { if (R.bloco?.tipo === "pomodoro") try { await relogio.estender(5); } catch (e) { erro(e); } }
      async function terminar() {
        const bb = R.bloco;
        if (!bb) return;
        const est = bb.tipo === "livre" || (bb.planejado_ms && relogio.focoMs(bb) >= bb.planejado_ms) ? "concluido" : "interrompido";
        try { await relogio.terminar(est); } catch (e) { erro(e); }
      }
      async function desistir() {
        if (!(await confirmar("Desistir deste bloco?", "A árvore seca e fica assim no bosque. O tempo de foco que já houve continua contando como estudo. Se você só precisa parar um pouco, use Pausar.", "Desistir"))) return;
        try { await relogio.terminar("abandonado"); } catch (e) { erro(e); }
      }
      limpar(raiz, h("div.estudo-bloco", titulo,
        h("div.estudo-centro", a, h("div.estudo-sob", tempo, sub, info)),
        motivos,
        h("div.linha.resp-botoes", pausarBtn, distBtn, maisBtn, fimBtn, desisteBtn, botaoSom())));
      desenhar();
      return { desenhar, alternar, distrai, mais, terminar };
    }

    // ---- fim do bloco: a árvore plantada, a nota, o intervalo
    function vistaFim() {
      const b = R.ultimo, iv = R.intervalo;
      const tam = b?.arvore?.tamanho || 1, seca = b?.estado === "abandonado";
      const tempoIv = h("div.estudo-tempo.num"), barraIv = h("div.meta-barra.iv", h("i"));
      const dica = h("div.iv-dica", DICAS_INTERVALO[Math.floor(Math.random() * DICAS_INTERVALO.length)]);
      const notaCx = h("div.notas");
      const anot = h("input.estudo-intencao", { type: "text", maxlength: 300, placeholder: "Uma linha sobre o bloco (opcional): o que rendeu, o que atrapalhou", value: b?.extra?.anotacao || "" });
      const salvarAnot = () => { const v = anot.value.trim(); if (v && v !== (b?.extra?.anotacao || "")) relogio.avaliar(null, v).then(() => toast("Anotado.")).catch(erro); };
      anot.addEventListener("keydown", (e) => e.key === "Enter" && (anot.blur()));
      anot.addEventListener("blur", salvarAnot);
      function pintarNotas() {
        const n = R.ultimo?.nota;
        limpar(notaCx, h("span.rotulo", "Como foi o seu foco?"), [1, 2, 3, 4, 5].map((k) =>
          h("button.nota" + (n === k ? ".sel" : n && k < n ? ".cheia" : ""), { title: ["", "Disperso", "Fraco", "Ok", "Bom", "Total"][k], on: { click: () => relogio.avaliar(k).then(pintarNotas).catch(erro) } }, String(k))),
          h("span.mudo.peq-txt", n ? ["", "disperso", "fraco", "ok", "bom", "foco total"][n] : "1 disperso · 5 foco total"));
      }
      const pausas = b?.pausas || [];
      const titulo = !b ? "Pronto para o próximo bloco" : seca ? "A árvore secou" : b.estado === "concluido" ? (b.tipo === "livre" ? "Bloco livre guardado" : "Bloco concluído") : "Bloco guardado";
      const detalhe = !b ? "" : [`${minTxt(b.foco_ms / 60000)} de foco`, b.disciplina ? nomeDisc(b.disciplina) : null,
        pausas.length ? `${pausas.length} pausa${pausas.length > 1 ? "s" : ""} (${minTxt(pausas.reduce((s, p) => s + (p.fim - p.ini), 0) / 60000)}: ${[...new Set(pausas.map((p) => p.motivo))].join(", ")})` : "sem pausas",
        b.distracoes ? `${b.distracoes} distraç${b.distracoes > 1 ? "ões" : "ão"}` : null].filter(Boolean).join(" · ");
      const proximo = async () => {
        salvarAnot();
        const cc = relogio.cfg(), modo = b?.tipo || local.ler("foco-modo", "pomodoro");
        try { await relogio.comecar({ tipo: modo, planejado_min: modo === "pomodoro" ? cc.foco : null, disciplina: b?.disciplina ?? null, intencao: null, concurso: S.concurso }); } catch (e) { erro(e); }
      };
      const sugerida = b?.pausa_sugerida || relogio.cfg().pausa;
      limpar(raiz, h("div.estudo-fim",
        b ? h("div.fim-arvore" + (seca ? ".seca" : ""), { html: arvoreSVG(b.arvore?.especie, { f: seca ? 0.7 : fDoTamanho(tam), seca, semente: b.id }) }) : null,
        h("div.fim-texto",
          h("h2", titulo),
          b ? h("p.mudo", detalhe) : null,
          seca ? h("p.mudo", "O tempo de foco que houve continua contando como estudo. Árvore seca não é castigo: é o registro honesto de um bloco que não deu.") :
            b ? h("p.mudo", `${ESPECIES[b.arvore?.especie]?.nome || "Árvore"} plantada no seu bosque.`) : null,
          b && !seca ? [notaCx, anot] : null,
          iv ? h("div.iv", h("div.rotulo", iv.longa ? "Intervalo longo" : "Intervalo"), h("div.linha", tempoIv, h("span.mudo", "levante da cadeira")), barraIv, dica) : null,
          h("div.linha.resp-botoes",
            h("button.btn.prim.grande", { on: { click: proximo } }, icone("jogar"), iv ? "Pular o intervalo e começar" : "Próximo bloco", h("span.tecla", "Espaço")),
            iv ? h("button.btn", { on: { click: () => relogio.pularIntervalo() } }, "Encerrar o intervalo") :
              b && !seca ? h("button.btn", { on: { click: () => relogio.comecarIntervalo(sugerida, false) } }, `Intervalo de ${sugerida} min`) : null,
            h("button.btn.fantasma", { on: { click: () => { R.ultimo = null; relogio.pularIntervalo(); } } }, "Voltar ao início")))));
      if (b && !seca) pintarNotas();
      function desenhar() {
        if (!R.intervalo) return;
        const agora = Date.now(), x = R.intervalo;
        tempoIv.textContent = duracao(Math.max(0, x.fim - agora));
        barraIv.firstChild.style.width = (100 * Math.min(1, (agora - x.ini) / (x.fim - x.ini))) + "%";
      }
      desenhar();
      return { desenhar, alternar: proximo };
    }

    // ---- quem desenha o quê
    let vista = null;
    function decidir() {
      if (!vivo(raiz)) return;
      const est = R.bloco ? "bloco:" + R.bloco.id : R.intervalo || R.ultimo ? "fim:" + (R.ultimo?.id || 0) + ":" + !!R.intervalo : "preparo";
      if (est !== estadoAnt) {
        if (estadoAnt?.startsWith("bloco:") && !R.bloco) atualizarHoje();
        estadoAnt = est; fAnt = -1;
        vista = R.bloco ? vistaBloco() : R.intervalo || R.ultimo ? vistaFim() : vistaPreparo();
      } else vista?.desenhar?.();
    }
    limpar(palco, raiz);
    const sair = relogio.ouvir(decidir);
    decidir();
    // resumo (disciplinas) chega depois: redesenha a preparação com elas
    const id = setInterval(() => { if (!vivo(raiz)) return clearInterval(id); if (resumo?.disciplinas?.length && estadoAnt === "preparo" && raiz.dataset.discs === "0") { estadoAnt = null; decidir(); } }, 300);
    return {
      parar() { sair(); clearInterval(id); },
      alternar: () => vista?.alternar?.(),
      distrai: () => vista?.distrai?.(),
      terminar: () => vista?.terminar?.(),
      mais: () => vista?.mais?.(),
    };
  }

  // ---------------------------------------------------------- bosque
  function bosque() {
    let periodo = local.ler("bosque-periodo", "mes"), ref = new Date();
    const cab = h("div.bosque-cab"), cena = h("div.bosque-cena"), legenda = h("div.bosque-legenda"), resumoEl = h("div.bosque-resumo");
    function janela() {
      const d = new Date(ref);
      let ini, fim, rot;
      if (periodo === "semana") {
        ini = new Date(d.getFullYear(), d.getMonth(), d.getDate() - ((d.getDay() + 6) % 7));
        fim = new Date(ini.getFullYear(), ini.getMonth(), ini.getDate() + 7);
        rot = `${ini.toLocaleDateString("pt-BR", { day: "numeric", month: "short" })} a ${new Date(fim - 1).toLocaleDateString("pt-BR", { day: "numeric", month: "short" })}`;
      } else if (periodo === "mes") {
        ini = new Date(d.getFullYear(), d.getMonth(), 1); fim = new Date(d.getFullYear(), d.getMonth() + 1, 1);
        rot = ini.toLocaleDateString("pt-BR", { month: "long", year: "numeric" });
      } else if (periodo === "ano") {
        ini = new Date(d.getFullYear(), 0, 1); fim = new Date(d.getFullYear() + 1, 0, 1); rot = String(d.getFullYear());
      } else { ini = null; fim = null; rot = "desde o começo"; }
      return { ini: ini?.getTime() ?? null, fim: fim?.getTime() ?? null, rot };
    }
    function mover(k) {
      const d = new Date(ref);
      if (periodo === "semana") d.setDate(d.getDate() + 7 * k);
      else if (periodo === "mes") d.setMonth(d.getMonth() + k);
      else if (periodo === "ano") d.setFullYear(d.getFullYear() + k);
      ref = d; carregar();
    }
    async function carregar() {
      const j = janela();
      limpar(cab, h("div.segmentado.peq", [["semana", "Semana"], ["mes", "Mês"], ["ano", "Ano"], ["tudo", "Tudo"]].map(([k, t]) =>
        h("button" + (periodo === k ? ".sel" : ""), { on: { click: () => { periodo = k; ref = new Date(); local.gravar("bosque-periodo", k); carregar(); } } }, t))),
        periodo !== "tudo" ? h("div.linha", h("button.btn.peq.fantasma", { on: { click: () => mover(-1) } }, icone("voltar")), h("b", j.rot), h("button.btn.peq.fantasma", { disabled: j.fim && j.fim > Date.now(), on: { click: () => mover(1) } }, icone("seta"))) : h("b", j.rot));
      let r;
      try { r = await api("bosque", { usuario: S.usuario.id, concurso: S.concurso, ini: j.ini, fim: j.fim ? j.fim - 1 : null }); } catch (e) { return erro(e); }
      const arv = r.arvores.filter((a) => !j.ini || (a.inicio >= j.ini && a.inicio < j.fim));
      const min = arv.reduce((s, a) => s + a.min, 0), secas = arv.filter((a) => a.seca).length;
      limpar(resumoEl, h("b.num", String(arv.length - secas)), ` árvore${arv.length - secas === 1 ? "" : "s"} viva${arv.length - secas === 1 ? "" : "s"}`,
        secas ? ` · ${secas} seca${secas > 1 ? "s" : ""}` : "", ` · ${minTxt(min)} de foco`);
      desenharCena(arv);
      const usadas = new Map();
      for (const a of arv) if (!a.seca) usadas.set(a.especie, (usadas.get(a.especie) || new Set()).add(a.disciplina || "Outra coisa"));
      limpar(legenda, [...usadas].map(([e, ds]) => h("span.bosque-esp", h("span.disc-arvore", { html: arvoreSVG(e, { f: 0.85, semente: 3 }) }), h("b", ESPECIES[e]?.nome || e), h("span.mudo", [...ds].join(", ")))),
        h("span.mudo.peq-txt", "Tamanho: muda (< 10 min) · jovem (< 25) · média (< 50) · grande (< 90) · adulta (90 min ou mais de foco)."));
    }
    function desenharCena(arv) {
      cena.replaceChildren();
      if (!arv.length) { cena.append(h("div.bosque-vazio", h("div", { html: arvoreSVG("ipe-amarelo", { f: 0.05, semente: 1 }) }), h("p.mudo", "Nenhuma árvore neste período. Cada bloco de estudo planta uma."))); return; }
      // fileiras: as mais antigas no fundo (menores), as mais novas na frente. O tamanho de cada
      // árvore e o espaço entre as fileiras se ajustam à quantidade, para o bosque caber inteiro.
      const n = arv.length, W = cena.clientWidth || 900;
      const porFila = Math.max(6, Math.min(30, Math.ceil(Math.sqrt(n * 3.2)))), filas = Math.ceil(n / porFila);
      const base = Math.max(34, Math.min(130, (W / porFila) * 1.3));
      const passoY = Math.max(20, Math.min(64, base * 0.5));
      const topo = 14 + base * 1.12;
      cena.style.height = Math.round(topo + (filas - 1) * passoY + 34) + "px";
      arv.forEach((a, k) => {
        const fila = Math.floor(k / porFila), col = k % porFila;
        const prof = filas === 1 ? 1 : 0.7 + (0.3 * fila) / (filas - 1);
        const jit = ((a.id * 9301 + 49297) % 233280) / 233280, jit2 = ((a.id * 4253 + 1931) % 1000) / 1000;
        const x = ((col + 0.5 + (jit - 0.5) * 0.55 + (fila % 2 ? 0.25 : 0)) / (porFila + 0.25)) * 100;
        const y = topo + fila * passoY + (jit2 - 0.5) * passoY * 0.35;
        const tam = base * (0.62 + 0.38 * fDoTamanho(a.tamanho)) * prof;
        const d = new Date(a.inicio);
        const dica = `${ESPECIES[a.especie]?.nome || "Árvore"}${a.seca ? " seca" : ""} · ${a.disciplina || "outra coisa"} · ${minTxt(a.min)} de foco · ${d.toLocaleDateString("pt-BR", { weekday: "short", day: "numeric", month: "short" })} ${hora(a.inicio)}${a.intencao ? ` · “${a.intencao}”` : ""}`;
        cena.append(h("div.bosque-arvore", { style: { left: `calc(${x}% - ${tam / 2}px)`, top: `${y}px`, width: tam + "px", zIndex: 10 + fila }, "data-dica": dica,
          html: arvoreSVG(a.especie, { f: a.seca ? 0.7 : fDoTamanho(a.tamanho), seca: a.seca, semente: a.id }) }));
      });
    }
    limpar(palco, h("div.bosque-caixa", cab, resumoEl, cena, legenda,
      h("p.foco-desc", "Cada bloco de estudo planta uma árvore brasileira: a espécie é a da disciplina (na ordem do edital), o tamanho vem dos minutos de foco. Quem desiste no meio planta uma árvore seca. O bosque não é placar: é o seu estudo visto de longe.")));
    carregar();
    return { parar() {} };
  }

  // ---------------------------------------------------------- respiração
  function respiracao() {
    let chave = local.ler("resp-padrao", "coerente");
    if (!PADROES[chave]) chave = "coerente";
    let F = fasesDe(chave), L = F.at(-1).fimMs;
    let t = 0, rodando = false, comecou = false, fim = false, ultimo = 0, raf = 0, registrado = false;
    let iAnt = -1, cicloAnt = -1, numAnt = null;
    let minutos = local.ler("resp-min", 5);

    const R = 182, C = 2 * Math.PI * R, FOLGA = 6;
    const anel = h("div.resp-anel");
    const bolha = h("div.resp-bolha"), brilho = h("div.resp-brilho");
    const num = h("div.resp-num.num"), pontos = h("div.resp-pontos"), fase = h("div.resp-fase"), dica = h("div.resp-dica");
    const centro = h("div.resp-centro", num, pontos, fase, dica);
    const cena = h("div.resp-cena", brilho, bolha, anel, centro);
    const info = h("div.resp-info.num");
    const btn = h("button.btn.prim.grande", { on: { click: () => alternar() } });
    const reiniciarBtn = h("button.btn.fantasma", { title: "Recomeçar (R)", on: { click: () => reiniciar() } }, icone("recomecar"), "Recomeçar");
    const padroes = h("div.resp-padroes"), duracoes = h("div.linha.resp-duracoes"), desc = h("p.foco-desc"), sua = h("div.resp-sua"), ciencia = h("div");

    function montarAnel() {
      let s = `<svg viewBox="0 0 400 400">`;
      for (const f of F) {
        const ini = (f.iniMs / L) * C, len = Math.max(1, (f.s * 1000 / L) * C - FOLGA);
        s += `<circle class="trilho" cx="200" cy="200" r="${R}" stroke="${f.cor}" stroke-dasharray="${len} ${C}" stroke-dashoffset="${-ini}"/>`;
        s += `<circle class="cheio" cx="200" cy="200" r="${R}" stroke="${f.cor}" stroke-dasharray="0 ${C}" stroke-dashoffset="${-ini}" data-len="${len}"/>`;
      }
      const n = L / 1000;
      for (let k = 0; k < n; k++) {
        const a = (k / n) * 2 * Math.PI, r1 = R + 13, r2 = R + (F.some((f) => f.iniSeg === k) ? 21 : 17);
        s += `<line class="risco" x1="${200 + r1 * Math.cos(a)}" y1="${200 + r1 * Math.sin(a)}" x2="${200 + r2 * Math.cos(a)}" y2="${200 + r2 * Math.sin(a)}"/>`;
      }
      s += `<circle class="cabeca" cx="${200 + R}" cy="200" r="7"/></svg>`;
      anel.innerHTML = s;
    }

    const alvoCiclos = () => (minutos ? Math.max(1, Math.round((minutos * 60000) / L)) : 0);
    function onde(tt) {
      const ciclo = Math.floor(tt / L), pos = tt - ciclo * L;
      let i = 0;
      while (i < F.length - 1 && pos >= F[i].fimMs) i++;
      const f = F[i], dentro = pos - f.iniMs;
      return { ciclo, pos, i, f, p: Math.min(1, dentro / (f.s * 1000)), seg: Math.min(f.s - 1, Math.floor(dentro / 1000)) };
    }
    const suave = (p) => (1 - Math.cos(Math.PI * p)) / 2;

    function somDaFase(f) {
      const d = Math.min(1.6, f.s * 0.8);
      if (f.tipo === "inspira") tom(294, 440, d, 0.09);
      else if (f.tipo === "mais") tom(440, 523, 0.5, 0.07);
      else if (f.tipo === "solta") tom(440, 262, d, 0.09);
      else tom(392, 392, 0.3, 0.05);
    }
    function mostrarNumero(txt, eNum = true) {
      if (txt === numAnt) return;
      numAnt = txt;
      num.textContent = txt;
      num.classList.toggle("simbolo", !eNum);
      num.classList.remove("bate"); void num.offsetWidth; num.classList.add("bate");
    }

    function desenhar() {
      if (!comecou) {
        cena.style.setProperty("--cor", F[0].cor);
        bolha.style.transform = brilho.style.transform = "scale(.5)";
        brilho.style.opacity = ".25";
        mostrarNumero(""); pontos.replaceChildren();
        fase.textContent = "Pronto?";
        dica.textContent = "Espaço ou o botão para começar";
        anel.querySelectorAll(".cheio").forEach((c) => c.setAttribute("stroke-dasharray", `0 ${C}`));
        anel.querySelector(".cabeca").setAttribute("transform", "rotate(0 200 200)");
        const rpm = 60000 / L;
        info.textContent = `${Number.isInteger(rpm) ? rpm : rpm.toFixed(1).replace(".", ",")} respirações por minuto · ${rotuloRitmo(F)}${minutos ? ` · ${alvoCiclos()} ciclos em ~${minutos} min` : " · sem limite"}`;
        return;
      }
      const alvo = alvoCiclos();
      if (!fim && alvo && t >= alvo * L) return terminar();
      if (fim) {
        bolha.style.transform = brilho.style.transform = "scale(.5)";
        brilho.style.opacity = ".25";
        anel.querySelectorAll(".cheio").forEach((c) => c.setAttribute("stroke-dasharray", `${c.dataset.len} ${C}`));
        anel.querySelector(".cabeca").setAttribute("transform", "rotate(360 200 200)");
        const n = Math.round(t / L);
        info.textContent = `Pronto: ${n} ciclo${n === 1 ? "" : "s"} em ${duracao(t)}`;
        return;
      }
      const e = onde(t), f = e.f;
      if (e.i !== iAnt || e.ciclo !== cicloAnt) {
        if (rodando && !fim) somDaFase(f);
        iAnt = e.i; cicloAnt = e.ciclo;
        cena.style.setProperty("--cor", f.cor);
        fase.textContent = f.rotulo;
        dica.textContent = PADROES[chave].dicas[f.tipo] || "";
        pontos.replaceChildren(...(f.conta === "pontos" ? Array.from({ length: f.s }, () => h("i")) : []));
        if (f.conta === "pontos") mostrarNumero("", false);
      }
      if (f.conta === "sobe") mostrarNumero(String(e.seg + 1));
      else if (f.conta === "desce") mostrarNumero(String(f.s - e.seg));
      else if (f.conta === "mais") mostrarNumero("+", false);
      else pontos.querySelectorAll("i").forEach((p, k) => p.classList.toggle("aceso", k <= e.seg));

      const v = f.vIni + (f.vol - f.vIni) * suave(e.p);
      const esc = (0.5 + 0.5 * v).toFixed(4);
      bolha.style.transform = brilho.style.transform = `scale(${esc})`;
      brilho.style.opacity = (0.25 + 0.55 * v).toFixed(3);
      anel.querySelectorAll(".cheio").forEach((c, j) => {
        const len = +c.dataset.len, cheio = j < e.i ? len : j > e.i ? 0 : Math.min(len, ((e.p * F[j].s * 1000) / L) * C);
        c.setAttribute("stroke-dasharray", `${cheio} ${C}`);
      });
      anel.querySelector(".cabeca").setAttribute("transform", `rotate(${((e.pos / L) * 360).toFixed(2)} 200 200)`);
      info.textContent = `Ciclo ${e.ciclo + 1}${alvo ? ` de ${alvo}` : ""} · ${duracao(t)}${alvo ? ` de ${duracao(alvo * L)}` : ""}`;
    }

    function quadro() {
      raf = 0;
      if (!vivo(cena)) return;
      if (rodando) { const agora = performance.now(); t += agora - ultimo; ultimo = agora; }
      desenhar();
      if (rodando) raf = requestAnimationFrame(quadro);
    }
    function pintarBotao() {
      limpar(btn, fim ? [icone("recomecar"), "De novo"] : rodando ? [icone("pausa"), "Pausar"] : comecou ? [icone("jogar"), "Continuar"] : [icone("jogar"), "Começar"],
        h("span.tecla", "Espaço"));
      reiniciarBtn.style.visibility = comecou ? "visible" : "hidden";
    }
    function alternar() {
      if (fim) { reiniciar(); return alternar(); }
      rodando = !rodando; comecou = true;
      if (rodando) { ultimo = performance.now(); if (t === 0) iAnt = -1; if (!raf) raf = requestAnimationFrame(quadro); }
      if (!relogio.R.bloco) document.title = rodando ? "Respirando · Summa" : tituloOriginal;
      pintarBotao(); desenhar();
    }
    function guardar() {
      if (!registrado && t > 15000) { registrado = true; registrar("respiracao", t, { padrao: chave, ciclos: Math.round(t / L), ritmo: rotuloRitmo(F) }); }
    }
    function terminar() {
      fim = true; rodando = false; t = alvoCiclos() * L;
      sino(523, 3); guardar();
      cena.style.setProperty("--cor", F[0].cor);
      fase.textContent = "Pronto"; dica.textContent = "Repare como o corpo está agora.";
      mostrarNumero("✓", false); pontos.replaceChildren();
      if (!relogio.R.bloco) document.title = tituloOriginal;
      pintarBotao(); desenhar();
    }
    function reiniciar() {
      guardar();
      rodando = false; comecou = false; fim = false; t = 0; registrado = false; iAnt = cicloAnt = -1; numAnt = null;
      if (!relogio.R.bloco) document.title = tituloOriginal;
      pintarBotao(); desenhar();
    }
    function escolher(k) {
      reiniciar();
      chave = k; local.gravar("resp-padrao", k);
      F = fasesDe(k); L = F.at(-1).fimMs;
      montarAnel(); montar(); desenhar();
    }
    function montar() {
      limpar(padroes, Object.entries(PADROES).map(([k, p]) =>
        h("button.resp-padrao" + (k === chave ? ".sel" : ""), { on: { click: () => escolher(k) } }, h("b", p.nome), h("span.num", rotuloRitmo(fasesDe(k))))));
      limpar(duracoes, h("span.rotulo", "Duração"), [1, 3, 5, 10, 0].map((m) =>
        h("span.chip.clicavel.num" + (m === minutos ? ".sel" : ""), { on: { click: () => { minutos = m; local.gravar("resp-min", m); montar(); desenhar(); } } }, m ? `${m} min` : "livre")));
      desc.textContent = PADROES[chave].desc;
      limpar(ciencia, blocoCiencia(chave));
      if (chave === "sua") {
        const s = { ...SUA_PADRAO, ...local.ler("resp-sua", {}) };
        const campo = (k, rot, min) => h("div.passo", h("span.rotulo", rot),
          h("button.btn.peq", { on: { click: () => mudar(k, -1, min) } }, "−"), h("b.num", String(s[k])), h("button.btn.peq", { on: { click: () => mudar(k, 1, min) } }, "+"));
        const mudar = (k, d, min) => { s[k] = Math.max(min, Math.min(12, s[k] + d)); local.gravar("resp-sua", s); escolher("sua"); };
        limpar(sua, campo("inspira", "Inspire", 1), campo("segura", "Segure", 0), campo("solta", "Solte", 1), campo("vazio", "Vazio", 0));
        sua.hidden = false;
      } else sua.hidden = true;
    }

    montarAnel(); montar(); pintarBotao(); desenhar();
    limpar(palco, h("div.resp", padroes, cena, info, h("div.linha.resp-botoes", reiniciarBtn, btn, botaoSom()), sua, duracoes, desc, ciencia,
      h("p.foco-desc.calma-nota", "A respiração não tem placar nem sequência: ela entra nas suas estatísticas só para responder uma pergunta, se respirar antes de estudar muda o seu acerto.")));
    return {
      parar() { guardar(); rodando = false; cancelAnimationFrame(raf); raf = 0; if (!relogio.R.bloco) document.title = tituloOriginal; },
      alternar, reiniciar,
    };
  }

  // ---------------------------------------------------------- meditação
  function meditacao() {
    let min = local.ler("med-min", 10), restante = min * 60000, total = restante, rodando = false, ultimo = 0, comecou = false;
    const R = 160, C = 2 * Math.PI * R;
    const a = h("div.anel.pomo");
    a.innerHTML = `<svg viewBox="0 0 360 360"><circle cx="180" cy="180" r="${R}" fill="none" stroke="#1D2127" stroke-width="12"/><circle class="arco" cx="180" cy="180" r="${R}" fill="none" stroke="#7B95FF" stroke-width="12" stroke-linecap="round" stroke-dasharray="${C}"/></svg>`;
    const tempo = h("div.tempo.num");
    a.append(h("div.centro", h("div", h("div.rotulo", "Atenção na respiração"), tempo)));
    const btn = h("button.btn.prim.grande", { on: { click: () => alternar() } });
    const reiniciarBtn = h("button.btn.fantasma", { title: "Recomeçar (R)", on: { click: () => reiniciar() } }, icone("recomecar"), "Recomeçar");
    const duracoes = h("div.linha.resp-duracoes");
    function pintar() {
      limpar(btn, rodando ? [icone("pausa"), "Pausar"] : comecou ? [icone("jogar"), "Continuar"] : [icone("jogar"), "Começar"], h("span.tecla", "Espaço"));
      limpar(duracoes, h("span.rotulo", "Duração"), [5, 10, 15, 20].map((m) =>
        h("span.chip.clicavel.num" + (m === min ? ".sel" : ""), { on: { click: () => { min = m; local.gravar("med-min", m); reiniciar(); } } }, m + " min")));
    }
    function desenhar() {
      a.querySelector(".arco").setAttribute("stroke-dashoffset", (C * (1 - restante / total)).toFixed(2));
      tempo.textContent = duracao(restante);
      if (!relogio.R.bloco) document.title = rodando ? `${duracao(restante)} · Meditação` : tituloOriginal;
    }
    function alternar() { rodando = !rodando; comecou = true; ultimo = Date.now(); if (rodando && restante === total) sino(440, 3); pintar(); desenhar(); }
    function reiniciar() {
      // meditação interrompida depois de 1 min também conta (a parte que houve)
      if (comecou && total - restante > 60000) registrar("meditacao", total - restante, { alvo_min: min, completa: false });
      rodando = false; comecou = false; restante = total = min * 60000; pintar(); desenhar();
    }
    pintar(); desenhar();
    limpar(palco, h("div.resp", a, h("div.linha.resp-botoes", reiniciarBtn, btn, botaoSom()), duracoes,
      h("p.foco-desc", "Sente-se, olhos fechados, atenção no ar entrando e saindo. A mente vai fugir: perceba e volte, sem julgamento. Voltar é o exercício. Um sino abre e outro fecha."),
      blocoCiencia("meditacao")));
    const id = setInterval(() => {
      if (!vivo(a)) return clearInterval(id);
      if (!rodando) return;
      const agora = Date.now(); restante -= agora - ultimo; ultimo = agora;
      if (restante <= 0) { restante = 0; rodando = false; sino(440, 4); registrar("meditacao", total, { alvo_min: min, completa: true }); toast("Meditação concluída."); comecou = false; restante = total; pintar(); }
      desenhar();
    }, 250);
    return { parar() { clearInterval(id); if (!relogio.R.bloco) document.title = tituloOriginal; }, alternar, reiniciar };
  }

  S.aoSair = () => { ctl.parar(); document.removeEventListener("keydown", tecla); if (!relogio.R.bloco && !relogio.R.intervalo) document.title = tituloOriginal; };
  const pedida = params?.aba || local.ler("foco-aba", "pomodoro");
  trocar(opcoes.some(([v]) => v === pedida) ? pedida : "pomodoro");
  atualizarHoje();
}
