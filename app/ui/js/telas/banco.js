// BANCO DE QUESTÕES — super filtro, treino com o filtro e cadernos.
import { api, h, icone, num, limpar, erro, toast, local } from "../lib/base.js";
import { semTex } from "../lib/mat.js";
import { S } from "../app.js";
import { iniciarSessao } from "./jogar.js";

export async function render(el) {
  const spec = S.concurso ? await api("spec", { concurso: S.concurso }).catch(() => null) : null;
  // ordem padrão: prioridade = a questão que mais aumenta a sua chance de aprovação primeiro
  const f = { concurso: S.concurso, usuario: S.usuario.id, limite: 40, offset: 0, ordem: local.ler("banco-ordem", "prioridade") };
  const sel = (nome, opcoes, rotulo) => {
    const s = h("select", { on: { change: (e) => { f[nome] = e.target.value || null; if (nome === "disciplina") { f.assunto = null; montarAssuntos(); } f.offset = 0; buscar(); } } },
      h("option", { value: "" }, rotulo), opcoes.map(([v, t]) => h("option", { value: v }, t)));
    return s;
  };
  const concursos = (S.estado.concursos || []).map((c) => [c.id, c.curto || c.nome]);
  const selConcurso = sel("concurso", concursos, "Todos os concursos");
  selConcurso.value = S.concurso || "";
  const selDisc = sel("disciplina", (spec?.disciplinas || []).map((d) => [d.id, d.nome]), "Todas as disciplinas");
  const caixaAssunto = h("span");
  function montarAssuntos() {
    const d = (spec?.disciplinas || []).find((x) => x.id === f.disciplina);
    limpar(caixaAssunto, sel("assunto", (d?.assuntos || []).map((a) => [a.id, a.nome]), "Todos os assuntos"));
  }
  montarAssuntos();
  const busca = h("input", { type: "text", placeholder: "Buscar no enunciado…", style: { width: "240px" } });
  let t;
  busca.addEventListener("input", () => { clearTimeout(t); t = setTimeout(() => { f.texto = busca.value.trim() || null; f.offset = 0; buscar(); }, 300); });

  const selOrdem = h("select", { title: "Prioridade: da questão que mais aumenta a sua chance de aprovação (incidência da banca, seu domínio, dificuldade certa, inéditas) para a que menos",
    on: { change: (e) => { f.ordem = e.target.value || null; local.gravar("banco-ordem", f.ordem); f.offset = 0; buscar(); } } },
    h("option", { value: "prioridade" }, "Ordem: prioridade"), h("option", { value: "" }, "Ordem: disciplina"));
  selOrdem.value = f.ordem || "";

  const filtros = h("div.card",
    h("div.linha", { style: { flexWrap: "wrap", gap: "8px" } },
      selConcurso, selDisc, caixaAssunto,
      sel("origem", [["oficial", "Oficiais"], ["professor", "De professor"], ["ia", "Feitas por IA"], ["adaptada", "Adaptadas"]], "Qualquer origem"),
      sel("tipo", [["me", "Múltipla escolha"], ["ce", "Certo/Errado"], ["disc", "Discursiva"], ["red", "Redação"]], "Qualquer tipo"),
      sel("dificuldade", [["fácil", "Fácil"], ["média", "Média"], ["difícil", "Difícil"]], "Qualquer dificuldade"),
      sel("estado", [["nao-resolvidas", "Não resolvidas"], ["erradas", "Que errei"], ["acertadas", "Que acertei"], ["marcadas", "Marcadas"]], "Todas"),
      selOrdem,
      busca));
  const total = h("span.mudo.num");
  const lista = h("div");
  const pag = h("div.linha", { style: { justifyContent: "center", marginTop: "12px" } });
  const acoes = h("div.linha",
    total, h("div", { style: { flex: 1 } }),
    h("button.btn", { on: { click: salvarCaderno } }, icone("caderno"), "Salvar como caderno"),
    h("button.btn.prim", { title: "Na ordem de prioridade do algoritmo (a mesma da lista abaixo). Pare quando quiser, até depois de 1 questão.", on: { click: () => iniciarSessao({ modo: "treino", concurso: f.concurso, quantidade: 100, filtro: limpo() }) } }, icone("jogar"), "Treinar, uma por vez"));
  const cadernos = h("div.card", { style: { marginTop: "16px" } });

  el.append(filtros, h("div.card", { style: { marginTop: "16px" } }, acoes, h("div.sep"), lista, pag), cadernos);

  function limpo() {
    const o = {};
    for (const [k, v] of Object.entries(f)) if (v != null && v !== "" && !["limite", "offset", "usuario", "ordem"].includes(k)) o[k] = v;
    return o;
  }

  async function buscar() {
    try {
      const r = await api("buscar", { filtro: f });
      total.textContent = `${num(r.total)} questões`;
      limpar(lista, r.itens.length ? h("table.tabela", r.itens.map((q) => h("tr",
        h("td", { style: { width: "64%" } }, h("div", { style: { fontSize: "13.5px" } }, semTex(q.trecho.replace(/\[\[img:[^\]]+\]\]/g, "[figura] ").replace(/\*\*/g, "")).slice(0, 200) + (q.trecho.length >= 200 ? "…" : "")),
          h("div.mudo", { style: { fontSize: "11.5px", marginTop: "2px" } }, [q.prioridade ? "#" + q.prioridade : null, q.banca, q.ano, q.assunto, q.id].filter(Boolean).join(" · "))),
        h("td", h("span.chip", { oficial: "Oficial", professor: "Professor", ia: "IA", adaptada: "Adaptada" }[q.origem] || q.origem || "—")),
        h("td", h("span.chip", q.tipo.toUpperCase())),
        h("td", h("span.chip", q.dificuldade || "—")))) ) : h("div.vazio", "Nenhuma questão com esses filtros."));
      limpar(pag,
        h("button.btn.peq", { disabled: f.offset === 0, on: { click: () => { f.offset = Math.max(0, f.offset - f.limite); buscar(); } } }, "Anteriores"),
        h("span.mudo.num", `${num(f.offset + 1)}–${num(Math.min(r.total, f.offset + f.limite))}`),
        h("button.btn.peq", { disabled: f.offset + f.limite >= r.total, on: { click: () => { f.offset += f.limite; buscar(); } } }, "Próximas"));
    } catch (e) { erro(e); }
  }

  async function salvarCaderno() {
    const nome = prompt("Nome do caderno:");
    if (!nome) return;
    try {
      const r = await api("criar_caderno", { usuario: S.usuario.id, nome, filtro: limpo(), max: 300 });
      toast(`Caderno "${nome}" criado com ${r.questoes} questões`);
      montarCadernos();
    } catch (e) { erro(e); }
  }

  async function montarCadernos() {
    const cs = await api("cadernos", { usuario: S.usuario.id });
    limpar(cadernos, h("h3", "Seus cadernos"),
      cs.length ? h("table.tabela", cs.map((c) => h("tr", h("td", { style: { fontWeight: 600 } }, c.nome), h("td.num.mudo", `${c.resolvidas}/${c.questoes} resolvidas`),
        h("td", { style: { textAlign: "right" } }, h("button.btn.peq", { on: { click: () => iniciarSessao({ modo: "caderno", caderno: c.id, concurso: S.concurso }) } }, "Treinar"))))) : h("div.mudo", "Nenhum caderno ainda. Filtre e clique em \"Salvar como caderno\", ou adicione questões durante o treino."));
  }

  buscar();
  montarCadernos();
}
