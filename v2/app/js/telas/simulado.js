// Simulado: condição de prova. Cronômetro, ordem livre, gabarito SÓ depois de entregar.
// As marcações ficam num rascunho local; na entrega viram eventos de uma vez. Em branco antes do
// ponto alcançado = não sabia (entra na medida); depois dele = não alcançada (fica de fora).

import { h, limpar, icone, num, pct, duracao, data, toast, erro, modal, confirmar, copiar, podeCompartilhar, compartilhar, alternativasDe, nomeResposta } from "../ui/base.js";
import { texto, linha, soGabarito } from "../ui/texto.js";
import { ZONAS, zonaDe, chipZona, pista, fraseDistancia, recordes } from "../ui/disputa.js";
import { loja, exame, criarSimulado, registrarLote } from "../loja.js";
import { corpo as carregarCorpo, textoBase, preCarregar } from "../dados/conteudo.js";
import { simuladoAberto, exameDe } from "../motor/replay.js";
import { meta } from "../motor/regras.js";
import { promptEstudo } from "../dados/prompts.js";
import { pAssunto } from "../motor/medida.js";
import { assuntoDoItem } from "../motor/tutor.js";
import { ir } from "../app.js";

export default function telaSimulado(raiz, params, partes) {
  const id = partes[1] || null;
  const ex = exame();
  if (!ex) { ir("#/inicio"); return; }
  if (!id) return escolha(raiz, ex);
  const sim = loja.s.sims.get(id);
  if (!sim) { ir("#/simulado"); return; }
  if (sim.entrega) return resultado(raiz, ex, sim);
  return prova(raiz, ex, sim);
}

// ================================================================ escolha

function escolha(raiz, ex) {
  const aberto = simuladoAberto(loja.s);
  if (aberto) { ir(`#/simulado/${aberto.def.sim}`); return; }
  const c = loja.conteudo;
  const provas = [...c.provas.values()].filter((p) => p.concurso === ex.id).sort((a, b) => (a.titulo < b.titulo ? 1 : -1));
  const nMini = ex.disc.reduce((a, D) => a + Math.max(D.n ? 1 : 0, Math.round(D.n * 0.25)), 0);
  const durMini = ex.duracao ? Math.round(ex.duracao * (nMini / ex.total)) : null;
  const feitos = [...loja.s.sims.values()].filter((x) => x.entrega).sort((a, b) => b.entrega.t - a.entrega.t);
  const vistas = (p) => p.itens.filter((q) => loja.s.visto.has(q)).length;
  const rec = recordes(loja.s, ex.id);
  const zonaDoSim = (x) => {
    const n = x.entrega.nota;
    if (!x.entrega.completa || !n) return null;
    const exS = exameDe(c, x.def.concurso) || ex;
    const m = meta(exS, exS.max);
    return n.motivos.length ? "elim" : zonaDe(n.pontos, { corte: m.aprovacao, imediatas: m.imediatas, primeiro: m.primeiro });
  };

  const comecar = async (modo, provaId) => {
    try {
      const ev = await criarSimulado(modo, provaId);
      ir(`#/simulado/${ev.sim}`);
    } catch (e) { erro(e); }
  };

  limpar(raiz, h("div.pagina",
    h("div.cabeca", h("div", h("h1", "Simulado"), h("div.sub", "Cronometrado, gabarito só no fim. É o teste do que o treino mediu."))),
    h("div.opcoes-simulado",
      h("button.cartao.opcao", { on: { click: () => comecar("mini") } },
        h("div.rotulo-topo", "Rotina"), h("h2", icone("relogio"), "Mini simulado"), h("p.texto-2", `${nMini} questões pelo edital${durMini ? ` · ${durMini} min` : ""}`),
        h("p.mudo.pequeno", "Um quarto da prova, na proporção das disciplinas. Bom para a rotina."),
        rec.mini ? h("span.etiqueta", icone("trofeu"), `seu melhor: ${pct(rec.mini.v)}`) : null),
      h("button.cartao.opcao", { on: { click: () => comecar("edital") } },
        h("div.rotulo-topo", "Veredito"), h("h2", icone("prova"), "Prova completa"), h("p.texto-2", `${ex.total} questões${ex.duracao ? ` · ${Math.round(ex.duracao / 60 * 10) / 10} h` : ""}`.replace(".", ",")),
        h("p.mudo.pequeno", "Montada pelo edital com questões inéditas para você. Só a completa recebe veredito: em que zona da disputa a sua nota cairia."),
        rec.completo ? h("span.etiqueta.ouro", icone("trofeu"), `sua melhor nota: ${num(rec.completo.v, 1)} de ${num(rec.completo.max)}`) : null)),
    provas.length ? h("div.cartao", h("h2", icone("livro"), "Provas anteriores"),
      h("p.mudo.pequeno", "A prova real como caiu. Questões que você já viu entram de novo (contam menos na medida)."),
      h("div.lista-provas", provas.map((p) => {
        const v = vistas(p);
        return h("button.botao", { style: { justifyContent: "space-between" }, on: { click: () => comecar("prova", p.id) } },
          h("span", p.titulo), h("span.mudo.pequeno", `${p.itens.length} questões${v ? ` · ${v} já ${v === 1 ? "vista" : "vistas"}` : ""}`));
      }))) : null,
    feitos.length ? h("div.cartao", h("h2", "Feitos"),
      h("div.rolagem-x", h("table.tabela-dados", h("tr", h("th", "Data"), h("th", "Simulado"), h("th", "Zona"), h("th.n", "Nota"), h("th.n", "%")),
        feitos.map((x) => h("tr.clicavel", { on: { click: () => ir(`#/simulado/${x.def.sim}`) } },
          h("td", data(x.entrega.t)), h("td", x.def.titulo || x.def.modo),
          h("td", zonaDoSim(x) ? chipZona(zonaDoSim(x)) : h("span.mudo.pequeno", "parcial")),
          h("td.n", x.entrega.nota ? `${num(x.entrega.nota.pontos, 1)}/${num(x.entrega.nota.max)}` : "–"),
          h("td.n", x.entrega.nota?.max ? pct(x.entrega.nota.pontos / x.entrega.nota.max) : "–")))))) : null));
}

