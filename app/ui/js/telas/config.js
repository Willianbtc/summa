// CONFIGURAÇÕES — usuários, concursos e data da prova, pasta, sobre.
import { api, h, icone, num, data, erro, toast, nativo, local, confirmarDigitando } from "../lib/base.js";
import { S, recarregarEstado, atualizarTopo, ir, iniciar } from "../app.js";

export async function render(el) {
  const st = await recarregarEstado();
  const concursos = st.concursos || [];

  const linhasConc = concursos.map((c) => {
    const d = h("input", { type: "date", value: c.data_prova || "" });
    return h("tr",
      h("td", h("div", { style: { fontWeight: 600 } }, c.curto || c.nome), h("div.mudo", { style: { fontSize: "12px" } }, [c.banca, c.cargo].filter(Boolean).join(" · "))),
      h("td.num", num(c.questoes)), h("td.num", num(c.provas)),
      h("td", d),
      h("td", h("button.btn.peq", { on: { click: async () => {
        try { await api("definir_data_prova", { concurso: c.id, data: d.value || null }); toast(d.value ? "Data da prova salva" : "Sem data: o Summa usa uma data fictícia conservadora"); S.painel = null; atualizarTopo(); } catch (e) { erro(e); }
      } } }, "Salvar")));
  });

  const nomeNovo = h("input", { type: "text", placeholder: "Nome", maxlength: 40 });

  // D-034: apagar de verdade, com o nome digitado (não tem "desfazer" no app)
  async function apagarUsuario(u) {
    const ok = await confirmarDigitando(`Apagar o usuário ${u.nome}?`,
      `Apaga para sempre tudo o que é de ${u.nome}: partidas, respostas, rating, revisão, cadernos, marcações e o relatório da IA. As questões e as aulas ficam (são de todos). Não dá para desfazer pelo app; por segurança, uma cópia do banco vai para a pasta backups e some sozinha no rodízio de 14 cópias.`,
      u.nome, "Apagar para sempre");
    if (!ok) return;
    try {
      await api("apagar_usuario", { usuario: u.id, confirmacao: u.nome });
      toast(`Usuário ${u.nome} apagado`);
      if (u.id === S.usuario.id) iniciar(); else ir("config");
    } catch (e) { erro(e); }
  }
  const meuNome = h("input", { type: "text", value: S.usuario.nome, maxlength: 40 });
  // D-043: questões de outros concursos da mesma banca, nos assuntos do seu edital
  const meu = (st.usuarios || []).find((u) => u.id === S.usuario.id) || S.usuario;
  const poolLigado = meu.config?.pool_banca !== false;

  el.append(
    h("div.card",
      h("h3", "Concursos e data da prova"),
      h("table.tabela", h("tr", h("th", "Concurso"), h("th", "Questões"), h("th", "Provas"), h("th", "Data da prova"), h("th", "")), linhasConc),
      h("p.mudo", { style: { fontSize: "12.5px", marginBottom: 0 } }, "Sem data oficial, o Summa planeja com uma data fictícia ", h("b", "conservadora"), ": 90 dias depois de você escolher o concurso, e nunca menos de 45 dias à frente. Supor pouco tempo obriga a revisar e simular cedo; supor muito tempo deixa você despreparado se o edital sair de repente.")),
    h("div.grade.g2", { style: { marginTop: "16px" } },
      h("div.card",
        h("h3", "Usuários"),
        h("table.tabela", (st.usuarios || []).map((u) => h("tr", h("td", { style: { width: "40px" } }, h("div.avatar", { style: { background: u.cor || "#D9A441", width: "28px", height: "28px", fontSize: "12px" } }, u.nome[0].toUpperCase())), h("td", u.nome, u.id === S.usuario.id ? h("span.chip.ouro", { style: { marginLeft: "8px" } }, "você") : null), h("td.mudo.num", "desde " + data(u.criado)),
          h("td", { style: { textAlign: "right" } }, h("button.btn.peq.fantasma", { title: "Apagar este usuário e tudo o que é dele", style: { color: "var(--errado)" }, on: { click: () => apagarUsuario(u) } }, "Apagar"))))),
        h("div.linha", { style: { marginTop: "12px" } }, meuNome, h("button.btn", { on: { click: async () => { await api("renomear_usuario", { usuario: S.usuario.id, nome: meuNome.value }); toast("Nome salvo"); } } }, "Renomear")),
        h("div.linha", { style: { marginTop: "8px" } }, nomeNovo, h("button.btn", { on: { click: async () => {
          if (!nomeNovo.value.trim()) return;
          try { await api("criar_usuario", { nome: nomeNovo.value.trim(), cor: ["#5BA7E8", "#3DBE84", "#B07BF0", "#F06B54"][(st.usuarios || []).length % 4] }); toast("Usuário criado"); ir("config"); } catch (e) { erro(e); }
        } } }, "Novo usuário")),
        h("label.linha", { style: { marginTop: "12px", fontSize: "13px", color: "var(--texto-2)" } },
          h("input", { type: "checkbox", checked: local.ler("lembrar", true) === "sempre", on: { change: (e) => local.gravar("lembrar", e.target.checked ? "sempre" : false) } }),
          "Entrar direto com o último usuário (sem a tela de perfis)")),
      h("div.card",
        h("h3", "Questões da mesma banca"),
        h("label.linha", { style: { fontSize: "13.5px", alignItems: "flex-start", gap: "10px" } },
          h("input", { type: "checkbox", checked: poolLigado, style: { marginTop: "3px" }, on: { change: async (e) => {
            try {
              const r = await api("definir_pool_banca", { usuario: S.usuario.id, ligado: e.target.checked });
              S.usuario.config = { ...(S.usuario.config || {}), pool_banca: r.pool_banca };
              S.painel = null;
              toast(r.pool_banca ? "Ligado: questões da mesma banca entram no seu treino; as de outra banca, de reserva no Fluxo" : "Desligado: só as questões do seu concurso");
            } catch (err) { erro(err); }
          } } }),
          h("span", "Usar questões de outros concursos da mesma banca nos assuntos do meu edital",
            h("div.mudo", { style: { fontSize: "12.5px", marginTop: "4px", lineHeight: 1.55 } },
              "Exemplo: o seu concurso é da Cesgranrio e o banco tem uma prova do Banco do Brasil feita pela Cesgranrio. A questão de crase do BB entra na sua ranqueada, no simulado sob medida e na revisão, como se fosse do seu edital (a banca escreve do mesmo jeito). Questão de outra banca no mesmo assunto fica de reserva: só o Fluxo a usa, quando as da sua banca acabam naquele assunto. Assunto que não cai na sua prova fica de fora. O simulado de uma prova oficial nunca muda."))),
      ),
      h("div.card",
        h("h3", "Pasta do atleta"),
        h("div.mono", { style: { fontSize: "12.5px", wordBreak: "break-all" } }, st.pasta),
        h("div.linha", { style: { marginTop: "10px" } },
          h("button.btn", { on: { click: async () => {
            const p = await nativo.escolherPasta();
            if (!p) return;
            try { await api("escolher_pasta", { pasta: p }); location.reload(); } catch (e) { erro(e); }
          } } }, icone("pasta"), "Trocar de pasta")),
        h("div.sep"),
        h("h3", "Sobre"),
        h("p", { style: { color: "var(--texto-2)", margin: 0, lineHeight: 1.7 } },
          h("b", "Summa " + (st.versao || "")), " — treino por questões para concurso público. Código aberto (AGPL-3.0). ",
          "Concebido e dirigido por Willian Wallace. Motor em Rust: TRI + filtro de Kalman, rating justo, FSRS-6, Monte Carlo do edital."))));
}
