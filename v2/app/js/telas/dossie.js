// Dossiê: tudo o que o Summa sabe de você, com a incerteza à vista. Previsão por dentro,
// disciplinas, evolução, calibração (o modelo acerta quando diz 70%?), ritmo, certeza,
// pendências e redação. E um botão que leva esse retrato para a sua IA treinadora.

import { h, limpar, icone, num, pct, chance, data, dataCurta, diaMes, diaParaMs, copiar, podeCompartilhar, compartilhar } from "../ui/base.js";
import { recordes } from "../ui/disputa.js";
import { histograma, linhaEvolucao, calibracao, barrinha, COR } from "../ui/graficos.js";
import { loja, exame, ctx } from "../loja.js";
import { auditoria, pAssunto } from "../motor/medida.js";
import { agenda } from "../motor/memoria.js";
import { minutosPorQuestao, dataDaProva } from "../motor/replay.js";
import { situacaoRitmo } from "../motor/regras.js";
import { NOME_FASE, fase, assuntoDoItem, serveAoExame } from "../motor/tutor.js";
import { promptTreinador } from "../dados/prompts.js";
import { DIA } from "../motor/num.js";

export default function telaDossie(raiz) {
  let vista = "hoje";
  const desenhar = () => {
    const ex = exame();
    if (!ex) return;
    const s = loja.s;
    const prev = loja.previsao;
    const t = Date.now();
    const blocos = [];

    blocos.push(h("div.cabeca", h("div", h("h1", "Dossiê"), h("div.sub", `${ex.nome} · ${num(s.respostas.length)} respostas`)),
      h("button.botao", { on: { click: () => levarParaIa(ex, prev) } }, icone("ia"), "Levar para a IA treinadora")));

    // ---------------------------------------------------------- previsão por dentro
    if (prev) {
      const p = vista === "dia" && prev.dia ? prev.dia : prev.hoje;
      const marcas = [
        { v: p.corte, nome: "corte", cor: COR.class },
        { v: p.imediatas, nome: "imediatas", cor: COR.imed, tracejado: true },
        { v: p.primeiro, nome: "1º", cor: COR.primeiro },
      ];
      blocos.push(h("div.cartao",
        h("div.linha.entre", h("h2", "A previsão por dentro"),
          prev.dia ? h("div.certeza-mini",
            h("button" + (vista === "hoje" ? ".sel" : ""), { on: { click: () => { vista = "hoje"; desenhar(); } } }, "Se fosse hoje"),
            h("button" + (vista === "dia" ? ".sel" : ""), { on: { click: () => { vista = "dia"; desenhar(); } } }, "No dia da prova")) : null),
        h("p.texto-2.pequeno", `${num(p.n)} provas sorteadas pelo edital: composição de cada disciplina, dificuldade das questões e da prova, sua habilidade dentro da incerteza e as regras da banca${ex.spec.redacao ? ", com a redação" : ""}.`),
        histograma(p, marcas),
        h("div.numeros",
          h("div.n", h("b", num(p.esperado, 1)), h("span", `pontos esperados (de ${num(p.max)})`)),
          h("div.n", h("b", `${num(p.quantis.p10)}–${num(p.quantis.p90)}`), h("span", "faixa de 80%")),
          h("div.n", h("b", chance(p.pClass)), h("span", "passar no corte")),
          h("div.n", h("b", chance(p.pImed)), h("span", "vagas imediatas")),
          h("div.n", h("b.ouro", chance(p.p1)), h("span", "1º lugar")),
          h("div.n", h("b" + (p.pElim > 0.2 ? ".errado" : ""), chance(p.pElim)), h("span", "eliminado"))),
        p.elimPor.length && p.pElim >= 0.01 ? h("div", h("div.mudo.pequeno", "O que elimina (pode somar mais de um):"),
          h("ul.pequeno", { style: { margin: "6px 0 0", paddingLeft: "18px" } }, p.elimPor.slice(0, 5).map((x) => h("li", `${x.motivo}: ${chance(x.p)}`)))) : null,
        p.redacao ? h("p.pequeno.texto-2", { style: { marginTop: "10px" } },
          `Redação: ${p.redacao.medida ? `média ${num(p.redacao.media, 0)} de ${p.redacao.pontos} (${p.redacao.n} corrigida${p.redacao.n > 1 ? "s" : ""})` : `sem nenhuma corrigida, uso a média típica (${num(p.redacao.media, 0)} ± ${num(p.redacao.sd, 0)})`}; chance de passar do mínimo ${chance(p.redacao.pOk)}.`) : null,
        h("p.mudo.minimo", { style: { marginTop: "10px", marginBottom: 0 } },
          `Corte ${num(p.corte, 1)}, imediatas ${num(p.imediatas, 1)} e 1º ${num(p.primeiro, 1)} são estimativas da spec (com incerteza sorteada em cada prova). ${ex.spec.classificacao?.fonte || ""}`)));
    } else {
      blocos.push(h("div.cartao", h("div.linha", h("div.girando"), h("span.mudo", "Calculando a previsão…"))));
    }

    // ---------------------------------------------------------- disciplinas
    const valor = new Map((prev?.valor || []).map((x) => [x.id, x.valor]));
    const vMax = Math.max(1e-12, ...valor.values());
    const respPorDisc = new Map();
    for (const r of s.respostas) {
      const q = loja.conteudo.catalogo[r.i];
      const A = q ? assuntoDoItem(ex, q) : null; // questão de outro concurso conta no assunto equivalente
      const d = A ? ex.disc[A.d].id : null;
      if (d) respPorDisc.set(d, (respPorDisc.get(d) || 0) + 1);
    }
    blocos.push(h("div.cartao", h("h2", "Por disciplina"),
      h("div.rolagem-x", h("table.tabela-dados",
        h("tr", h("th", "Disciplina"), h("th.n", "Pontos esperados"), h("th.n", "Chance média"), h("th", "Prioridade agora"), h("th.n", "Respostas")),
        ex.disc.map((D) => {
          const pd = prev?.hoje.porDisc.find((x) => x.id === D.id);
          const w = D.assuntos.reduce((a, A) => a + A.p, 0) || 1;
          const pm = D.assuntos.reduce((a, A) => a + A.p * pAssunto(s.est, ex, A, t), 0) / w;
          const v = valor.get(D.id);
          return h("tr",
            h("td", D.nome, h("div.mudo.minimo", `${D.n} questões · peso ${num(D.peso, 1)}`)),
            h("td.n", pd ? `${num(pd.media, 1)} / ${num(pd.max, 1)}` : "–"),
            h("td.n", pct(pm)),
            h("td", { style: { minWidth: "110px" } }, v != null ? barrinha(v / vMax, { cor: COR.linha, titulo: "valor de um ponto a mais nesta disciplina para a sua chance" }) : h("span.mudo", "–")),
            h("td.n", String(respPorDisc.get(D.id) || 0)));
        }))),
      h("p.mudo.minimo", { style: { marginTop: "10px", marginBottom: 0 } }, "Prioridade = quanto um ponto a mais nesta disciplina aumenta a sua chance (perto de um mínimo eliminatório ou do corte, vale mais). O tutor já usa isso para escolher as questões.")));

    // ---------------------------------------------------------- evolução
    const pts = [...s.dias.entries()].filter(([, d]) => d.esperado != null).sort((a, b) => a[0] - b[0]).map(([d, x]) => ({ t: diaParaMs(d), v: x.esperado, n: x.n }));
    blocos.push(h("div.cartao", h("h2", "Evolução"),
      h("p.mudo.pequeno", "Pontos esperados na prova ao fim de cada dia de treino (pela medida, sem sorteio)."),
      linhaEvolucao(pts, prev ? [{ v: prev.hoje.corte, nome: "corte", cor: COR.class }, { v: prev.hoje.primeiro, nome: "1º", cor: COR.primeiro }] : [], { max: ex.max })));

    // ---------------------------------------------------------- recordes (marcas que não se perdem)
    const rec = recordes(s, ex.id);
    blocos.push(h("div.cartao", h("h2", icone("trofeu"), "Recordes"),
      h("div.recordes",
        h("div.recorde.ouro", h("b", rec.medida ? num(rec.medida.v, 1) : "–"),
          h("span", rec.medida ? `maior nota esperada (medida), em ${dataCurta(rec.medida.t)}` : "maior nota esperada: aparece depois do primeiro dia de treino")),
        h("div.recorde", h("b", rec.completo ? num(rec.completo.v, 1) : "–"),
          h("span", rec.completo ? `melhor prova completa (de ${num(rec.completo.max)}), em ${dataCurta(rec.completo.t)}` : "melhor prova completa: nenhuma ainda")),
        h("div.recorde", h("b", rec.mini ? pct(rec.mini.v) : "–"),
          h("span", rec.mini ? `melhor mini simulado (aproveitamento), em ${dataCurta(rec.mini.t)}` : "melhor mini simulado: nenhum ainda")),
        h("div.recorde", h("b", num(rec.dias)), h("span", rec.dias === 1 ? "dia com treino" : "dias com treino"))),
      h("p.mudo.minimo", { style: { marginTop: "10px", marginBottom: 0 } }, "Recorde não se perde: nada aqui zera se você parar um dia. A nota esperada é a da medida, para este concurso.")));

    // ---------------------------------------------------------- calibração e certeza
    const au = auditoria(s.est);
    const porCerteza = { sei: [0, 0], acho: [0, 0], chutei: [0, 0] };
    for (const r of s.respostas) {
      if (!r.inedita || r.branco || r.ajuda || !r.modelo) continue;
      const k = r.rapido ? "chutei" : r.certeza;
      if (porCerteza[k]) { porCerteza[k][0]++; porCerteza[k][1] += r.y; }
    }
    const cal = prev?.calib;
    blocos.push(h("div.grade",
      h("div.cartao", h("h2", "O modelo acerta?"),
        au.n >= 30
          ? [h("p.texto-2.pequeno", `Em ${num(au.n)} questões inéditas, comparei a chance que eu previa antes de você responder com o que aconteceu. Pontos perto da diagonal = previsão honesta.`),
             calibracao(au.faixas),
             h("p.mudo.minimo", `Erro quadrático (Brier) ${num(au.brier, 3)} contra ${num(au.base, 3)} de quem só usasse a sua taxa média: ${au.ganho > 0 ? `${pct(au.ganho)} melhor` : "ainda sem ganho (poucos dados)"}.`)]
          : h("p.mudo.pequeno", `A auditoria aparece com 30 questões inéditas respondidas (agora: ${au.n || 0}).`)),
      h("div.cartao", h("h2", "Sua certeza vale quanto?"),
        h("table.tabela-dados", h("tr", h("th", "Quando você diz"), h("th.n", "Respostas"), h("th.n", "Acerto")),
          [["sei", "Sei"], ["acho", "Acho"], ["chutei", "Chutei"]].map(([k, n]) => h("tr", h("td", n), h("td.n", String(porCerteza[k][0])), h("td.n", porCerteza[k][0] ? pct(porCerteza[k][1] / porCerteza[k][0]) : "–")))),
        h("p.mudo.minimo", { style: { marginTop: "10px" } }, "Um “Sei” que acerta menos de 90% é conceito trocado: essas viram as pendências mais urgentes. Respostas mais rápidas que a leitura contam como chute."),
        cal && ex.pontuacao.errada < 0 ? h("div.aviso-honesto", icone("info"), h("div",
          `Certo/errado com desconto: marque só quando a sua chance passar de ${pct(cal.equilibrio)}. `,
          cal.medida ? cal.niveis.filter((x) => !x.responder).map((x) => `No “${x.nivel}”, deixe em branco (acerta ${pct(x.acerto)}).`).join(" ") || "Pelos seus números, vale marcar em todos os níveis." : `A recomendação por nível fica sua com ${30} itens certo/errado inéditos (agora: ${cal.n}).`)) : null)));

    // ---------------------------------------------------------- ritmo e pendências
    const raizes = [...s.ritmo.entries()].filter(([, r]) => r.n >= 3).sort((a, b) => b[1].n - a[1].n).slice(0, 8);
    const passoS = ex.passo ? ex.passo * 60 : null;
    const c = ctx();
    const ag = agenda(s.mem, t, 7, (id) => serveAoExame(c, id));
    const outras = agenda(s.mem, t, 7, (id) => !serveAoExame(c, id)).abertas;
    blocos.push(h("div.grade",
      h("div.cartao", h("h2", "Ritmo"),
        passoS ? h("p.texto-2.pequeno", `A prova dá ${num(ex.passo, 1)} min por questão (já descontada a marcação do gabarito).`) : null,
        raizes.length ? h("table.tabela-dados", h("tr", h("th", "Área"), h("th.n", "Tempo típico"), h("th", "Situação")),
          raizes.map(([raiz, r]) => {
            const m = minutosPorQuestao(s, raiz);
            const sit = situacaoRitmo(m * 60, passoS, r.n);
            const nome = loja.conteudo.taxon.get(raiz)?.nome || raiz.split("/").pop();
            return h("tr", h("td", nome), h("td.n", `${num(m, 1)} min`),
              h("td", sit === "lento" ? h("span.aviso", "lento") : sit === "no-limite" ? h("span.texto-2", "no limite") : sit === "folga" ? h("span.certo", "com folga") : h("span.mudo", "–")));
          })) : h("p.mudo.pequeno", "Aparece depois de algumas respostas por área.")),
      h("div.cartao", h("h2", "Pendências"),
        h("p.texto-2.pequeno", `${ag.abertas} abertas neste concurso. Cada uma sai quando você acerta com certeza, sem ajuda, num dia diferente do tropeço.`,
          outras ? ` Outras ${outras} são de concursos de outra banca: dormem até você voltar a eles.` : ""),
        h("div.linha", { style: { alignItems: "flex-end", gap: "6px", height: "70px" } }, ag.porDia.map((n, i) => {
          const mx = Math.max(1, ...ag.porDia);
          return h("div", { style: { flex: 1, textAlign: "center" } },
            h("div", { title: `${n} pendências`, style: { height: `${(n / mx) * 44}px`, minHeight: n ? "4px" : "1px", background: n ? COR.linha : COR.grade, borderRadius: "4px 4px 0 0" } }),
            h("div.mudo.minimo", i === 0 ? "hoje" : diaMes(t + i * DIA)));
        })))));

    limpar(raiz, h("div.pagina", blocos));
  };
  desenhar();
  return { atualizar: desenhar };
}