// ================================================================ prova

function prova(raiz, ex, sim) {
  const def = sim.def;
  const itens = def.itens;
  const chave = `sim:${def.sim}`;
  let rasc = { resp: {}, ms: {}, atual: 0, alcancado: 0 };
  let corpo = null, tb = null, desde = performance.now(), timer = null, fim = false;
  const durMs = def.duracao_min ? def.duracao_min * 60000 : null;

  const salvar = () => loja.db.escrever(chave, rasc).catch(() => {});
  const acumular = () => {
    const q = itens[rasc.atual].q;
    rasc.ms[q] = (rasc.ms[q] || 0) + (performance.now() - desde);
    desde = performance.now();
  };

  async function abrir(k) {
    if (k < 0 || k >= itens.length) return;
    acumular();
    rasc.atual = k;
    rasc.alcancado = Math.max(rasc.alcancado, k);
    salvar();
    const q = loja.conteudo.catalogo[loja.conteudo.porId.get(itens[k].q)];
    try {
      [corpo, tb] = await Promise.all([carregarCorpo(loja.conteudo, q.id), q.t ? textoBase(loja.conteudo, q.t) : null]);
    } catch (e) { erro(e); corpo = null; }
    desde = performance.now();
    desenhar();
    preCarregar(loja.conteudo, itens.slice(k + 1, k + 4).map((x) => x.q));
  }

  function relogioTxt() {
    const passou = Date.now() - def.t;
    if (!durMs) return { txt: duracao(passou), cls: "" };
    const resta = durMs - passou;
    return { txt: resta >= 0 ? duracao(resta) : "+" + duracao(-resta), cls: resta < 0 ? ".estourado" : resta < durMs * 0.1 ? ".apertado" : "" };
  }

  function desenhar() {
    const k = rasc.atual;
    const q = loja.conteudo.catalogo[loja.conteudo.porId.get(itens[k].q)];
    const r = rasc.resp[q.id] || null;
    const rel = relogioTxt();
    const feitas = Object.values(rasc.resp).filter((x) => x.marcada != null).length;
    const alts = corpo ? alternativasDe(q, corpo) : [];
    const D = ex.disc.find((d) => d.id === itens[k].d);

    const marcar = (l) => {
      rasc.resp[q.id] = { marcada: l, certeza: r?.certeza || "sei" };
      salvar();
      desenhar();
    };
    const certeza = (c) => { if (!rasc.resp[q.id]) return; rasc.resp[q.id].certeza = c; salvar(); desenhar(); };

    limpar(raiz, h("div.modo",
      h("div.barra-modo",
        h("button.botao.fantasma.pequeno", { "aria-label": "Sair (o simulado continua aberto)", title: "Sair (continua aberto)", on: { click: () => ir("#/hoje") } }, icone("voltar")),
        h("div.cresce", h("div.titulo", def.titulo || "Simulado"), h("div.mudo.minimo", `${feitas} de ${itens.length} marcadas`)),
        h("span.relogio" + rel.cls, { id: "relogio" }, rel.txt),
        h("button.botao.primario.pequeno", { on: { click: entregar } }, "Entregar")),
      h("div.questao",
        h("div.origem", h("span.etiqueta", `Questão ${k + 1} de ${itens.length}`), D ? h("span.etiqueta", D.nome) : null),
        !corpo ? h("div.vazio", "Questão indisponível sem internet.") : [
          tb?.conteudo ? h("details.texto-base", { open: true }, h("summary", tb.titulo ? `Texto: ${tb.titulo}` : "Texto"), texto(tb.conteudo)) : null,
          corpo.tb?.conteudo ? h("details.texto-base", { open: true }, h("summary", "Texto"), texto(corpo.tb.conteudo)) : null,
          h("div.enunciado", texto(corpo.e)),
          h("div.alternativas" + (q.tp === "ce" ? ".ce" : ""), alts.map(([l, t]) =>
            h("button.alt" + (r?.marcada === l ? ".sel" : "") + (q.tp === "ce" ? ".ce" : ""), { on: { click: () => marcar(l) } },
              q.tp === "ce" ? null : h("span.letra", l), h("span.corpo", q.tp === "ce" ? t : linha(t))))),
          h("div.linha", { style: { marginTop: "12px" } },
            h("span.mudo.pequeno", "Certeza:"),
            h("div.certeza-mini", [["sei", "Sei"], ["acho", "Acho"], ["chutei", "Chutei"]].map(([c, n], i) =>
              h("button" + ((r?.certeza || "sei") === c && r?.marcada != null ? ".sel" : ""), { disabled: r?.marcada == null, title: `${n} (${i + 1})`, on: { click: () => certeza(c) } }, n))),
            r?.marcada != null ? h("button.botao.fantasma.pequeno", { on: { click: () => { delete rasc.resp[q.id]; salvar(); desenhar(); } } }, "Limpar") : null),
        ],
        h("hr.sep"),
        h("div.grade-questoes", itens.map((it, i) =>
          h("button" + (rasc.resp[it.q]?.marcada != null ? ".feita" : "") + (i === k ? ".atual" : ""), { on: { click: () => abrir(i) } }, String(i + 1))))),
      h("div.rodape-questao", h("div.dentro",
        h("button.botao", { disabled: k === 0, on: { click: () => abrir(k - 1) } }, icone("voltar"), "Anterior"),
        h("span.cresce"),
        h("span.mudo.pequeno.so-teclado", "←/→ navegam · letras marcam"),
        h("button.botao", { disabled: k === itens.length - 1, on: { click: () => abrir(k + 1) } }, "Próxima", icone("seta"))))));
  }

  async function entregar() {
    acumular();
    const marcadas = itens.filter((it) => rasc.resp[it.q]?.marcada != null).length;
    const brancas = itens.slice(0, rasc.alcancado + 1).filter((it) => rasc.resp[it.q]?.marcada == null).length;
    const fora = itens.length - 1 - rasc.alcancado;
    const ok = await confirmar("Entregar o simulado?",
      `${marcadas} marcadas · ${brancas} em branco (contam como “não sabia”)${fora > 0 ? ` · ${fora} não alcançadas (valem zero na nota, como na prova, mas ficam fora da medida)` : ""}. Depois de entregar, o gabarito aparece e as respostas não mudam mais.`,
      "Entregar");
    if (!ok) return;
    try {
      fim = true;
      clearInterval(timer);
      const lote = [];
      itens.forEach((it) => {
        const r = rasc.resp[it.q];
        if (r?.marcada == null) return;
        lote.push({ tipo: "resposta", q: it.q, marcada: r.marcada, certeza: r.certeza || "sei", ms: Math.round(rasc.ms[it.q] || 0), sim: def.sim });
      });
      lote.push({ tipo: "entrega", sim: def.sim, alcancado: rasc.alcancado });
      await registrarLote(lote);
      await loja.db.escrever(chave, null);
      ir(`#/simulado/${def.sim}`);
    } catch (e) { fim = false; erro(e); }
  }

  const tecla = (e) => {
    if (fim || e.ctrlKey || e.metaKey || e.altKey || document.querySelector(".modal") || e.target.closest("input, textarea, select")) return;
    const k = rasc.atual;
    const q = loja.conteudo.catalogo[loja.conteudo.porId.get(itens[k].q)];
    const up = e.key.toUpperCase();
    if (e.key === "ArrowRight") { e.preventDefault(); abrir(k + 1); return; }
    if (e.key === "ArrowLeft") { e.preventDefault(); abrir(k - 1); return; }
    if (["1", "2", "3"].includes(e.key) && rasc.resp[q.id]) { rasc.resp[q.id].certeza = ["sei", "acho", "chutei"][Number(e.key) - 1]; salvar(); desenhar(); return; }
    if (e.key === "0") { delete rasc.resp[q.id]; salvar(); desenhar(); return; }
    if (corpo && alternativasDe(q, corpo).some(([l]) => l === up)) {
      e.preventDefault();
      rasc.resp[q.id] = { marcada: up, certeza: rasc.resp[q.id]?.certeza || "sei" };
      salvar();
      desenhar();
    }
  };
  document.addEventListener("keydown", tecla);
  timer = setInterval(() => {
    const el = document.getElementById("relogio");
    if (!el) return;
    const r = relogioTxt();
    el.textContent = r.txt;
    el.className = "relogio" + r.cls.replace(".", " ");
  }, 1000);

  (async () => {
    const salvo = await loja.db.ler(chave, null);
    if (salvo && salvo.resp) rasc = { resp: {}, ms: {}, atual: 0, alcancado: 0, ...salvo };
    desde = performance.now();
    await abrir(rasc.atual);
  })();

  return {
    sair() {
      if (!fim) { acumular(); salvar(); }
      clearInterval(timer);
      document.removeEventListener("keydown", tecla);
    },
  };
}

