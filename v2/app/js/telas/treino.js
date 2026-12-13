// Treino: uma questão por vez, escolhida pelo tutor. Marca, diz a certeza (Sei/Acho/Chutei),
// vê a correção na hora e o que mudou. Errou? Vira pendência e volta em outro dia até sair com
// certeza. Teclado: A–E (C/E no certo-errado), 1/2/3 certeza, Enter = Sei/próxima, 0 = não sei,
// I = estudar com IA, Z = desfazer.

import { h, limpar, icone, num, pct, duracao, toast, erro, modal, copiar, podeCompartilhar, compartilhar, alternativasDe, nomeResposta, data } from "../ui/base.js";
import { texto, linha, soGabarito } from "../ui/texto.js";
import { loja, exame, ctx, registrar } from "../loja.js";
import { corpo as carregarCorpo, textoBase, nomeDaBanca } from "../dados/conteudo.js";
import { proxima, tamanhoBloco, nomeCausa } from "../motor/tutor.js";
import { pAssunto } from "../motor/medida.js";
import { pontosEsperados } from "../motor/previsao.js";
import { promptEstudo } from "../dados/prompts.js";
import { ir } from "../app.js";

const ORIGEM = { oficial: "Prova real", professor: "Banco de professor", ia: "Gerada por IA" };
const CERTEZAS = [["sei", "Sei", "1"], ["acho", "Acho", "2"], ["chutei", "Chutei", "3"]];

