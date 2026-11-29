// IA E PASTA — a comissão técnica: como a IA do estudante conversa com o Summa.
import { api, h, icone, num, copiar, nativo, erro, toast, limpar, local } from "../lib/base.js";
import { S, recarregarEstado, atualizarTopo } from "../app.js";

export async function render(el) {
  const st = await recarregarEstado();
  const pasta = st.pasta;
  const e = st.estatisticas || {};
  const conc = S.concurso || "<concurso>";
  const treinador = `Abra o Claude Code nesta pasta e diga:\n\n"Seja meu treinador no Summa. Meu usuário é ${S.usuario.id} (${S.usuario.nome}) e o concurso é ${conc}. Rode summa desempenho, leia o relatório e me dê o plano de hoje. Se faltar questão inédita nos meus pontos fracos, gere um pacote em entrada/."`;
  const gerar = `Gere 30 questões inéditas para o Summa, concurso ${conc}, nos 3 assuntos de maior valor_estudo do meu desempenho (summa desempenho --usuario ${S.usuario.id} --concurso ${conc}). Estilo e nível da banca (nunca fácil), comentário que ensina, resolução verificada em duas passagens. Siga FORMATOS.md e salve em entrada/.`;
  const caminhoOrbita = h("input", { type: "text", style: { width: "100%" }, value: local.ler("caminhoOrbita", ""), placeholder: "…\\Orbita site\\site\\dados" });
  const resultado = h("div");

  el.append(
    h("div.grade.g2",
      h("div.card",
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
          h("div", h("div.kpi.p.num", num(e.por_origem?.ia || 0)), h("div.rotulo", "feitas por IA")))),
      h("div.card",
        h("h3", "Como a sua IA trabalha com o Summa"),
        h("ol", { style: { margin: 0, paddingLeft: "18px", lineHeight: 1.8, color: "var(--texto-2)" } },
          h("li", "Abra o ", h("b", "Claude Code"), " dentro da pasta do atleta. Ela já tem um ", h("span.mono", "CLAUDE.md"), " explicando tudo e 5 habilidades prontas."),
          h("li", "A IA lê o seu desempenho com ", h("span.mono", "summa desempenho"), " e decide o que você estuda."),
          h("li", "Questões, simulados, specs de concurso e correções entram como ", h("span.mono", ".json"), " em ", h("span.mono", "entrada/"), ": o Summa importa sozinho (a cada 5 s)."),
          h("li", "Aulas visuais (HTML, animações, simulações) ficam em ", h("span.mono", "aulas/"), "."),
          h("li", "Você só executa: resolve questões, revisa, faz simulado.")))),
    h("div.grade.g2", { style: { marginTop: "16px" } },
      h("div.card", h("h3", "Pedir ao treinador"), h("pre.mono", { style: { whiteSpace: "pre-wrap", fontSize: "12.5px", color: "var(--texto-2)", margin: "0 0 10px" } }, treinador),
        h("button.btn.prim", { on: { click: () => copiar(treinador.split("\n\n")[1].replace(/^"|"$/g, "")) } }, icone("copiar"), "Copiar pedido")),
      h("div.card", h("h3", "Pedir questões inéditas"), h("pre.mono", { style: { whiteSpace: "pre-wrap", fontSize: "12.5px", color: "var(--texto-2)", margin: "0 0 10px" } }, gerar),
        h("button.btn.prim", { on: { click: () => copiar(gerar) } }, icone("copiar"), "Copiar pedido"))),
    h("div.grade.g2", { style: { marginTop: "16px" } },
      h("div.card",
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
        resultado),
      h("div.card",
        h("h3", "Linha de comando (para a IA)"),
        h("pre.mono", { style: { fontSize: "12px", color: "var(--texto-2)", whiteSpace: "pre-wrap", margin: 0 } },
          "summa info\nsumma concursos\nsumma spec <concurso>\nsumma desempenho --usuario N --concurso X\nsumma importar <arquivo.json>\nsumma validar <arquivo.json>\nsumma prompt-estudo <questao> --usuario N\nsumma esquema\nsumma ajuda"),
        h("div.mudo", { style: { fontSize: "12px", marginTop: "8px" } }, "O executável summa.exe fica na pasta de instalação do Summa. Formatos completos: FORMATOS.md na pasta do atleta."))));

  function mostrar(r) {
    limpar(resultado, h("div", { style: { marginTop: "10px" } },
      h("div.chip.certo", `${r.questoes_novas} novas · ${r.questoes_atualizadas} atualizadas · ${r.provas} provas · ${r.concursos} concursos`),
      r.erros?.length ? h("div.erro-caixa", { style: { marginTop: "8px", maxHeight: "160px", overflow: "auto" } }, r.erros.slice(0, 30).join("\n")) : null));
  }
}
