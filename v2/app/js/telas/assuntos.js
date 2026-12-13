// Assuntos: o edital inteiro como mapa. Chance por assunto (com a incerteza), peso na prova,
// treino feito, pendências e questões inéditas que restam. Daqui sai o único desvio do tutor:
// "Foco numa matéria". Assunto com pouca questão? Peça mais à sua IA.

import { h, limpar, icone, num, pct, copiar, podeCompartilhar, compartilhar } from "../ui/base.js";
import { barrinha, COR } from "../ui/graficos.js";
import { loja, exame, ctx } from "../loja.js";
import { pAssunto, sdAssunto } from "../motor/medida.js";
import { praticaAssunto, assuntoDoItem, serveAoExame } from "../motor/tutor.js";
import { poolDe } from "../motor/replay.js";
import { promptGerarQuestoes } from "../dados/prompts.js";
import { ir } from "../app.js";

const abertas = new Set();

export default function telaAssuntos(raiz) {
  const desenhar = () => {
    const ex = exame();
    if (!ex) return;
    const s = loja.s, t = Date.now(), c = ctx(), pool = poolDe(loja.conteudo, ex), cat = loja.conteudo.catalogo;
    const pend = new Map();
    for (const [id, st] of s.mem) {
      if (!st.pend || !serveAoExame(c, id)) continue; // a de outra banca dorme: não conta aqui
      const q = cat[loja.conteudo.porId.get(id)];
      const A = q && assuntoDoItem(ex, q);
      if (A) pend.set(A.id, (pend.get(A.id) || 0) + 1);
    }
    const ineditas = (A) => {
      const p = pool.get(A.id);
      let n = 0;
      if (p) for (const lista of [p.proprias, p.banca, p.reserva]) for (const i of lista) if (!s.visto.has(cat[i].id) && !s.contestadas.has(cat[i].id)) n++;
      return n;
    };

    const discs = ex.disc.map((D) => {
      const linhas = D.assuntos.slice().sort((a, b) => b.esperadas - a.esperadas).map((A) => {
        const p = pAssunto(s.est, ex, A, t), sd = sdAssunto(s.est, A, t), pr = praticaAssunto(c, A), ni = ineditas(A), pe = pend.get(A.id) || 0;
        return h("div.assunto",
          h("span", A.nome),
          barrinha(p, { cor: sd > 0.6 ? "#4E8FCB88" : COR.linha, titulo: `chance ${pct(p)} (incerteza ${sd > 0.6 ? "alta" : sd > 0.35 ? "média" : "baixa"})` }),
          h("span.num.pequeno", { style: { textAlign: "right" } }, pct(p)),
          h("span.meta",
            `${num(A.esperadas, 1)} questões esperadas · ${pr.n < 1 ? "sem treino" : `treino ${num(pr.n)}`}${pe ? ` · ${pe} pendência${pe > 1 ? "s" : ""}` : ""} · ${ni} inéditas`,
            ni < 15 ? h("button.botao.fantasma.pequeno", { style: { marginLeft: "6px", minHeight: "24px", padding: "0 8px" }, title: "Copia um pedido de questões novas para a sua IA",
              on: { click: (e) => { e.stopPropagation(); pedirQuestoes(ex, A, p); } } }, icone("ia"), "pedir à IA") : null));
      });
      const w = D.assuntos.reduce((a, A) => a + A.p, 0) || 1;
      const pm = D.assuntos.reduce((a, A) => a + A.p * pAssunto(s.est, ex, A, t), 0) / w;
      const pd = loja.previsao?.hoje.porDisc.find((x) => x.id === D.id);
      const det = h("details.cartao.disciplina", { open: abertas.has(D.id) },
        h("summary", h("span.nome", D.nome), h("span.mudo.pequeno", `${D.n} questões · peso ${num(D.peso, 1)}`),
          pd && pd.max > 0 ? h("span.pts", { title: "pontos esperados nesta disciplina / máximo; a diferença são os pontos ainda na mesa" }, h("b", num(pd.media, 1)), ` / ${num(pd.max, 1)} pts`) : null,
          h("span", { style: { width: "90px" } }, barrinha(pm, { cor: COR.linha })), h("span.num.pequeno", { style: { width: "42px", textAlign: "right" } }, pct(pm))),
        h("div.linha", { style: { margin: "12px 0 4px" } },
          h("button.botao.pequeno", { on: { click: () => ir(`#/treino?foco=${encodeURIComponent(D.id)}`) } }, icone("foco"), "Foco nesta matéria"),
          h("span.mudo.minimo", "O tutor continua escolhendo, só que dentro desta matéria.")),
        linhas);
      det.addEventListener("toggle", () => (det.open ? abertas.add(D.id) : abertas.delete(D.id)));
      return det;
    });

    limpar(raiz, h("div.pagina",
      h("div.cabeca", h("div", h("div.rotulo-topo", "Mapa do edital"), h("h1", "Assuntos"),
        h("div.sub", "Pontos esperados por disciplina e a chance de acertar uma questão típica de cada assunto. Barra clara = medida ainda incerta."))),
      discs));
  };
  desenhar();
  return { atualizar: desenhar };
}

function pedirQuestoes(ex, A, p) {
  const texto = promptGerarQuestoes({ exame: ex, A, n: 10, banca: ex.banca, tipo: ex.disc[A.d].tipo, nivelPct: Math.round(p * 100) });
  const fim = () => ir("#/ajustes?colar=1");
  if (podeCompartilhar()) compartilhar(texto).then(fim);
  else copiar(texto, "Pedido copiado. Quando a IA responder, cole em Ajustes → Questões da sua IA.");
}
