// SESSÃO — o tabuleiro: uma questão por vez (avulsa/treino) ou a prova inteira (simulado).
import { api, h, icone, limpar, texto, pct, num, sinal, duracao, erro, toast, copiar, confirmar, modal, caixaArmadilha, rotuloArmadilha, local } from "../lib/base.js";
import { emblema, CORES_FAIXA } from "../lib/graficos.js";
import { caixaAulasDaQuestao } from "../lib/aulas.js";
import { copiarParaIa, botaoTrocarIa } from "../lib/ia.js";
import { S, ir, atualizarTopo } from "../app.js";
import { descartarPartida } from "./historico.js";

const NOMES_MODO = { fluxo: "Fluxo", simulado: "Simulado", "sob-medida": "Simulado sob medida", avulsa: "Ranqueada", materia: "Ranqueada por matéria", treino: "Treino", fracos: "Pontos fracos", revisao: "Revisão", caderno: "Caderno", aula: "Questões da aula" };
const CAUSAS = [["nao-sabia", "Não sabia o conteúdo"], ["li-errado", "Li errado / pulei palavra"], ["conta", "Erro de conta"], ["pegadinha", "Caí na pegadinha"], ["tempo", "Pressa / tempo"], ["troquei", "Troquei a certa no fim"], ["chute", "Chutei"]];
const ORIGEM = { oficial: ["Oficial", "ouro"], professor: ["Professor", "info"], ia: ["IA", ""], adaptada: ["Adaptada", ""] };