function levarParaIa(ex, prev) {
  const s = loja.s;
  const t = Date.now();
  const dp = dataDaProva(s.alvo, t);
  const dias = dp ? Math.ceil((dp - t) / DIA) : null;
  const linhas = [];
  linhas.push(`Concurso: ${ex.nome} (banca ${ex.banca}). Prova ${s.alvo.dataProva ? `em ${data(dp)}` : "sem data (planejando com data fictícia)"}${dias != null ? `, faltam ${dias} dias (fase ${NOME_FASE[fase(dias)]})` : ""}.`);
  linhas.push(`Respostas no Summa: ${s.respostas.length}. Dias com treino: ${s.dias.size}.`);
  if (prev) {
    const p = prev.hoje;
    linhas.push(`Se a prova fosse hoje: ${num(p.esperado, 1)} de ${num(p.max)} pontos (80%: ${num(p.quantis.p10)} a ${num(p.quantis.p90)}). Corte estimado ${num(p.corte, 1)}, 1º lugar ${num(p.primeiro, 1)}.`);
    linhas.push(`Chances: passar no corte ${chance(p.pClass)}, vagas imediatas ${chance(p.pImed)}, 1º lugar ${chance(p.p1)}, ser eliminado ${chance(p.pElim)}.`);
    if (prev.dia) linhas.push(`No dia da prova, mantendo ${num(prev.ritmo.porDia)} questões/dia: ${num(prev.dia.esperado, 1)} pontos; corte ${chance(prev.dia.pClass)}.`);
    linhas.push("Por disciplina (pontos esperados / máximo):");
    for (const d of p.porDisc) linhas.push(`- ${d.nome}: ${num(d.media, 1)} / ${num(d.max, 1)}`);
    if (p.elimPor.length && p.pElim > 0.01) linhas.push(`O que mais elimina: ${p.elimPor.slice(0, 3).map((x) => `${x.motivo} (${chance(x.p)})`).join("; ")}.`);
  }
  const au = auditoria(s.est);
  if (au.n >= 30) linhas.push(`Calibração do modelo: Brier ${num(au.brier, 3)} (base ${num(au.base, 3)}).`);
  const c = ctx();
  linhas.push(`Pendências abertas neste concurso: ${agenda(s.mem, t, 7, (id) => serveAoExame(c, id)).abertas}.`);
  const texto = promptTreinador({ exame: ex, resumo: linhas.join("\n") });
  if (podeCompartilhar()) compartilhar(texto);
  else copiar(texto, "Retrato copiado. Cole na sua IA.");
}
