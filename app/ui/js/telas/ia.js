// IA E PASTA — a comissão técnica: como a IA do estudante conversa com o Summa.
// Dois jeitos (D-040): IA gratuita no navegador (o prompt leva tudo) ou Claude Code na pasta.
import { api, h, icone, num, copiar, nativo, erro, toast, limpar, local } from "../lib/base.js";
import { S, recarregarEstado, atualizarTopo } from "../app.js";
import { IAS, modoIa, definirIa, cartoesIa, copiarParaIa } from "../lib/ia.js";

const PRE = { style: { whiteSpace: "pre-wrap", fontSize: "12.5px", color: "var(--texto-2)", margin: "0 0 10px" } };

export async function render(el) {
  const st = await recarregarEstado();
  const pasta = st.pasta;
  const e = st.estatisticas || {};
  const modo = modoIa() || "chat";
  const conc = S.concurso;
  const redesenhar = () => { limpar(el); render(el); };
  const caminhoOrbita = h("input", { type: "text", style: { width: "100%" }, value: local.ler("caminhoOrbita", ""), placeholder: "…\\Orbita site\\site\\dados" });
  const resultado = h("div");
  const pacote = h("div");

  // ---- qual IA
  const escolha = h("div.card",
    h("h3", "Qual IA você usa?"),
    h("p.mudo", { style: { margin: 0 } }, "Os botões ", h("b", "Estudar com a IA"), ", ", h("b", "Continuar com a IA"), " e o pedido ao treinador copiam o prompt do jeito certo para a IA escolhida."),
    cartoesIa(modoIa(), async (k) => { try { await definirIa(k); toast(`Pronto: prompts para ${IAS[k].nome}.`); redesenhar(); } catch (x) { erro(x); } }));

  // ---- como funciona, em cada modo
  const comoChat = h("div.card",
    h("h3", "Como estudar com a IA gratuita"),
    h("ol.passos-ia",
      h("li", "Resolva as questões no Summa: simulado, treino, ranqueada, revisão."),
      h("li", "Depois de responder, toque em ", h("b", "Estudar com a IA"), ". O Summa copia uma aula completa daquela questão."),
      h("li", "Abra o ", h("b", "ChatGPT"), ", o ", h("b", "Gemini"), " ou o ", h("b", "Claude"), " (a conta grátis basta), cole com ", h("b", "Ctrl+V"), " e envie. A IA explica do zero, em partes, e passa questões parecidas."),
      h("li", "Aulas prontas: na tela ", h("b", "Aulas"), ", ", h("b", "Abrir"), " mostra a aula; ", h("b", "Continuar com a IA"), " copia o texto dela para você revisar e treinar com a IA."),
      h("li", "Discursiva e redação: copie o prompt de correção, cole na IA e cole a resposta dela de volta no Summa.")),
    h("p.mudo", { style: { fontSize: "12.5px", margin: "12px 0 0" } },
      "Gerar questões novas e cadastrar um concurso novo pedem o Claude Code. Com a IA gratuita você usa todas as questões e aulas que já vêm no Summa."));

  const comoCode = h("div.card",
    h("h3", "Como o Claude Code trabalha com o Summa"),
    h("ol.passos-ia",
      h("li", "Abra o ", h("b", "Claude Code"), " dentro da pasta do atleta. Ela já tem um ", h("span.mono", "CLAUDE.md"), " explicando tudo e 5 habilidades prontas."),
      h("li", "A IA lê o seu desempenho com ", h("span.mono", "summa desempenho"), " e decide o que você estuda."),
      h("li", "Questões, simulados, specs de concurso e correções entram como ", h("span.mono", ".json"), " em ", h("span.mono", "entrada/"), ": o Summa importa sozinho (a cada 5 s)."),
      h("li", "Aulas visuais (HTML, animações, simulações) ficam em ", h("span.mono", "aulas/"), "."),
      h("li", "Você só executa: resolve questões, revisa, faz simulado.")));

  // ---- treinador
  const treinador = h("div.card",
    h("h3", "Pedir ao treinador"),
    modo === "chat"
      ? h("p.mudo", "Copia o seu desempenho no concurso ativo (domínio por disciplina, onde o estudo rende mais, erros recentes) e pede à IA o plano de hoje e até a prova, explicado para iniciante.")
      : h("p.mudo", "Copia o pedido para o Claude Code: ele roda o relatório de desempenho, monta o plano de hoje e gera questões inéditas onde faltar."),
    conc
      ? h("button.btn.prim", { on: { click: () => copiarParaIa("prompt_treinador", { usuario: S.usuario.id, concurso: conc }) } }, icone("copiar"), modo === "chat" ? "Copiar pedido com o meu desempenho" : "Copiar pedido")
      : h("div.mudo", "Escolha um concurso no topo primeiro."));

  const gerarTxt = `Gere 30 questões inéditas para o Summa, concurso ${conc || "<concurso>"}, nos 3 assuntos de maior valor_estudo do meu desempenho (summa desempenho --usuario ${S.usuario.id} --concurso ${conc || "<concurso>"}). Estilo e nível da banca (nunca fácil), comentário que ensina para iniciante (siglas explicadas), resolução verificada em duas passagens. Siga FORMATOS.md e salve em entrada/.`;
  const gerar = h("div.card", h("h3", "Pedir questões inéditas"), h("pre.mono", PRE, gerarTxt),
    h("button.btn.prim", { on: { click: () => copiar(gerarTxt, IAS.code.aviso) } }, icone("copiar"), "Copiar pedido"));

  // ---- pasta, importar, linha de comando
  const cardPasta = h("div.card",
    h("h3", "Pasta do atleta"),
    h("div.mono", { style: { fontSize: "12.5px", wordBreak: "break-all", marginBottom: "10px" } }, pasta),
    h("div.linha", { style: { flexWrap: "wrap" } },
      nativo.temApp ? h("button.btn", { on: { click: () => nativo.abrir(pasta) } }, icone("pasta"), "Abrir no Explorer") : null,
      h("button.btn", { on: { click: () => copiar(pasta, "Caminho copiado.") } }, icone("copiar"), "Copiar caminho")),
    h("div.sep"),
    h("div.grade.g3", { style: { gap: "10px" } },
      h("div", h("div.kpi.p.num", num(e.questoes)), h("div.rotulo", "questões")),
      h("div", h("div.kpi.p.num", num(e.provas)), h("div.rotulo", "provas")),
      h("div", h("div.kpi.p.num", num(e.concursos)), h("div.rotulo", "concursos")),
      h("div", h("div.kpi.p.num", num(e.por_origem?.oficial || 0)), h("div.rotulo", "oficiais")),
      h("div", h("div.kpi.p.num", num(e.por_origem?.professor || 0)), h("div.rotulo", "de professor")),
      h("div", h("div.kpi.p.num", num(e.por_origem?.ia || 0)), h("div.rotulo", "feitas por IA"))),
    pacote);

  const importar = h("div.card",
    h("h3", "Importar"),
    h("div.linha", { style: { flexWrap: "wrap" } },
      h("button.btn", { on: { click: async () => {
        const f = await nativo.escolherArquivo();
        if (!f) return;
        try { const r = await api("importar_arquivo", { caminho: f }); mostrar(r); } catch (x) { erro(x); }
      } } }, icone("pasta"), "Importar arquivo .json"),
      h("button.btn", { on: { click: async () => { try { const r = await api("processar_entrada"); toast(r.length ? `${r.length} arquivo(s) processado(s)` : "Nada novo em entrada/"); } catch (x) { erro(x); } } } }, "Processar entrada/ agora")),
    h("div.sep"),
    h("div.rotulo", { style: { marginBottom: "6px" } }, "Banco do site Órbita (site/dados)"),
    caminhoOrbita,
    h("button.btn", { style: { marginTop: "8px" }, on: { click: async () => {
      try { local.gravar("caminhoOrbita", caminhoOrbita.value.trim()); toast("Importando… (alguns segundos)"); const r = await api("importar_orbita", { caminho: caminhoOrbita.value.trim() }); mostrar(r); await recarregarEstado(); atualizarTopo(); } catch (x) { erro(x); }
    } } }, "Importar / atualizar do Órbita"),
    resultado);

  const cli = h("div.card",
    h("h3", "Linha de comando (para a IA)"),
    h("pre.mono", { style: { fontSize: "12px", color: "var(--texto-2)", whiteSpace: "pre-wrap", margin: 0 } },
      "summa info\nsumma concursos\nsumma spec <concurso>\nsumma desempenho --usuario N --concurso X\nsumma importar <arquivo.json>\nsumma validar <arquivo.json>\nsumma prompt-estudo <questao> --usuario N\nsumma pacote-inicial [--trazer]\nsumma esquema\nsumma ajuda"),
    h("div.mudo", { style: { fontSize: "12px", marginTop: "8px" } }, "O summa.exe fica na pasta do atleta (o app copia). Formatos completos: FORMATOS.md na pasta do atleta."));

  if (modo === "chat") {
    el.append(
      h("div.grade.g2", escolha, comoChat),
      h("div.grade.g2", { style: { marginTop: "16px" } }, treinador, cardPasta),
      h("div.grade.g2", { style: { marginTop: "16px" } }, importar));
  } else {
    el.append(
      h("div.grade.g2", escolha, comoCode),
      h("div.grade.g2", { style: { marginTop: "16px" } }, treinador, gerar),
      h("div.grade.g2", { style: { marginTop: "16px" } }, cardPasta, importar),
      h("div.grade.g2", { style: { marginTop: "16px" } }, cli));
  }

  // ---- pacote do Summa (D-039): quem já tinha banco traz o que veio de novo com o programa
  api("semente").then((s) => {
    if (!s.disponivel) return;
    const f = s.faltando || {};
    const falta = (f.questoes || 0) + (f.provas || 0) + (f.aulas || 0) + (f.concursos || 0) + (f.dificuldades || 0);
    const linha = `${num(s.questoes)} questões · ${num(s.provas)} provas · ${num(s.concursos)} concursos · ${num(s.aulas)} aulas`;
    if (!falta) {
      limpar(pacote, h("div.sep"), h("div.mudo", { style: { fontSize: "12.5px" } }, `Pacote do Summa ${s.programa || ""}: ${linha}. Tudo já está na sua pasta.`));
      return;
    }
    const partes = [f.questoes && `${num(f.questoes)} questões`, f.provas && `${num(f.provas)} provas`, f.concursos && `${num(f.concursos)} concursos`, f.aulas && `${num(f.aulas)} aulas`, f.dificuldades && `${num(f.dificuldades)} dificuldades classificadas`].filter(Boolean).join(", ");
    limpar(pacote, h("div.sep"),
      h("div.rotulo", "Pacote do Summa"),
      h("p.mudo", { style: { margin: "4px 0 10px", fontSize: "13px" } }, `O programa veio com ${linha}. Faltam na sua pasta: ${partes}. Trazer só acrescenta: nada seu é apagado nem muda.`),
      h("button.btn.prim", { on: { click: async (ev) => {
        ev.target.disabled = true;
        try {
          const r = await api("mesclar_semente");
          toast(`Trazido: ${num(r.questoes || 0)} questões, ${num(r.provas || 0)} provas, ${num(r.arquivos?.aulas || 0)} aulas${r.dificuldades ? `, ${num(r.dificuldades)} dificuldades` : ""}.`);
          await recarregarEstado(); atualizarTopo(); redesenhar();
        } catch (x) { erro(x); ev.target.disabled = false; }
      } } }, "Trazer o que falta"));
  }).catch(() => {});

  function mostrar(r) {
    limpar(resultado, h("div", { style: { marginTop: "10px" } },
      h("div.chip.certo", `${r.questoes_novas} novas · ${r.questoes_atualizadas} atualizadas · ${r.provas} provas · ${r.concursos} concursos${r.dificuldades ? ` · ${r.dificuldades} dificuldades` : ""}`),
      r.erros?.length ? h("div.erro-caixa", { style: { marginTop: "8px", maxHeight: "160px", overflow: "auto" } }, r.erros.slice(0, 30).join("\n")) : null));
  }
}