// ================================================================ resultado

function resultado(raiz, ex, sim) {
  const ent = sim.entrega;
  const nota = ent.nota;
  const def = sim.def;
  const c = loja.conteudo;
  const exS = exameDe(c, def.concurso) || ex; // o simulado guarda o concurso em que nasceu
  const tot = { a: 0, e: 0, b: 0, n: 0 };
  for (const x of Object.values(nota?.porDisc || {})) { tot.a += x.acertos; tot.e += x.erros; tot.b += x.brancos; tot.n += x.n; }
  tot.b = Math.max(0, tot.b - (ent.naoAlcancadas || 0)); // não alcançada não é "em branco": é contada à parte
  const m = meta(exS, exS.max);
  const pend = [...sim.resp.values()].filter((r) => r.causa).length;

  let veredito;
  if (!nota) veredito = null;
  else if (!ent.completa) {
    veredito = h("div.aviso-honesto", icone("info"), h("div", `Simulado parcial (${tot.n} de ${exS.total} questões da prova): sem veredito de aprovação. Vale o aproveitamento: ${pct(nota.pontos / Math.max(1, nota.max))}.`));
  } else if (nota.motivos.length) {
    veredito = h("div.veredito.errado", icone("info"), h("div", "Eliminado nesta prova", h("small", nota.motivos.join(" · "))));
  } else {
    const p = nota.pontos;
    const nivel = p >= m.primeiro ? ["certo", "Nota de 1º lugar (estimada)"] : p >= m.imediatas ? ["certo", "Dentro das vagas imediatas (estimado)"] : p >= m.aprovacao ? ["certo", "Acima da nota de corte (estimada)"] : ["branco", "Habilitado, mas abaixo da nota de corte estimada"];
    veredito = h("div.veredito." + nivel[0], icone("alvo"), h("div", nivel[1],
      h("small", `corte ≈ ${num(m.aprovacao, 1)} · imediatas ≈ ${num(m.imediatas, 1)} · 1º ≈ ${num(m.primeiro, 1)} (estimativas da spec, com margem)`)));
  }

  const linhas = exS.disc.filter((D) => nota?.porDisc?.[D.id]).map((D) => {
    const x = nota.porDisc[D.id];
    return h("tr", h("td", D.nome), h("td.n", `${x.acertos}/${x.n}`), h("td.n", `${num(x.pontos * D.peso, 1)}/${num(x.max * D.peso, 1)}`),
      h("td.n" + (x.pontos <= 0 && x.n ? ".errado" : ""), pct(x.max ? x.pontos / x.max : 0)));
  });

  const grade = h("div.grade-questoes", def.itens.map((it, i) => {
    const r = sim.resp.get(it.q);
    const cls = !r ? "" : r.branco ? ".branco" : r.y ? ".certo" : ".errado";
    return h("button" + cls, { title: !r ? "não alcançada" : r.branco ? "em branco" : r.y ? "certa" : "errada", on: { click: () => revisar(i) } }, String(i + 1));
  }));

  async function revisar(i) {
    const it = def.itens[i];
    const q = c.catalogo[c.porId.get(it.q)];
    const r = sim.resp.get(it.q);
    try {
      const [corpo, tb] = await Promise.all([carregarCorpo(c, q.id), q.t ? textoBase(c, q.t) : null]);
      if (!corpo) throw new Error("Questão indisponível sem internet.");
      const alts = alternativasDe(q, corpo);
      const A = assuntoDoItem(exS, q);
      const caso = !r || r.branco || !r.y || r.certeza === "chutei" ? "errou" : r.certeza === "acho" ? "duvida" : "certeza";
      const pedido = () => promptEstudo({ q, corpo, tb: tb || corpo.tb, caso, r: r ? { marcada: r.marcada, certeza: r.certeza, ms: r.ms } : null,
        nivel: A ? pAssunto(loja.s.est, exS, A, Date.now()) : null, passoMin: exS.passo, assunto: A?.nome });
      let mm;
      mm = modal([
        h("div.linha.entre", h("h2", `Questão ${i + 1}`), h("button.botao.fantasma.pequeno", { "aria-label": "Fechar", on: { click: () => mm.fechar() } }, icone("fechar"))),
        tb?.conteudo ? h("details.texto-base", h("summary", "Texto"), texto(tb.conteudo)) : null,
        h("div.enunciado", texto(corpo.e)),
        h("div.alternativas" + (q.tp === "ce" ? ".ce" : ""), alts.map(([l, t]) =>
          h("button.alt" + (l === q.g ? ".correta" : l === r?.marcada ? ".marcada-errada" : "") + (q.tp === "ce" ? ".ce" : ""), { disabled: true },
            q.tp === "ce" ? null : h("span.letra", l), h("span.corpo", q.tp === "ce" ? t : linha(t))))),
        h("p.mudo.pequeno", { style: { marginTop: "10px" } }, !r ? "Não alcançada." : r.branco ? "Em branco." : `Você marcou ${nomeResposta(q, r.marcada)} ${({ sei: "com certeza", acho: "na dúvida", chutei: "no chute" })[r.certeza] || ""} · ${duracao(r.ms)}`),
        h("div.comentario", h("h3", "Comentário"), corpo.cm && !soGabarito(corpo.cm) ? texto(corpo.cm) : h("p.mudo", "Sem explicação no banco (só o gabarito). Use “Estudar com IA”, logo abaixo, para o passo a passo.")),
        h("div.acoes", h("button.botao", { on: { click: async () => { const t = pedido(); podeCompartilhar() ? await compartilhar(t) : await copiar(t); } } }, icone("ia"), "Estudar com IA")),
      ], { classe: "largo" });
    } catch (e) { erro(e); }
  }

  const degr = { corte: m.aprovacao, imediatas: m.imediatas, primeiro: m.primeiro };
  const comPista = ent.completa && nota && !nota.motivos.length;
  const z = !ent.completa || !nota ? null : nota.motivos.length ? "elim" : zonaDe(nota.pontos, degr);
  const rec = recordes(loja.s, def.concurso);
  const mesmos = [...loja.s.sims.values()].filter((x) => x.entrega?.nota && x.def.concurso === def.concurso && !!x.entrega.completa === !!ent.completa).length;
  const ehRecorde = nota && mesmos >= 2 && (ent.completa ? rec.completo?.sim : rec.mini?.sim) === def.sim;
  limpar(raiz, h("div.pagina",
    h("div.cabeca", h("div", h("div.rotulo-topo", ent.completa ? "Prova completa" : "Simulado parcial"), h("h1", def.titulo || "Simulado"),
      h("div.sub", `Entregue em ${data(ent.t)} · ${duracao(ent.ms)}${def.duracao_min ? ` de ${def.duracao_min} min` : ""}`)),
      h("button.botao", { on: { click: () => ir("#/simulado") } }, "Outro simulado")),
    h("div.cartao.disputa", { style: { "--z": z ? ZONAS[z].tinta : "var(--info)" } },
      h("div.placar",
        h("div.lado",
          h("div.cima", h("div.rotulo-topo", "Nota"), h("div.linha", { style: { gap: "6px" } },
            ehRecorde ? h("span.selo-recorde", icone("trofeu"), "Recorde pessoal") : null, z ? chipZona(z) : null)),
          h("div.numero-grande", h("span.v", num(nota?.pontos ?? 0, 1)), h("span.de", `de ${num(nota?.max ?? 0)}`),
            nota?.max ? h("span.faixa", pct(nota.pontos / nota.max)) : null),
          comPista ? pista(degr, { voce: nota.pontos, max: exS.max, rotulo: "sua nota", zona: z }) : null,
          comPista ? fraseDistancia(nota.pontos, degr, exS.max / Math.max(1, exS.total), { verbo: "Faltaram" }) : null,
          h("div.texto-2.pequeno", { style: { marginTop: "12px" } }, `${tot.a} certas · ${tot.e} erradas · ${tot.b} em branco${ent.naoAlcancadas ? ` · ${ent.naoAlcancadas} não alcançadas` : ""}`)),
        h("div.lado", veredito, pend ? h("p.pequeno.aviso", { style: { marginTop: "10px" } }, `${pend} questões viraram pendência: voltam no treino a partir de amanhã.`) : null))),
    h("div.cartao", h("h2", "Por disciplina"),
      h("div.rolagem-x", h("table.tabela-dados", h("tr", h("th", "Disciplina"), h("th.n", "Certas"), h("th.n", "Pontos"), h("th.n", "Aproveitamento")), linhas)),
      nota?.blocos?.length ? h("p.mudo.pequeno", { style: { marginTop: "10px" } }, nota.blocos.map((b) => `${b.nome}: ${num(b.pontos, 1)} de ${num(b.max, 1)}${ent.completa && !b.ok ? " (abaixo do mínimo)" : ""}`).join(" · ")) : null),
    h("div.cartao", h("h2", "Gabarito"), h("p.mudo.pequeno", "Toque numa questão para ver a correção e estudar com IA."), grade)));
}