export async function render(el, params) {
  let s = params.sessao || (await api("sessao", { sessao: params.id }));
  const imediato = s.feedback_imediato;
  // sem fim: a próxima questão é escolhida depois de cada resposta (ranqueada e Fluxo, D-049)
  const semFim = s.modo === "avulsa" || s.modo === "fluxo" || s.modo === "materia";
  // lista aberta: o treino, o caderno e os pontos fracos vêm na ordem do algoritmo, e você para
  // quando quiser (até depois de 1 questão); nada de "1 / 20" cobrando o resto
  const aberta = !semFim && imediato && ["treino", "caderno", "fracos"].includes(s.modo);
  // D-063: o Fluxo vem em blocos; o tamanho é do treinador (s.extra.meta)
  const meta = s.modo === "fluxo" ? s.extra?.meta || null : null;
  const bloco = s.modo === "fluxo" ? s.extra?.bloco || null : null;
  const blocoCumprido = () => !!meta && s.itens.filter((q) => q.resposta?.id).length >= meta;
  const sinaisVistos = new Set();
  let metaAvisada = false;
  let idx = Math.max(0, s.itens.findIndex((q) => !q.resposta?.id));
  if (idx < 0 || (imediato && idx === -1)) idx = 0;
  if (!imediato) idx = 0;
  const escolha = {};     // questao -> letra
  const certeza = {};     // questao -> 0/1/2
  const riscadas = {};    // questao -> Set(letras)
  const chute = {};       // questao -> bool (simulado)
  for (const q of s.itens) {
    if (q.resposta?.marcada) escolha[q.id] = q.resposta.marcada;
    if (q.resposta?.certeza != null) { certeza[q.id] = q.resposta.certeza; chute[q.id] = q.resposta.certeza === 0; }
  }
  let inicioQ = Date.now();
  let qNaTela = null;     // o relógio da questão só zera quando a questão muda
  // RITMO (D-045): tempo de cada questão somado entre as visitas (no simulado você vai e volta);
  // "pendente" é o que ainda não foi gravado no banco
  const gasto = {};       // questao -> ms na tela, somando as visitas
  const pendente = {};    // questao -> ms ainda não enviados
  for (const q of s.itens) gasto[q.id] = q.resposta?.ms || 0;
  const ritmo = s.ritmo || null;
  const orc = ritmo?.orcamento_ms || null;
  const avisados = new Set();
  let travado = false;    // pergunta "você leu?" aberta: o teclado espera
  const inicioSessao = s.inicio;
  const fim = s.duracao_min && !imediato ? s.inicio + s.duracao_min * 60000 : null;
  const venceuFora = fim != null && fim <= Date.now();

  function tempoVencidoFora() {
    const resp = s.itens.filter((q) => escolha[q.id]).length;
    const m = modal([
      h("h2", "O tempo deste simulado acabou"),
      h("p.mudo", `O relógio correu enquanto você estava fora. Você respondeu ${resp} de ${s.itens.length} questões.`),
      h("p.mudo", "Fez a sério e quer a nota? Entregue (as em branco contam como em branco). Largou por um imprevisto? Descarte: não conta no rating, no domínio nem nas estatísticas."),
      h("div.linha", { style: { justifyContent: "flex-end", marginTop: "16px", gap: "8px" } },
        h("button.btn", { on: { click: async () => { m.fechar(); try { await api("descartar_sessao", { sessao: s.id }); S.painel = null; atualizarTopo(); toast("Simulado descartado: não conta em nada"); ir("painel"); } catch (e) { erro(e); } } } }, "Descartar"),
        h("button.btn.prim", { on: { click: () => { m.fechar(); finalizar(); } } }, "Entregar assim")),
    ], { fechar: false });
  }

  const relogio = h("div.relogio.num");
  // folga contra o passo da prova (só no simulado com tempo): + adiantado, − atrasado
  const chipRitmo = h("span.chip.num.ritmo-chip", { style: { display: "none" } });
  const tempoQ = h("span.chip.num.tempo-q");
  const aviso = h("div.aviso.aviso-ritmo", { style: { display: "none" } });
  const progresso = h("div.progresso-q", h("div.barra", h("i")));
  const contador = h("span.mudo.num");
  const corpo = h("div.sessao-corpo");
  const lado = h("div");
  const btnFim = h("button.btn" + (imediato ? "" : ".prim"), { on: { click: () => encerrar() } }, imediato ? "Encerrar" : "Finalizar prova");
  el.append(h("div.sessao",
    h("div.sessao-topo",
      h("button.btn.fantasma.peq", { title: "Sair (a sessão continua salva)", on: { click: async () => {
        const atual = s.itens[idx];
        if (!imediato && atual && escolha[atual.id] && s.estado === "aberta") await salvarSimulado(atual);
        ir("painel");
      } } }, icone("voltar")),
      h("button.btn.fantasma.peq", { title: "Sair sem contar: a partida é descartada e não entra no rating nem nas estatísticas", on: { click: async () => { if (await descartarPartida(s.id)) { clearInterval(tique); ir("painel"); } } } }, "Sair sem contar"),
      h("div", h("div", { style: { fontWeight: 600 } }, NOMES_MODO[s.modo] || s.modo), h("div.mudo", { style: { fontSize: "12px" } }, subtitulo())),
      progresso, contador, h("div", { style: { flex: 1 } }), chipRitmo, relogio, btnFim),
    h("div.sessao-meio", aviso, corpo, rodapeAtalhos())));

  function subtitulo() {
    if (s.modo === "materia") return `${s.extra?.nome || "matéria escolhida"} · conta no rating da matéria; no geral, só pelo peso dela na prova`;
    if (s.ranqueada) return "ranqueada · só a 1ª resposta a cada questão conta";
    if (s.modo === "fluxo") return `${bloco?.extra ? "bloco extra" : meta ? "bloco de " + meta : "Fluxo"} · o tutor escolhe cada questão · não altera o rating`;
    if (aberta) return "na ordem do algoritmo · pare quando quiser · não altera o rating";
    return "não altera o rating";
  }

  function rodapeAtalhos() {
    const t = (k) => h("span.tecla", k);
    const partes = imediato
      ? [[t("A"), "–", t("E"), " marca"], ["botão direito risca"], [t("1"), t("2"), t("3"), " certeza"], [t("Enter"), " confirma"], [t("→"), " próxima"], [t("Ctrl"), t("K"), " comandos"]]
      : [[t("A"), "–", t("E"), " marca"], ["botão direito risca"], [t("K"), " chute"], [t("←"), t("→"), " anterior / próxima"]];
    return h("div.atalhos", h("span", "Atalhos:"), partes.map((p) => h("span", ...p)));
  }

  function avisar(chave, ...conteudo) {
    if (avisados.has(chave)) return;
    avisados.add(chave);
    aviso.replaceChildren(h("div", { style: { flex: 1 } }, ...conteudo), h("button.btn.fantasma.peq", { title: "Fechar", on: { click: () => { aviso.style.display = "none"; } } }, "✕"));
    aviso.style.display = "flex";
  }

  /** Soma ao tempo da questão o que passou desde a última marca. */
  function marcarTempo(qid) {
    const agora = Date.now();
    const d = Math.max(0, agora - inicioQ);
    inicioQ = agora;
    gasto[qid] = (gasto[qid] || 0) + d;
    pendente[qid] = (pendente[qid] || 0) + d;
  }

  const emBranco = () => s.itens.filter((q) => !escolha[q.id] && !q.resposta?.marcada).length;

  function atualizarRitmo() {
    const q = s.itens[idx];
    // tempo nesta questão, contra o passo da prova
    if (q) {
      const respondida = imediato && !!q.resposta?.id;
      const ms = respondida ? (q.resposta?.ms || 0) : (imediato ? 0 : (gasto[q.id] || 0)) + (Date.now() - inicioQ);
      tempoQ.textContent = "⏱ " + duracao(ms) + (orc ? " / " + duracao(orc) : "");
      tempoQ.classList.toggle("ouro", !!orc && ms > orc && ms <= 2 * orc);
      tempoQ.classList.toggle("errado", !!orc && ms > 2 * orc);
      tempoQ.title = orc
        ? `Tempo nesta questão / passo da prova (${ritmo.da_prova ? "a duração da prova dividida pelas questões" : "a duração do simulado, menos a reserva para o cartão-resposta, dividida pelas questões"}). Passou do dobro? Na prova, pule e volte no fim.`
        : "Tempo nesta questão";
    }
    if (!fim || !orc || s.estado !== "aberta") return;
    const decorrido = Date.now() - s.inicio;
    const resta = fim - Date.now();
    const feitas = s.itens.length - emBranco();
    // folga = (questões feitas × passo) − tempo gasto, sem cobrar a questão que está na tela
    // enquanto ela cabe no passo
    const naTela = q && !escolha[q.id] ? Math.min(orc, (gasto[q.id] || 0) + (Date.now() - inicioQ)) : 0;
    const folga = feitas * orc - decorrido + naTela;
    if (decorrido > 120000) {
      const min = Math.round(Math.abs(folga) / 60000);
      chipRitmo.style.display = "";
      chipRitmo.textContent = folga >= 0 ? `ritmo +${min} min` : `ritmo −${min} min`;
      chipRitmo.className = "chip num ritmo-chip " + (folga >= 0 ? "certo" : folga > -5 * 60000 ? "ouro" : "errado");
      chipRitmo.title = `Passo da prova: ${duracao(orc)} por questão (${s.duracao_min} min, menos ${Math.round(ritmo.reserva_ms / 60000)} de reserva para o cartão-resposta, divididos por ${s.itens.length} questões). Mais (+): você está adiantado. Menos (−): atrasado.`;
    }
    const limite = Math.max(5 * 60000, 0.05 * s.duracao_min * 60000);
    if (folga < -limite && resta > 15 * 60000) {
      avisar("atraso", h("b", `Você está ${Math.round(-folga / 60000)} minutos atrás do passo da prova.`),
        " Questão que travar: marque um palpite (ou deixe em branco), anote o número e volte nela no fim. As fáceis do fim valem o mesmo ponto.");
    }
    const brancas = emBranco();
    if (resta <= 15 * 60000 && resta > 0 && !venceuFora && brancas > 0) {
      avisar("15min", h("b", `Faltam ${Math.ceil(resta / 60000)} minutos e há ${brancas} em branco.`),
        ritmo.marcar_tudo
          ? " Nesta prova a errada não tira ponto: antes do fim, marque uma letra em todas. Chute vale mais que branco."
          : " Nesta prova a errada tira ponto: só marque a que você tiver um bom palpite (eliminou alternativas). Chute puro, deixe em branco.");
    }
    if (ritmo.reserva_ms && resta <= ritmo.reserva_ms && resta > 0 && !venceuFora) {
      avisar("cartao", h("b", `Faltam ${Math.round(resta / 60000)} minutos.`), " Na prova de verdade, é a hora de passar as respostas para o cartão-resposta (a folha que a máquina lê). Treine isso: pare aqui e confira as marcações.");
    }
  }

  const tique = setInterval(() => {
    if (!document.body.contains(relogio)) return clearInterval(tique);
    if (fim) {
      const resta = fim - Date.now();
      relogio.textContent = duracao(Math.max(0, resta));
      relogio.classList.toggle("alerta", resta < 15 * 60000);
      if (resta <= 0) {
        clearInterval(tique);
        // tempo acabou com a prova na tela: entrega. Acabou com você fora (reabriu depois):
        // pergunta, em vez de entregar tudo em branco como se fossem erros (D-027).
        if (venceuFora) tempoVencidoFora();
        else { toast("Tempo esgotado: prova entregue."); finalizar(); }
      }
    } else relogio.textContent = duracao(Date.now() - inicioSessao);
    atualizarRitmo();
  }, 500);

  function atualizarProgresso() {
    const feitas = s.itens.filter((q) => q.resposta?.id || escolha[q.id]).length;
    const respondidas = s.itens.filter((q) => q.resposta?.id).length;
    const alvo = meta || s.itens.length;
    progresso.querySelector("i").style.width = (Math.min(1, (meta ? respondidas : feitas) / Math.max(1, alvo)) * 100).toFixed(1) + "%";
    progresso.classList.toggle("cumprida", !!meta && respondidas >= meta);
    progresso.style.display = aberta ? "none" : "";
    contador.textContent = meta ? `${respondidas} / ${meta}` : semFim || aberta ? `${feitas} ${feitas === 1 ? "respondida" : "respondidas"}` : `${idx + 1} / ${s.itens.length}`;
    if (meta && respondidas >= meta && !metaAvisada) {
      metaAvisada = true;
      if (respondidas === meta) toast(`Fim do bloco: ${meta} ${meta === 1 ? "questão" : "questões"}. Leia a correção e veja o resumo e o próximo passo.`);
    }
  }

  function metaQuestao(q) {
    const o = ORIGEM[q.origem] || [q.origem || "?", ""];
    return h("div.meta-q",
      h("span.chip" + (o[1] ? "." + o[1] : ""), o[0]),
      q.banca ? h("span.chip", q.banca) : null,
      q.ano ? h("span.chip.num", String(q.ano)) : null,
      q.origem === "oficial" && q.cargo ? h("span.chip", { title: q.cargo }, q.cargo.length > 60 ? q.cargo.slice(0, 58) + "…" : q.cargo) : null,
      q.pendencia ? h("span.chip.ouro", { title: "Você errou, deixou em branco ou chutou esta questão. Ela volta, ela mesma, até você acertar com certeza num outro dia, sem dicas: é a prova de que agora sabe." }, "pendência") : null,
      q.revisao && !q.revisa && !q.pendencia ? h("span.chip.info", { title: "Revisão espaçada (FSRS): a hora certa de rever esta questão" }, "revisão") : null,
      q.revisa ? h("span.chip.info", { title: "Você errou uma questão deste assunto e chegou a hora de revisar. Em vez de repetir a mesma (que você já viu e pode lembrar a letra), vem esta irmã: mesmo assunto, nível parecido. Assim a revisão testa a ideia, não a memória da resposta. Ela conta para o cartão da original." }, "revisão: questão irmã") : null,
      q.de_outra_banca ? h("span.chip.info", { title: "Questão de outra banca (ou de outro formato) sobre o mesmo assunto do seu edital. Veio porque as da sua banca neste assunto acabaram: o conteúdo é o mesmo e conta para o seu domínio do assunto. Não entra na ranqueada nem no simulado." }, "outra banca · " + q.de_outro_concurso)
        : q.de_outro_concurso ? h("span.chip", { title: "Questão de outro concurso da mesma banca, no mesmo assunto do seu edital. Conta para o rating e para o domínio como as do seu concurso (desligue em Ajustes, se preferir)." }, "de " + q.de_outro_concurso) : null,
      q.disciplina_nome ? h("span.chip", q.disciplina_nome) : null,
      q.taxon_caminho?.length ? h("span.chip", { title: q.taxon_caminho.join(" › ") }, q.taxon_caminho.slice(1).join(" › ") || q.taxon_caminho[0]) : q.assunto_nome ? h("span.chip", q.assunto_nome) : null,
      h("span.chip", "dificuldade " + (q.dificuldade || "—")),
      q.desatualizada ? h("span.chip.errado", { title: q.desatualizada }, "desatualizada") : null,
      q.anulada ? h("span.chip.errado", "anulada") : null,
      q.tipo === "me" || q.tipo === "ce" ? tempoQ : null);
  }

  /** Por que o tutor escolheu esta questão (Fluxo, D-049): uma linha discreta, abre ao clicar. */
  function porqueQuestao(q) {
    const det = h("details.porque", h("summary", icone("alvo"), q.pendencia ? "Por que esta pendência" : q.revisao ? "Por que esta revisão" : "Por que esta questão"), h("div", q.porque));
    if (local.ler("porque-aberto", false)) det.open = true;
    det.addEventListener("toggle", () => local.gravar("porque-aberto", det.open));
    return det;
  }

  function desenhar() {
    const q = s.itens[idx];
    if (!q) return;
    atualizarProgresso();
    // antes zerava a cada redesenho (marcar alternativa, escolher a certeza) e gravava só o
    // tempo desde o último clique (D-034)
    if (q.id !== qNaTela) {
      // saiu de uma questão do simulado: soma o tempo dela e, se ela tem resposta, grava o tempo
      // junto (o banco soma as parcelas); assim a revisão do tempo fica certa (D-045)
      const antiga = s.itens.find((x) => x.id === qNaTela);
      if (antiga) {
        marcarTempo(antiga.id);
        if (!imediato && s.estado === "aberta" && escolha[antiga.id] && pendente[antiga.id] > 1000) salvarSimulado(antiga);
      }
      qNaTela = q.id; inicioQ = Date.now();
    }
    const respondida = !!q.resposta?.id && imediato;
    const revelada = respondida || s.estado === "finalizada";
    const comTexto = !!q.texto?.conteudo;
    const colQ = h("div");
    const wrap = h("div.questao-wrap" + (comTexto ? ".com-texto" : ""));
    if (comTexto) wrap.append(h("div.texto-base", q.texto.titulo ? h("h4", q.texto.titulo) : null, texto(q.texto.conteudo, { numerar: true }), q.texto.fonte ? h("div.mudo", { style: { fontSize: "12px" } }, q.texto.fonte) : null));
    wrap.append(colQ);
    // (append(null) escreveria "null" na tela: só os que existem)
    colQ.append(...[metaQuestao(q), q.porque ? porqueQuestao(q) : null, h("div.enunciado", texto(q.enunciado))].filter(Boolean));

    if (q.tipo === "me" || q.tipo === "ce") {
      const letras = q.tipo === "ce" ? [["C", "Certo"], ["E", "Errado"]] : Object.entries(q.alternativas || {});
      const alts = h("div.alts");
      for (const [L, txt] of letras) {
        const cls = ["alt"];
        if (escolha[q.id] === L) cls.push("sel");
        if (riscadas[q.id]?.has(L)) cls.push("riscada");
        if (revelada) {
          cls.push("trava");
          if (L === q.correta) cls.push("certa");
          else if (escolha[q.id] === L) cls.push("errada");
        }
        alts.append(h("button." + cls.join("."), {
          title: revelada ? "" : "Clique para marcar · botão direito para riscar",
          on: {
            click: () => { if (!revelada) marcar(q, L); },
            contextmenu: (e) => { e.preventDefault(); if (revelada) return; (riscadas[q.id] ||= new Set()).has(L) ? riscadas[q.id].delete(L) : riscadas[q.id].add(L); desenhar(); },
          },
        }, h("span.letra", L), h("span", texto(txt))));
      }
      colQ.append(alts);
    } else {
      colQ.append(blocoDiscursiva(q));
    }

    // ações
    if (q.tipo === "me" || q.tipo === "ce") {
      if (imediato && !respondida) {
        const cz = h("div.certeza", ["Chute", "Dúvida", "Certeza"].map((t, k) => h("button" + (certeza[q.id] === k ? ".sel" : ""), { title: `Tecla ${k + 1}`, on: { click: () => { certeza[q.id] = k; desenhar(); } } }, t)));
        const pronto = escolha[q.id] && certeza[q.id] != null;
        colQ.append(h("div.acoes-q",
          h("span.rotulo", "Certeza"), cz,
          h("button.btn.prim", { disabled: !pronto, on: { click: () => confirmarResposta(q) } }, pronto ? "Confirmar" : escolha[q.id] ? "Marque a certeza" : "Escolha uma alternativa", h("span.tecla", "Enter")),
          h("button.btn.fantasma.peq", { title: "Passa sem responder: nada é gravado e a questão continua inédita", on: { click: () => pular() } }, "Pular"),
          h("button.btn.fantasma.peq", { on: { click: () => estudar(q) } }, icone("ia"), "Estudar com a IA")));
      } else if (!imediato && s.estado !== "finalizada") {
        colQ.append(h("div.acoes-q",
          h("button.btn.peq" + (chute[q.id] ? ".prim" : ""), { title: "Marque se chutou (tecla K): o modelo pesa menos esse acerto", on: { click: () => { chute[q.id] = !chute[q.id]; if (escolha[q.id]) salvarSimulado(q); desenhar(); } } }, chute[q.id] ? "Marquei no chute ✓" : "Marquei no chute"),
          escolha[q.id] ? h("button.btn.peq.fantasma", { on: { click: () => { delete escolha[q.id]; salvarSimulado(q, true); desenhar(); } } }, "Deixar em branco") : null,
          h("div", { style: { flex: 1 } }),
          h("button.btn.peq", { disabled: idx === 0, on: { click: () => { idx--; desenhar(); } } }, icone("voltar"), "Anterior"),
          h("button.btn.peq", { disabled: idx === s.itens.length - 1, on: { click: () => { idx++; desenhar(); } } }, "Próxima", icone("seta"))));
      }
      if (revelada) colQ.append(blocoFeedback(q));
    }
    limpar(corpo, wrap);
    if (!imediato) {
      limpar(lado, h("div.card", { style: { marginTop: "18px" } }, h("h3", "Questões"),
        h("div.navgrade", s.itens.map((x, i) => {
          const cls = [];
          if (escolha[x.id]) cls.push("resp");
          if (chute[x.id]) cls.push("chute");
          if (i === idx) cls.push("atual");
          if (s.estado === "finalizada") cls.push(x.resposta?.y === 1 ? "c" : x.resposta?.marcada ? "e" : "");
          return h("button" + (cls.filter(Boolean).length ? "." + cls.filter(Boolean).join(".") : ""), { on: { click: () => { idx = i; desenhar(); } } }, String(i + 1));
        }))));
      colQ.append(lado);
    }
    corpo.scrollTop = 0;
  }

  async function marcar(q, L) {
    escolha[q.id] = L;
    if (!imediato) await salvarSimulado(q);
    desenhar();
  }

  async function salvarSimulado(q, branco = false) {
    if (q.id === qNaTela) marcarTempo(q.id);
    const ms = pendente[q.id] || 0;
    pendente[q.id] = 0;
    try {
      const r = await api("responder", { sessao: s.id, questao: q.id, resposta: branco ? null : escolha[q.id], certeza: chute[q.id] ? 0 : null, ms });
      q.resposta = { ...(q.resposta || {}), id: r.resposta, marcada: branco ? null : escolha[q.id] };
    } catch (e) { erro(e); }
  }

  async function confirmarResposta(q) {
    if (travado) return;
    const ms = Date.now() - inicioQ;
    // confirmou mais rápido do que dá para ler: pergunta ANTES de mostrar o gabarito (D-034)
    if (q.leitura_min_ms && ms < q.leitura_min_ms) {
      travado = true;
      const r = await perguntarSeLeu(q, ms);
      travado = false;
      if (r === "voltar") return;
      if (r === "pular") return pular();
    }
    try {
      const r = await api("responder", { sessao: s.id, questao: q.id, resposta: escolha[q.id], certeza: certeza[q.id], ms });
      q.resposta = { id: r.resposta, marcada: escolha[q.id], y: r.y, certeza: certeza[q.id], ms };
      q.correta = r.correta; q.comentario = r.comentario; q.base = r.base;
      q._fb = r;
      if (r.rating) atualizarTopo();
      desenhar();
      if (r.bloco?.sinal) mostrarSinal(r.bloco.sinal);
    } catch (e) { erro(e); }
  }

  const seg = (ms) => `${(ms / 1000).toFixed(1).replace(".", ",")} s`;

  /** D-063: o treinador avisa uma vez por partida quando vê pressa ou cansaço. */
  function mostrarSinal(sg) {
    if (sinaisVistos.has(sg.tipo)) return;
    sinaisVistos.add(sg.tipo);
    const botoes = (...b) => h("div.linha", { style: { justifyContent: "flex-end", marginTop: "16px", gap: "8px", flexWrap: "wrap" } }, ...b);
    if (sg.tipo === "pressa") {
      const n = (sg.corridas || []).length;
      const m = modal([
        h("h2", "Rápido demais para resolver"),
        h("p.mudo", `As últimas ${sg.n} levaram ${seg(sg.mediana_s * 1000)} cada (mediana)${sg.tipico_s ? `; o seu normal é ${seg(sg.tipico_s * 1000)}` : ""}.`),
        h("p.mudo", "Marcar sem resolver não treina: gasta questão inédita, entra na sua medida e enche a revisão de erros que não são seus. Cansou? Encerrar agora vale mais do que seguir assim."),
        botoes(
          n ? h("button.btn", { title: "Encerra o bloco e tira estas respostas de todas as contas: as questões voltam a ser inéditas", on: { click: () => { m.fechar(); encerrarDevolvendo(sg.corridas); } } }, `Encerrar e devolver as ${n} corridas`) : null,
          h("button.btn", { on: { click: () => { m.fechar(); finalizar(); } } }, "Encerrar o bloco"),
          h("button.btn.prim", { on: { click: () => m.fechar() } }, "Continuar com calma")),
      ], { fechar: false });
    } else if (sg.tipo === "cansaco") {
      const m = modal([
        h("h2", "O acerto caiu"),
        h("p.mudo", `Nas últimas ${sg.n}, ${num(sg.acertos)} ${sg.acertos === 1 ? "acerto" : "acertos"}, quando o esperado para você era uns ${num(sg.esperado)}.`),
        h("p.mudo", "Queda assim, depois de várias questões, costuma ser cansaço, não falta de conteúdo. Uma pausa de 5 a 10 minutos (levantar, beber água, olhar longe) recupera; ou encerre e volte depois."),
        botoes(
          h("button.btn", { on: { click: () => { m.fechar(); finalizar(); } } }, "Encerrar o bloco"),
          h("button.btn.prim", { on: { click: () => m.fechar() } }, "Pausa e continuo")),
      ], { fechar: false });
    }
  }

  async function encerrarDevolvendo(ids) {
    clearInterval(tique);
    try {
      await api("finalizar", { sessao: s.id });
      await api("devolver", { respostas: ids });
      S.painel = null;
      atualizarTopo();
      toast(`${ids.length} ${ids.length === 1 ? "resposta devolvida" : "respostas devolvidas"}: fora de todas as contas, inéditas de novo`);
      ir("resultado", { sessao: s.id });
    } catch (e) { erro(e); }
  }

  function perguntarSeLeu(q, ms) {
    return new Promise((res) => {
      const fim = (r) => { m.fechar(); res(r); };
      const m = modal([
        h("h2", "Você leu a questão?"),
        h("p.mudo", `Você confirmou em ${seg(ms)}, menos do que leva para ler ${q.tipo === "ce" ? "o item" : "o enunciado e as alternativas"} (uns ${seg(q.leitura_min_ms)}).`),
        h("p.mudo", "Marcou sem ler? Pule: a resposta não é gravada, o gabarito não aparece e a questão continua inédita para o rating."),
        h("div.linha", { style: { justifyContent: "flex-end", marginTop: "16px", gap: "8px", flexWrap: "wrap" } },
          h("button.btn.fantasma", { on: { click: () => fim("voltar") } }, "Voltar à questão"),
          h("button.btn", { on: { click: () => fim("pular") } }, "Pular sem contar"),
          h("button.btn.prim", { on: { click: () => fim("li") } }, "Li, ver o gabarito")),
      ], { fechar: false });
    });
  }

  /** Passa adiante sem responder: nada é gravado, a questão continua inédita. */
  async function pular() {
    if (!semFim && idx >= s.itens.length - 1) {
      const ok = await confirmar("Era a última questão", "Pular esta e encerrar a sessão? As que você não respondeu não contam em nada e continuam inéditas.", "Encerrar");
      if (!ok) return;
    }
    await proxima();
  }

  function blocoFeedback(q) {
    const fb = q._fb || {};
    const y = q.resposta?.y;
    const acertou = y === 1;
    const branco = !q.resposta?.marcada;
    const box = h("div.feedback" + (acertou ? ".ok" : ".nok"),
      h("div.linha.entre",
        h("div.veredito", { style: { color: acertou ? "var(--certo)" : "var(--errado)" } }, acertou ? "Certa" : branco ? "Em branco" : "Errada", h("span.mudo", { style: { fontSize: "14px", fontWeight: 500, marginLeft: "10px" } }, "gabarito: " + (q.correta || "—"))),
        h("div.linha",
          fb.previsto != null ? h("span.chip", { title: "Chance que o modelo dava de você acertar, antes de responder" }, "previsto " + pct(fb.previsto)) : null,
          fb.rating?.disciplina ? h("span.linha", { title: "Rating desta matéria (a que você escolheu)" }, h("span.mudo", fb.rating.disciplina.nome), h("span.delta.num." + (fb.rating.disciplina.delta >= 0 ? "pos" : "neg"), sinal(fb.rating.disciplina.delta)), h("span.num.mudo", num(fb.rating.disciplina.depois))) : null,
          fb.rating ? h("span.linha", { title: fb.rating.disciplina ? "Rating geral: a matéria escolhida entra só pelo peso dela na prova" : "Rating" }, emblema(fb.rating.faixa.nivel, 26, fb.rating.provisorio), h("span.delta.num." + (fb.rating.delta >= 0 ? "pos" : "neg"), sinal(fb.rating.delta)), h("span.num.mudo", num(fb.rating.depois))) : null,
          fb.contou_no_rating === false && s.ranqueada ? (fb.com_ajuda || q._ajudada ? h("span.chip", { title: "Você pediu dicas à IA antes de responder" }, "não contou (com ajuda)") : h("span.chip", { title: "Você já tinha visto esta questão" }, "não contou (repetida)")) : null)),
      fb.pendencia ? h("div.pendencia-fb" + (fb.pendencia.efeito === "quitou" ? ".quitou" : ""), fb.pendencia.texto) : null,
      acertou ? null : caixaArmadilha(fb.armadilha || rotuloArmadilha(fb.distratores || q.extra?.distratores, q.resposta?.marcada)),
      q.comentario ? h("div.comentario", texto(q.comentario)) : null,
      q.base ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "6px" } }, "Base: " + q.base) : null);
    if (!acertou && q.resposta?.id) {
      const causa = h("div.linha", { style: { flexWrap: "wrap", marginTop: "12px", gap: "6px" } }, h("span.rotulo", "Por que errou?"),
        CAUSAS.map(([k, t]) => h("span.chip.clicavel" + (q.resposta.causa === k ? ".sel" : ""), { on: { click: async () => { await api("marcar_causa", { resposta: q.resposta.id, causa: k }); q.resposta.causa = k; desenhar(); } } }, t)));
      box.append(causa);
    }
    // aulas desta questão: só aqui, depois de responder (ou de finalizar o simulado),
    // porque a aula contém o gabarito
    box.append(caixaAulasDaQuestao(q.id, (q._aulasCache ||= {})));
    const fimBloco = blocoCumprido();
    box.append(h("div.acoes-q",
      fimBloco
        ? h("button.btn.prim", { on: { click: () => finalizar() } }, "Fim do bloco: ver o resumo", h("span.tecla", "→"))
        : h("button.btn.prim", { on: { click: () => proxima() } }, semFim ? "Próxima questão" : idx < s.itens.length - 1 ? "Próxima" : "Concluir", h("span.tecla", "→")),
      fimBloco ? h("button.btn.fantasma.peq", { title: "O bloco acabou; mais uma, se ainda render", on: { click: () => proxima(true) } }, "Mais uma") : null,
      h("button.btn", { on: { click: () => estudar(q) } }, icone("ia"), "Engenharia reversa com a IA"),
      botaoTrocarIa("prompt_estudo", { questao: q.id, usuario: S.usuario.id }),
      h("button.btn.fantasma.peq", { on: { click: () => adicionarCaderno(q) } }, icone("caderno"), "Caderno"),
      h("button.btn.fantasma.peq", { on: { click: () => reportar(q) } }, "Reportar")));
    return box;
  }

  function blocoDiscursiva(q) {
    const extra = q.extra || {};
    const caixa = h("div");
    if (q.resposta?.id) {
      const colar = h("textarea", { rows: 6, placeholder: "Cole aqui a resposta inteira da sua IA (com o bloco <<<SUMMA … SUMMA>>>)" });
      caixa.append(
        h("div.feedback", h("div.veredito", "Resposta enviada"), h("div.mudo", "Agora a correção: copie o prompt, cole na sua IA e traga a resposta de volta."),
          h("div.acoes-q",
            h("button.btn.prim", { on: { click: async () => { const r = await api("prompt_correcao", { resposta: q.resposta.id }); copiar(r.texto, "Prompt de correção copiado. Cole na sua IA."); } } }, icone("copiar"), "Copiar prompt de correção")),
          h("div", { style: { marginTop: "12px" } }, colar),
          h("div.acoes-q",
            h("button.btn", { on: { click: async () => {
              try { const r = await api("colar_correcao", { texto: colar.value }); toast(`Correção registrada: ${num(r.correcao.nota, 1)} de ${num(r.correcao.max)}`); mostrarCorrecao(caixa, r.correcao); } catch (e) { erro(e); }
            } } }, "Ler correção"),
            h("button.btn.fantasma", { on: { click: () => proxima() } }, "Seguir sem corrigir"))));
      return caixa;
    }
    const ta = h("textarea.folha", { placeholder: q.tipo === "red" ? "Escreva sua redação…" : "Escreva sua resposta…", rows: extra.linhas || 20, spellcheck: false });
    const cont = h("span.mudo.num", { style: { fontSize: "12px" } }, "0 palavras");
    ta.addEventListener("input", () => { cont.textContent = `${ta.value.trim().split(/\s+/).filter(Boolean).length} palavras · ${ta.value.split("\n").length} linhas`; });
    caixa.append(extra.max ? h("div.mudo", { style: { marginBottom: "8px" } }, `Vale ${extra.max} pontos${extra.linhas ? ` · até ${extra.linhas} linhas` : ""}`) : null, ta,
      h("div.acoes-q", h("button.btn.prim", { on: { click: async () => {
        if (!ta.value.trim()) return toast("Escreva a resposta antes de enviar.", "erro");
        const r = await api("responder", { sessao: s.id, questao: q.id, resposta: ta.value, ms: Date.now() - inicioQ });
        q.resposta = { id: r.resposta, marcada: ta.value };
        desenhar();
      } } }, "Enviar resposta"), cont));
    return caixa;
  }

  function mostrarCorrecao(caixa, c) {
    caixa.append(h("div.feedback.ok", h("div.veredito", `Nota ${num(c.nota, 1)} de ${num(c.max)}`),
      (c.criterios || []).map((k) => h("div.linha.entre", { style: { marginTop: "6px" } }, h("span", k.nome), h("span.num", `${num(k.nota, 1)} / ${num(k.max, 1)}`))),
      c.metas?.length ? h("div", { style: { marginTop: "10px" } }, h("div.rotulo", "Metas para a próxima"), h("ol", c.metas.map((m) => h("li", m)))) : null,
      h("div.acoes-q", h("button.btn.prim", { on: { click: () => proxima() } }, "Próxima"))));
  }

  async function estudar(q) {
    // D-060: ajuda da IA antes de responder numa ranqueada tira a questão do rating (a resposta
    // já não mede o que você sabe sozinho); continua no domínio, como treino.
    // D-063: em qualquer modo, acerto com dicas não prova que você sabe: vira pendência.
    if (imediato && !q.resposta?.id && !q._ajudada) {
      const ok = await confirmar("Pedir dicas antes de responder?",
        s.ranqueada
          ? "A IA vai dar dicas em escada, sem a resposta. Mesmo assim, esta questão deixa de contar no rating: com ajuda, a resposta não mede o que você sabe sozinho. Ela continua contando no seu domínio do assunto, como treino, e volta outro dia para você acertar sozinho."
          : q.pendencia
            ? "Esta questão é uma pendência: ela só sai da lista quando você acerta sozinho, com certeza, num outro dia. Com dicas, este acerto não quita; ela volta outro dia."
            : "A IA vai dar dicas em escada, sem a resposta. Se você acertar com as dicas, a questão vira pendência: volta outro dia para você acertar sozinho, com certeza.",
        "Copiar o prompt");
      if (!ok) return;
      try { await api("marcar_ajuda", { sessao: s.id, questao: q.id }); q._ajudada = true; } catch (e) { erro(e); return; }
    }
    await copiarParaIa("prompt_estudo", { questao: q.id, usuario: S.usuario.id });
  }

  async function adicionarCaderno(q) {
    const cads = await api("cadernos", { usuario: S.usuario.id });
    const nome = h("input", { type: "text", placeholder: "Nome do caderno novo" });
    const m = modal([h("h2", "Adicionar ao caderno"),
      cads.length ? h("div.col", cads.map((c) => h("button.btn", { on: { click: async () => { await api("adicionar_caderno", { caderno: c.id, questao: q.id }); toast("Adicionada a " + c.nome); m.fechar(); } } }, c.nome, h("span.mudo.num", `${c.questoes}`)))) : null,
      h("div.linha", { style: { marginTop: "12px" } }, nome, h("button.btn.prim", { on: { click: async () => { if (!nome.value.trim()) return; await api("criar_caderno", { usuario: S.usuario.id, nome: nome.value.trim(), ids: [q.id] }); toast("Caderno criado"); m.fechar(); } } }, "Criar"))]);
  }

  function reportar(q) {
    const motivos = [["gabarito", "Gabarito errado"], ["desatualizada", "Lei/edital mudou"], ["enunciado", "Enunciado com erro"], ["classificacao", "Assunto errado"], ["outro", "Outro"]];
    let motivo = "gabarito";
    const chips = h("div.linha", { style: { flexWrap: "wrap", gap: "6px" } });
    const desenhaChips = () => { chips.replaceChildren(...motivos.map(([k, t]) => h("span.chip.clicavel" + (k === motivo ? ".sel" : ""), { on: { click: () => { motivo = k; desenhaChips(); } } }, t))); };
    desenhaChips();
    const txt = h("textarea", { rows: 3, placeholder: "O que está errado? (ex.: a correta é B porque o art. 37 diz…)" });
    const susp = h("input", { type: "checkbox", checked: true });
    const m = modal([h("h2", "Reportar questão"), h("p.mudo", { style: { fontSize: "12.5px" } }, q.id), chips, h("div", { style: { margin: "10px 0" } }, txt),
      h("label.linha", { style: { fontSize: "13px", color: "var(--texto-2)" } }, susp, "Tirar do treino e do rating até a IA corrigir (o rating é recalculado sem ela)"),
      h("div.linha", { style: { justifyContent: "flex-end", marginTop: "14px" } },
        h("button.btn.fantasma", { on: { click: () => m.fechar() } }, "Cancelar"),
        h("button.btn.prim", { on: { click: async () => {
          try { await api("reportar", { usuario: S.usuario.id, questao: q.id, motivo, texto: txt.value.trim() || null, suspender: susp.checked }); toast("Reporte registrado. Peça à sua IA: \"corrija os reportes do Summa\" (summa reportes)."); m.fechar(); if (susp.checked) atualizarTopo(); } catch (e) { erro(e); }
        } } }, "Reportar"))]);
  }

  async function proxima(forcar = false) {
    // D-063: o bloco do Fluxo acabou: a próxima é o resumo (com o próximo passo)
    if (!forcar && blocoCumprido()) return finalizar();
    if (semFim) {
      try {
        s = await api("avancar", { sessao: s.id });
        idx = s.itens.length - 1;
        desenhar();
      } catch (e) { erro(e); }
      return;
    }
    if (idx < s.itens.length - 1) { idx++; desenhar(); }
    else finalizar();
  }

  async function encerrar() {
    if (!imediato) {
      const brancas = s.itens.filter((q) => !escolha[q.id] && (q.tipo === "me" || q.tipo === "ce")).length;
      const ok = await confirmar("Finalizar a prova?", brancas ? `Você deixou ${brancas} questões em branco. Depois de finalizar não dá para mudar.` : "Depois de finalizar não dá para mudar as respostas.", "Finalizar");
      if (!ok) return;
    }
    finalizar();
  }

  async function finalizar() {
    clearInterval(tique);
    // o tempo da questão que está na tela entra antes de entregar
    const atual = s.itens[idx];
    if (!imediato && atual && escolha[atual.id] && s.estado === "aberta") await salvarSimulado(atual);
    try {
      const fimS = await api("finalizar", { sessao: s.id });
      atualizarTopo();
      ir("resultado", { sessao: fimS.id, dados: fimS });
    } catch (e) { erro(e); }
  }

  // teclado: A–E marca, 1/2/3 certeza, Enter confirma, setas navegam, K chute
  const tecla = (e) => {
    if (!document.body.contains(corpo)) return document.removeEventListener("keydown", tecla);
    if (travado || document.querySelector(".modal-fundo")) return;
    if (["INPUT", "TEXTAREA", "SELECT"].includes(document.activeElement?.tagName)) return;
    const q = s.itens[idx];
    if (!q) return;
    const respondida = !!q.resposta?.id && imediato;
    const k = e.key.toUpperCase();
    if (!respondida && s.estado !== "finalizada" && (q.tipo === "me" || q.tipo === "ce")) {
      const validas = q.tipo === "ce" ? ["C", "E"] : Object.keys(q.alternativas || {});
      if (validas.includes(k)) { marcar(q, k); return; }
      if (imediato && ["1", "2", "3"].includes(e.key)) { certeza[q.id] = +e.key - 1; desenhar(); return; }
      if (imediato && e.key === "Enter" && escolha[q.id] && certeza[q.id] != null) { confirmarResposta(q); return; }
      if (!imediato && k === "K") { chute[q.id] = !chute[q.id]; if (escolha[q.id]) salvarSimulado(q); desenhar(); return; }
    }
    if (e.key === "ArrowRight" || (respondida && e.key === "Enter")) { if (imediato ? respondida : idx < s.itens.length - 1) { imediato ? proxima() : (idx++, desenhar()); } }
    if (e.key === "ArrowLeft" && !imediato && idx > 0) { idx--; desenhar(); }
  };
  document.addEventListener("keydown", tecla);
  desenhar();
}