export default function telaTreino(raiz, params) {
  const foco = params.get("foco") || null;
  const ex = exame();
  if (!ex) { ir("#/inicio"); return; }
  const discFoco = foco ? ex.disc.find((d) => d.id === foco) : null;
  const bloco = { alvo: tamanhoBloco(ctx({ foco })), servidas: 0, revisoes: 0, ultimaRevisao: false, vistas: new Set() };
  const feitos = []; // {q, y, branco, pend}
  const ptsInicio = pontosEsperados(loja.s.est, ex, Date.now()).total;
  const tInicio = Date.now();
  let atual = null;
  let acabou = false;

  // ---------------------------------------------------------- relógio (só conta com a tela visível)
  const relogio = {
    ativo: 0, desde: null,
    zerar() { this.ativo = 0; this.desde = document.hidden ? null : performance.now(); },
    ms() { return Math.round(this.ativo + (this.desde != null ? performance.now() - this.desde : 0)); },
  };
  const visibilidade = () => {
    if (document.hidden) { if (relogio.desde != null) { relogio.ativo += performance.now() - relogio.desde; relogio.desde = null; } }
    else if (relogio.desde == null) relogio.desde = performance.now();
  };
  document.addEventListener("visibilitychange", visibilidade);

  // ---------------------------------------------------------- próxima questão
  async function seguir() {
    if (bloco.servidas >= bloco.alvo) return resumo(false);
    const c = ctx({ foco });
    const item = proxima(c, bloco);
    if (!item) return resumo(true);
    limpar(raiz, h("div.modo", barra(), h("div.carregando", h("div.girando"))));
    try {
      const [corpo, tb] = await Promise.all([carregarCorpo(loja.conteudo, item.q.id), item.q.t ? textoBase(loja.conteudo, item.q.t) : null]);
      if (!corpo) throw new Error("Não consegui abrir esta questão (sem internet e ainda não guardada?).");
      atual = { item, corpo, tb, sel: null, fase: "responder", ajuda: false, ev: null };
      relogio.zerar();
      desenhar();
    } catch (e) {
      erro(e);
      limpar(raiz, h("div.modo", barra(), h("div.vazio", h("p", String(e.message || e)), h("button.botao", { on: { click: seguir } }, "Tentar de novo"))));
    }
  }

  // ---------------------------------------------------------- partes da tela
  function barra() {
    const segs = [];
    for (let i = 0; i < bloco.alvo; i++) {
      const f = feitos[i];
      segs.push(h("i" + (f ? (f.branco ? ".branco" : f.y ? ".certo" : ".errado") : i === feitos.length ? ".atual" : "")));
    }
    return h("div.barra-modo",
      h("button.botao.fantasma.pequeno", { title: "Sair (Esc)", "aria-label": "Sair do treino", on: { click: () => ir("#/hoje") } }, icone("voltar")),
      h("div.cresce",
        h("div.titulo", discFoco ? `Foco: ${discFoco.nome}` : "Treino"),
        h("div.trilha-bloco", segs)),
      feitos.length ? h("span.placar-vivo", { title: "certas e erradas neste bloco" },
        h("span.certo", `${feitos.filter((x) => x.y && !x.branco).length}`), h("span.mudo", "·"), h("span.errado", `${feitos.filter((x) => !x.y || x.branco).length}`)) : null,
      h("span.contador", `${Math.min(feitos.length + (atual && atual.fase !== "feedback" ? 1 : 0), bloco.alvo)}/${bloco.alvo}`));
  }

  function etiquetas(q, corpo, item) {
    // sem banca no corpo, vale a do concurso para o qual foi escrita: "estilo Cebraspe" (não é prova dela)
    const banca = corpo.banca || (q.bn ? (q.o === "oficial" ? "" : "estilo ") + nomeDaBanca(loja.conteudo, q.bn) : null);
    const fonte = [banca, corpo.orgao, q.ano].filter(Boolean).join(" · ");
    return h("div.origem",
      item.tipo === "revisao" ? h("span.etiqueta.aviso", icone("bandeira"), "Pendência") : h("span.etiqueta", "Inédita"),
      fonte ? h("span.etiqueta", fonte) : null,
      ORIGEM[q.o] ? h("span.etiqueta" + (q.o === "oficial" ? ".info" : ""), ORIGEM[q.o]) : null,
      atual.ajuda ? h("span.etiqueta.aviso", "com ajuda") : null);
  }

  function desenhar() {
    const { item, corpo, tb, fase } = atual;
    const q = item.q;
    const alts = alternativasDe(q, corpo);
    const corrigida = fase === "feedback";
    const r = atual.resultado;

    const lista = h("div.alternativas" + (q.tp === "ce" ? ".ce" : ""), alts.map(([l, t]) => {
      let cls = "";
      if (corrigida) {
        if (l === q.g) cls = ".correta";
        else if (l === r.marcada) cls = ".marcada-errada";
      } else if (l === atual.sel) cls = ".sel";
      return h("button.alt" + cls + (q.tp === "ce" ? ".ce" : ""), { disabled: corrigida, on: { click: () => escolher(l) } },
        q.tp === "ce" ? null : h("span.letra", l), h("span.corpo", q.tp === "ce" ? t : linha(t)));
    }));

    const partes = [
      etiquetas(q, corpo, item),
      h("div.porque", icone(item.tipo === "revisao" ? "bandeira" : "alvo"), h("span", item.motivo)),
      tb?.conteudo ? h("details.texto-base", { open: true }, h("summary", tb.titulo ? `Texto: ${tb.titulo}` : "Texto"), texto(tb.conteudo)) : null,
      corpo.tb?.conteudo ? h("details.texto-base", { open: true }, h("summary", "Texto"), texto(corpo.tb.conteudo)) : null,
      h("div.enunciado", texto(corpo.e)),
      q.tp === "ce" ? h("p.mudo.pequeno", { style: { marginTop: "8px" } }, "Julgue o item.") : null,
      lista,
    ];

    if (fase === "certeza") {
      partes.push(h("div", { style: { marginTop: "14px" } },
        h("div.mudo.pequeno", "Com que certeza?"),
        h("div.certeza", CERTEZAS.map(([k, nome, tecla]) =>
          h("button.botao" + (k === "sei" ? ".primario" : ""), { on: { click: () => confirmar(k) } }, h("span", nome, " ", h("span.tecla", tecla)),
            h("small", k === "sei" ? "sei explicar" : k === "acho" ? "fiquei entre duas" : "não sabia"))))));
    }
    if (corrigida) partes.push(...feedback());

    const rodape = h("div.rodape-questao", h("div.dentro",
      corrigida
        ? [
            h("button.botao.fantasma.pequeno", { title: "Desfazer (Z)", on: { click: desfazer } }, icone("desfazer"), "Desfazer"),
            h("button.botao.fantasma.pequeno", { on: { click: contestar } }, icone("bandeira"), "Contestar"),
            h("span.cresce"),
            h("button.botao", { title: "Estudar com IA (I)", on: { click: () => estudarComIa() } }, icone("ia"), "Estudar com IA"),
            h("button.botao.primario", { on: { click: proximaQuestao } }, "Próxima", h("span.tecla", "Enter")),
          ]
        : [
            h("button.botao.fantasma.pequeno", { title: "Não sei (0)", on: { click: () => confirmar(null) } }, "Não sei ", h("span.tecla", "0")),
            h("button.botao.fantasma.pequeno", { title: "Copia um pedido de ajuda sem a resposta", on: { click: pedirAjuda } }, icone("ia"), "Pedir ajuda"),
            h("span.cresce"),
            atual.sel && fase === "certeza" ? h("span.mudo.pequeno.so-teclado", "Enter = Sei") : h("span.mudo.pequeno.so-teclado", q.tp === "ce" ? "C ou E" : `A a ${String.fromCharCode(64 + alts.length)}`),
          ]));

    limpar(raiz, h("div.modo", barra(), h("div.questao", partes), rodape));
    if (corrigida) raiz.querySelector(".veredito")?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }

  function feedback() {
    const { item, corpo } = atual;
    const q = item.q;
    const r = atual.resultado;
    const certezaTxt = r.branco ? "" : r.rapido ? "rápido demais para ter lido: contou como chute" : { sei: "com certeza", acho: "na dúvida", chutei: "no chute" }[r.certeza];
    const titulo = r.branco ? "Em branco" : r.y ? "Certo" : "Errado";
    const sub = [r.branco ? "Gabarito: " + nomeResposta(q, q.g) : `Você marcou ${nomeResposta(q, r.marcada)} ${certezaTxt}`, duracao(r.ms)].filter(Boolean).join(" · ");
    const out = [h("div.veredito." + (r.branco ? "branco" : r.y ? "certo" : "errado"), { role: "status" },
      icone(r.branco ? "info" : r.y ? "certo" : "errado"), h("div", titulo, h("small", sub)))];
    const cm = String(corpo.cm || "").trim();
    out.push(h("div.comentario", h("h3", "Comentário"), cm && !soGabarito(cm) ? texto(cm) : h("div.sem-comentario",
        h("p", cm ? "Só o gabarito oficial: esta questão não tem explicação no banco. A sua IA explica passo a passo, no seu nível, sem você digitar nada." : "Esta questão não tem comentário. A sua IA explica passo a passo, no seu nível, sem você digitar nada."),
        h("button.botao.primario.pequeno", { on: { click: () => estudarComIa() } }, icone("ia"), "Explicar com IA", h("span.tecla", "I"))),
      corpo.base ? h("p.mudo.pequeno", { style: { marginBottom: 0 } }, "Base: ", corpo.base) : null));
    const m = [];
    // só a chance no assunto: o saldo em pontos aparece no fim do bloco (uma questão sozinha oscila demais)
    if (r.antes && r.depois) {
      const dp = Math.round(r.depois.p * 100) - Math.round(r.antes.p * 100); // a diferença do que está escrito ao lado
      m.push(h("span", `Chance em ${item.A.nome}: `, h("b", pct(r.antes.p)), " → ", h("b", pct(r.depois.p)),
        dp ? h("span" + (dp > 0 ? ".subiu" : ".caiu"), ` ${dp > 0 ? "+" : "−"}${Math.abs(dp)} p.p.`) : null));
    }
    if (r.pend) m.push(h("span.aviso", icone("bandeira"), ` Pendência: ${nomeCausa(r.pend.forte || r.pend.causa)}. Volta em ${data(r.pend.vence)}.`));
    else if (item.tipo === "revisao" && r.y && !r.branco) m.push(h("span.certo", "Pendência resolvida."));
    if (m.length) out.push(h("div.mudanca", m));
    return out;
  }

  // ---------------------------------------------------------- ações
  function escolher(l) {
    if (!atual || atual.fase === "feedback") return;
    atual.sel = l;
    atual.fase = "certeza";
    desenhar();
  }

  async function confirmar(certeza) {
    if (!atual || atual.fase === "feedback" || atual.enviando) return;
    if (certeza !== null && !atual.sel) return;
    atual.enviando = true;
    const { item } = atual;
    const q = item.q;
    const ms = relogio.ms();
    const t = Date.now();
    const A = item.A;
    const antes = A ? { p: pAssunto(loja.s.est, ex, A, t), pts: pontosEsperados(loja.s.est, ex, t).total } : null;
    const marcada = certeza === null ? null : atual.sel;
    try {
      const ev = await registrar({ tipo: "resposta", q: q.id, marcada, certeza: certeza || null, ms, ajuda: atual.ajuda || undefined, foco: foco || undefined });
      const reg = loja.s.respostas.find((x) => x.id === ev.id) || {};
      const st = loja.s.mem.get(q.id);
      const t2 = Date.now();
      atual.ev = ev;
      atual.resultado = {
        marcada, certeza, ms, branco: marcada == null, y: marcada != null && marcada === q.g ? 1 : 0, rapido: !!reg.rapido,
        antes, depois: A ? { p: pAssunto(loja.s.est, ex, A, t2), pts: pontosEsperados(loja.s.est, ex, t2).total } : null,
        pend: st && st.pend ? st : null,
      };
      atual.fase = "feedback";
      feitos.push({ q: q.id, y: atual.resultado.y, branco: atual.resultado.branco, pend: !!atual.resultado.pend });
      desenhar();
    } catch (e) {
      erro(e);
    } finally {
      atual.enviando = false;
    }
  }

  async function desfazer() {
    if (!atual?.ev) return;
    try {
      await registrar({ tipo: "anular", alvo: atual.ev.id });
      feitos.pop();
      atual = { ...atual, sel: null, fase: "responder", ev: null, resultado: null };
      relogio.zerar();
      desenhar();
      toast("Resposta desfeita. Pode responder de novo.");
    } catch (e) { erro(e); }
  }

  function proximaQuestao() {
    if (!atual || atual.fase !== "feedback") return;
    bloco.servidas++;
    if (atual.item.tipo === "revisao") bloco.revisoes++;
    bloco.ultimaRevisao = atual.item.tipo === "revisao";
    bloco.vistas.add(atual.item.q.id);
    atual = null;
    seguir();
  }

  function casoEstudo(r) {
    if (!r) return "antes";
    if (r.branco || !r.y || r.certeza === "chutei" || r.rapido) return "errou";
    return r.certeza === "acho" ? "duvida" : "certeza";
  }

  async function estudarComIa(caso) {
    const { item, corpo, tb } = atual;
    const r = atual.resultado;
    const A = item.A;
    const texto = promptEstudo({
      q: item.q, corpo, tb: tb || corpo.tb, caso: caso || casoEstudo(r), r,
      nivel: A ? pAssunto(loja.s.est, ex, A, Date.now()) : null, passoMin: ex.passo, assunto: A?.nome,
    });
    if (podeCompartilhar()) await compartilhar(texto);
    else await copiar(texto, "Copiado. Cole na sua IA (ChatGPT, Gemini, Claude…).");
  }

  async function pedirAjuda() {
    if (!atual || atual.fase === "feedback") return;
    atual.ajuda = true;
    await estudarComIa("antes");
    toast("Com ajuda, esta questão conta pouco na medida e volta como pendência.");
    desenhar();
  }

  function contestar() {
    if (!atual) return;
    const q = atual.item.q;
    const motivos = ["Gabarito errado", "Enunciado ou alternativa com erro", "Desatualizada (lei ou regra mudou)", "Falta figura ou texto", "Fora do edital"];
    let escolhido = motivos[0];
    const obs = h("textarea.campo", { rows: 3, placeholder: "Detalhe (opcional)" });
    let m;
    m = modal([
      h("h2", "Contestar questão"),
      h("p.mudo.pequeno", "A questão sai do seu treino e da medida (a resposta dela deixa de contar). Corrija o banco depois pelo id: ", h("code", q.id)),
      h("div.coluna", motivos.map((x, i) => h("label.linha", { style: { gap: "8px", cursor: "pointer" } },
        h("input", { type: "radio", name: "motivo", checked: i === 0, on: { change: () => (escolhido = x) } }), x))),
      obs,
      h("div.acoes", h("button.botao", { on: { click: () => m.fechar() } }, "Cancelar"),
        h("button.botao.primario", { on: { click: async () => {
          m.fechar();
          try {
            await registrar({ tipo: "contestar", q: q.id, motivo: escolhido + (obs.value.trim() ? `: ${obs.value.trim()}` : "") });
            toast("Contestada: saiu do treino e da medida.");
            if (atual?.fase === "feedback") proximaQuestao();
            else { atual = null; seguir(); }
          } catch (e) { erro(e); }
        } } }, "Contestar")),
    ]);
  }

  // ---------------------------------------------------------- fim do bloco
  function resumo(semMais) {
    acabou = true;
    const n = feitos.length;
    const certas = feitos.filter((x) => x.y && !x.branco).length;
    const pend = feitos.filter((x) => x.pend).length;
    const ms = Date.now() - tInicio;
    const pts = pontosEsperados(loja.s.est, ex, Date.now()).total;
    const d = pts - ptsInicio;
    const passo = ex.passo;
    const porQ = n ? ms / n / 60000 : 0;
    limpar(raiz, h("div.modo", h("div.barra-modo",
      h("button.botao.fantasma.pequeno", { "aria-label": "Voltar", on: { click: () => ir("#/hoje") } }, icone("voltar")),
      h("div.cresce", h("div.titulo", "Fim do bloco"))),
      h("div.resumo-bloco",
        h("div.rotulo-topo", discFoco ? `Bloco · foco em ${discFoco.nome}` : "Fim do bloco"),
        n ? h("div.grande", String(certas), h("span.de", `/${n}`)) : null,
        h("p.mudo", n ? "acertos neste bloco" : semMais ? "Não há mais questões disponíveis com este filtro." : "Nenhuma questão respondida."),
        n ? h("div.quadros", { "aria-label": feitos.map((x, i) => `${i + 1} ${x.branco ? "em branco" : x.y ? "certa" : "errada"}`).join(", ") },
          feitos.map((x, i) => h("i" + (x.branco ? "" : x.y ? ".certo" : ".errado"), { title: x.branco ? "em branco" : x.y ? "certa" : "errada" }, String(i + 1)))) : null,
        n ? h("div", h("div.saldo", h("b" + (d > 0.05 ? ".certo" : d < -0.05 ? ".errado" : ""), `${d >= 0 ? "+" : "−"}${num(Math.abs(d), 1)}`),
          h("span", `pontos esperados na prova · ${num(ptsInicio, 1)} → ${num(pts, 1)}`))) : null,
        semMais && n ? h("p.aviso.pequeno", "Acabaram as questões disponíveis com este filtro. Importe mais (Ajustes → Questões da sua IA) ou saia do foco.") : null,
        n ? h("div.numeros",
          h("div.n", h("b", duracao(ms)), h("span", "de treino")),
          h("div.n", h("b", porQ ? num(porQ, 1).replace(/,0$/, "") + " min" : "–"), h("span", `por questão${passo ? ` (a prova dá ${num(passo, 1)})` : ""}`)),
          h("div.n", h("b", String(pend)), h("span", pend === 1 ? "pendência nova" : "pendências novas"))) : null,
        pend ? h("p.texto-2.pequeno", "Pendências voltam a partir de amanhã, no meio dos próximos blocos, até você acertar com certeza num outro dia.") : null,
        h("div.acoes", { style: { justifyContent: "center" } },
          h("button.botao", { on: { click: () => ir("#/hoje") } }, "Hoje"),
          semMais ? null : h("button.botao.primario", { on: { click: () => ir(`#/treino?${foco ? `foco=${foco}&` : ""}b=${Date.now()}`) } }, "Mais um bloco", h("span.tecla", "Enter"))))));
  }

  // ---------------------------------------------------------- teclado
  const tecla = (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey || document.querySelector(".modal") || e.target.closest("input, textarea, select")) return;
    const k = e.key.toUpperCase();
    if (e.key === "Escape") { ir("#/hoje"); return; }
    if (acabou) {
      if (e.key === "Enter") { e.preventDefault(); raiz.querySelector(".acoes .botao.primario")?.click(); }
      return;
    }
    if (!atual) return;
    const q = atual.item.q;
    if (atual.fase === "feedback") {
      if (e.key === "Enter" || e.key === "ArrowRight") { e.preventDefault(); proximaQuestao(); }
      else if (k === "Z") desfazer();
      else if (k === "I") estudarComIa();
      return;
    }
    if (atual.fase === "certeza" && ["1", "2", "3"].includes(e.key)) { e.preventDefault(); confirmar(CERTEZAS[Number(e.key) - 1][0]); return; }
    if (atual.fase === "certeza" && e.key === "Enter") { e.preventDefault(); confirmar("sei"); return; }
    if (e.key === "0" || k === "N") { e.preventDefault(); confirmar(null); return; }
    const letras = alternativasDe(q, atual.corpo).map(([l]) => l);
    if (letras.includes(k)) { e.preventDefault(); escolher(k); }
  };
  document.addEventListener("keydown", tecla);

  seguir();
  return {
    sair() {
      document.removeEventListener("keydown", tecla);
      document.removeEventListener("visibilitychange", visibilidade);
    },
  };
}
