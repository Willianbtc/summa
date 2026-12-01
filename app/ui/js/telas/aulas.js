// AULAS — biblioteca das aulas que a IA cria em `aulas/` (HTML com animações e simulações),
// ligadas a questões, assuntos (taxonomia) e concursos pelo bloco de metadados summa-aula.
import { api, h, icone, data, dataHora, copiar, limpar, erro } from "../lib/base.js";
import { abrirAula, continuarAula, chipEstado, botaoResolverAula } from "../lib/aulas.js";
import { botaoTrocarIa } from "../lib/ia.js";
import { S } from "../app.js";

export async function render(el, params = {}) {
  const f = { usuario: S.usuario.id, concurso: null, taxon: null, questao: params.questao || null, texto: null, estado: null };
  const [todas, arvore] = await Promise.all([api("aulas", { filtro: { usuario: S.usuario.id } }), api("arvore_taxon").catch(() => [])]);

  // concursos: só os citados nas aulas (nome do banco quando houver)
  const nomesConc = new Map();
  for (const a of todas) for (const c of a.concursos) nomesConc.set(c.id, c.nome || c.id);
  for (const c of S.estado.concursos || []) if (nomesConc.has(c.id)) nomesConc.set(c.id, c.curto || c.nome || c.id);

  // assuntos: os nós da taxonomia que têm aula, com os ancestrais (árvore)
  const nos = new Map(arvore.map((n) => [n.id, n]));
  const contagem = new Map();
  for (const a of todas) {
    const ids = new Set();
    for (const t of a.taxons) {
      const partes = t.id.split(".");
      for (let i = 1; i <= partes.length; i++) ids.add(partes.slice(0, i).join("."));
    }
    for (const id of ids) contagem.set(id, (contagem.get(id) || 0) + 1);
  }
  const opcoesTaxon = [...contagem.keys()].sort().map((id) => {
    const nivel = id.split(".").length - 1;
    return [id, "   ".repeat(nivel) + (nos.get(id)?.nome || id) + ` (${contagem.get(id)})`];
  });

  const sel = (nome, opcoes, rotulo) => {
    const s = h("select", { on: { change: (e) => { f[nome] = e.target.value || null; buscar(); } } },
      h("option", { value: "" }, rotulo), opcoes.map(([v, t]) => h("option", { value: v }, t)));
    if (f[nome]) s.value = f[nome];
    return s;
  };
  const campo = (nome, ph, largura) => {
    const i = h("input", { type: "text", placeholder: ph, value: f[nome] || "", style: { width: largura } });
    let t;
    i.addEventListener("input", () => { clearTimeout(t); t = setTimeout(() => { f[nome] = i.value.trim() || null; buscar(); }, 250); });
    return i;
  };

  const filtros = h("div.card",
    h("div.linha", { style: { flexWrap: "wrap", gap: "8px" } },
      sel("concurso", [...nomesConc], "Todos os concursos"),
      sel("taxon", opcoesTaxon, "Todos os assuntos"),
      sel("estado", [["em-andamento", "Em andamento"], ["concluida", "Concluídas"], ["sem-vinculo", "Sem vínculo"]], "Qualquer estado"),
      campo("questao", "Id da questão", "190px"),
      campo("texto", "Buscar no título, resumo, assunto…", "260px")));
  const total = h("span.dir.mudo");
  const lista = h("div");
  const pedido = `Use a habilidade summa-aula: me dê uma aula visual e interativa sobre o assunto em que estou mais fraco no Summa (summa desempenho --usuario ${S.usuario.id}), com uma simulação ou animação, e salve em aulas/ com o bloco de metadados summa-aula.`;

  el.append(filtros,
    h("div.card", { style: { marginTop: "16px" } }, h("h3", "Suas aulas", total), lista),
    h("div.card", { style: { marginTop: "16px" } },
      h("h3", "Pedir uma aula"),
      h("p.mudo", { style: { margin: "0 0 10px" } }, pedido),
      h("button.btn.prim", { on: { click: () => copiar(pedido) } }, icone("copiar"), "Copiar pedido"),
      h("p.mudo", { style: { fontSize: "12.5px", marginTop: "10px" } }, "Depois de responder uma questão, o botão \"Engenharia reversa com a IA\" copia uma aula sob medida dela. Se a questão já tiver aula, a IA continua a que existe em vez de refazer do zero.")));

  async function buscar() {
    try {
      const aulas = await api("aulas", { filtro: f });
      total.textContent = aulas.length === todas.length ? `${todas.length} em aulas/` : `${aulas.length} de ${todas.length}`;
      limpar(lista, aulas.length ? h("table.tabela", aulas.map(linha))
        : h("div.vazio", todas.length ? "Nenhuma aula com estes filtros." : "Nenhuma aula ainda. Peça uma à sua IA (abaixo): ela cria um HTML interativo em aulas/ e ele aparece aqui."));
    } catch (e) { erro(e); }
  }

  function linha(a) {
    const quando = a.atualizada || a.criada;
    const dia = quando && /^\d{4}-\d{2}-\d{2}$/.test(quando) ? data(new Date(quando + "T12:00:00").getTime()) : dataHora(a.modificado);
    return h("tr",
      h("td", { style: { width: "58%" } },
        h("div", { style: { fontWeight: 600 } }, a.titulo),
        a.resumo ? h("div.mudo", { style: { fontSize: "12.5px", marginTop: "2px" } }, a.resumo) : null,
        a.continuacao && a.estado !== "concluida" ? h("div.mudo", { style: { fontSize: "12px", marginTop: "2px" } }, "Falta: " + a.continuacao) : null,
        // D-042: o treino da aula não mexe no rating; o progresso dele aparece aqui
        a.treino ? h("div", { style: { fontSize: "12.5px", marginTop: "4px" },
          title: "Treino da aula: não conta no rating, porque o método foi ensinado logo antes. O rating sobe quando você acerta, dias depois, questões novas do mesmo assunto." },
          h("b", "Treino: "), `${a.treino.respondidas} de ${a.treino.total} respondidas, ${a.treino.certas} ${a.treino.certas === 1 ? "certa" : "certas"}`,
          h("span.mudo", " · fora do rating")) : null,
        h("div.linha", { style: { flexWrap: "wrap", gap: "6px", marginTop: "6px" } },
          a.concursos.map((c) => h("span.chip.ouro", nomesConc.get(c.id) || c.id)),
          a.taxons.map((t) => h("span.chip", { title: (t.caminho || []).join(" › ") || t.id }, t.caminho?.length ? t.caminho.slice(-1)[0] : t.id)),
          a.questoes.map((q) => h("span.chip" + (q.existe ? "" : ".errado"),
            { title: !q.existe ? "Questão não está no banco" : q.respondida === false ? "Você ainda não respondeu: a aula revela o gabarito" : (q.assunto_nome || q.id) },
            q.id, q.respondida === false ? " · não respondida" : ""))),
        // o que falta desta aula, a um clique (some quando não falta nada)
        h("div", { style: { marginTop: "8px" } }, botaoResolverAula(a) || (a.questoes?.length ? h("span.mudo", { style: { fontSize: "12.5px" } }, "Todas as questões desta aula já foram respondidas.") : null))),
      h("td", chipEstado(a)),
      h("td.num.mudo", { title: "Arquivo modificado em " + dataHora(a.modificado) }, dia),
      h("td", { style: { textAlign: "right", whiteSpace: "nowrap" } },
        h("button.btn.peq.prim", { title: a.relativo, on: { click: () => abrirAula(a) } }, "Abrir"), " ",
        h("button.btn.peq", { title: "Copia um prompt para a IA reabrir esta aula, continuar de onde parou e atualizar os metadados", on: { click: () => continuarAula(a) } }, icone("copiar"), "Continuar com a IA"),
        // segunda linha: não alarga a tabela (a IA atual aparece aqui)
        h("div", { style: { marginTop: "4px" } }, botaoTrocarIa("prompt_aula", { arquivo: a.arquivo, usuario: S.usuario?.id }))));
  }

  buscar();
}
