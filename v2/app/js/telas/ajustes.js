// Ajustes: perfil, concurso, meta, backup e outro aparelho, questões e redação vindas da sua IA,
// uso sem internet e o "sobre". Nada aqui muda a matemática: o tutor continua decidindo.

import { h, limpar, icone, num, data, toast, erro, confirmar, confirmarDigitando, copiar, podeCompartilhar, compartilhar, prefs } from "../ui/base.js";
import * as DB from "../dados/db.js";
import { loja, exame, registrar, juntarEventos, gravarExtra, abrirPerfil, VERSAO_APP } from "../loja.js";
import { montarBackup, baixarJson, lerArquivo, extrairBloco, interpretar } from "../dados/backup.js";
import { promptRedacao } from "../dados/prompts.js";
import { urlMidia } from "../dados/conteudo.js";
import { VERSAO_MODELO } from "../motor/replay.js";
import { metaDiaria } from "../motor/tutor.js";
import { ir } from "../app.js";

export default function telaAjustes(raiz, params) {
  const desenhar = () => {
    const ex = exame();
    const s = loja.s;
    const perfil = DB.perfilAtual();
    const secoes = [];

    // ---------------------------------------------------------- perfil e concurso
    const nome = h("input.campo", { value: perfil?.nome || "", maxLength: 40, style: { maxWidth: "260px" } });
    nome.addEventListener("change", () => { DB.renomearPerfil(perfil.id, nome.value); toast("Nome salvo."); });
    const outros = DB.perfis().filter((p) => p.id !== perfil?.id);
    secoes.push(h("div.cartao", h("h2", icone("usuario"), "Perfil e concurso"),
      h("label.rotulo", "Nome"), nome,
      h("label.rotulo", "Concurso"),
      h("div.linha", h("span", ex ? ex.nome : "—"), h("span.mudo.pequeno", s.alvo?.dataProva ? `prova em ${data(s.alvo.dataProva)}` : "data fictícia"),
        h("button.botao.pequeno", { on: { click: () => ir("#/inicio?trocar=1") } }, "Trocar concurso ou data")),
      h("p.mudo.minimo", { style: { marginTop: "8px" } }, "Trocar de concurso não apaga nada: a habilidade medida é por assunto e vale para qualquer edital que o cobre."),
      outros.length || true ? h("div", h("label.rotulo", "Outros perfis neste aparelho"),
        h("div.linha", outros.map((p) => h("button.botao.pequeno", { on: { click: async () => { await abrirPerfil(p.id); toast(`Perfil: ${p.nome}`); ir(loja.s.alvo ? "#/hoje" : "#/inicio"); } } }, p.nome)),
          h("button.botao.pequeno.fantasma", { on: { click: () => ir("#/inicio?novo=1") } }, "+ Novo perfil"))) : null));

    // ---------------------------------------------------------- meta
    const metaAuto = metaDiaria(null);
    const metaAtual = Number(s.config.get("meta")) || 0;
    const metaCampo = h("input.campo", { type: "number", min: 0, max: 300, value: metaAtual || "", placeholder: `automática (${metaAuto})`, style: { maxWidth: "180px" } });
    metaCampo.addEventListener("change", async () => {
      const v = Math.max(0, Math.min(300, Math.round(Number(metaCampo.value) || 0)));
      await registrar({ tipo: "config", k: "meta", v });
      toast(v ? `Meta: ${v} questões por dia.` : "Meta automática pela fase.");
    });
    secoes.push(h("div.cartao", h("h2", icone("alvo"), "Meta diária"),
      h("p.texto-2.pequeno", "Automática: 30 por dia na base, 20 no último mês, 10 nos dois dias antes e descanso na véspera. A projeção para o dia da prova usa o seu ritmo real das últimas 2 semanas, não a meta."),
      metaCampo));

    // ---------------------------------------------------------- questões e redação da IA
    const area = h("textarea.campo", { rows: 6, placeholder: "Cole aqui a resposta da IA (o bloco entre <<<SUMMA e SUMMA>>>), um pacote de questões ou uma nota de redação." });
    const notaRed = h("input.campo", { type: "number", min: 0, step: "0.5", placeholder: "nota", style: { maxWidth: "110px" } });
    const maxRed = h("input.campo", { type: "number", min: 1, value: ex?.spec.redacao?.pontos || 100, style: { maxWidth: "110px" } });
    secoes.push(h("div.cartao#colar", h("h2", icone("ia"), "Questões e redação da sua IA"),
      h("p.texto-2.pequeno", "O Summa não chama IA nenhuma: ele monta o pedido certo, você cola na IA que quiser e traz a resposta de volta aqui."),
      area,
      h("div.acoes", { style: { justifyContent: "flex-start" } },
        h("button.botao.primario", { on: { click: () => importarTexto(area.value).then((ok) => ok && (area.value = "")) } }, "Importar")),
      ex?.spec.redacao ? [h("hr.sep"), h("h3#redacao", "Redação"),
        h("p.texto-2.pequeno", `A ${ex.banca} cobra redação (${ex.spec.redacao.pontos} pontos${ex.spec.redacao.minimo ? `, mínimo ${ex.spec.redacao.minimo}` : ""}). A IA propõe o tema no estilo da banca, corrige pelos critérios e devolve a nota; a nota entra na previsão.`),
        h("div.linha",
          h("button.botao", { on: { click: () => { const t = promptRedacao({ exame: ex, banca: ex.banca }); podeCompartilhar() ? compartilhar(t) : copiar(t, "Pedido copiado. Cole na sua IA e escreva."); } } }, icone("caneta"), "Pedir tema e correção"),
          h("span.mudo.pequeno", "ou anote a nota:"), notaRed, h("span.mudo", "de"), maxRed,
          h("button.botao", { on: { click: async () => {
            const n = Number(notaRed.value), m = Number(maxRed.value);
            if (!(m > 0) || !(n >= 0) || n > m) return erro(new Error("Nota inválida."));
            await registrar({ tipo: "redacao", nota: n, max: m, tema: "" });
            notaRed.value = "";
            toast("Redação registrada: a previsão já usa essa nota.");
          } } }, "Salvar nota")),
        s.redacoes.length ? h("p.mudo.pequeno", { style: { marginTop: "8px" } }, "Notas: " + s.redacoes.map((r) => `${num(r.nota, 1)}/${num(r.max)} (${data(r.t)})`).join(" · ")) : null] : null));

    // ---------------------------------------------------------- backup
    const arquivo = h("input", { type: "file", accept: ".json,application/json", style: { display: "none" } });
    arquivo.addEventListener("change", async () => {
      const f = arquivo.files[0];
      arquivo.value = "";
      if (!f) return;
      try { await importarObjeto(await lerArquivo(f)); } catch (e) { erro(e); }
    });
    const ultimoBackup = prefs.ler(`backup:${perfil?.id}`, null);
    secoes.push(h("div.cartao#backup", h("h2", icone("baixar"), "Backup e outro aparelho"),
      h("p.texto-2.pequeno", "Tudo fica só neste aparelho. O backup é um arquivo com todas as suas respostas. Para usar no celular e no PC: exporte num, importe no outro (e vice-versa). Importar junta, nunca apaga nem duplica."),
      h("div.linha",
        h("button.botao.primario", { on: { click: exportar } }, icone("baixar"), "Exportar backup"),
        h("button.botao", { on: { click: () => arquivo.click() } }, icone("subir"), "Importar arquivo"), arquivo),
      h("p.mudo.minimo", { style: { marginTop: "8px" } }, ultimoBackup ? `Último backup exportado: ${data(ultimoBackup)}.` : "Nenhum backup exportado ainda neste aparelho."),
      h("p.mudo.minimo", "Vindo do Summa 1.x? Gere o arquivo com a ferramenta migrar_v1.py e importe aqui.")));

    // ---------------------------------------------------------- sem internet
    const espaco = h("p.mudo.minimo");
    DB.espaco().then((e) => { if (e) espaco.textContent = `Usando ${num(e.usado / 1048576, 1)} MB${e.persistente ? " (protegido contra limpeza automática)" : ""}.`; });
    const progresso = h("span.mudo.pequeno");
    secoes.push(h("div.cartao", h("h2", icone("info"), "Sem internet"),
      h("p.texto-2.pequeno", "O app funciona offline depois da primeira abertura. Para ter também todas as figuras e questões já guardadas (≈ 17 MB), baixe tudo de uma vez:"),
      h("div.linha", h("button.botao", { on: { click: (e) => guardarTudo(e.currentTarget, progresso) } }, "Guardar tudo para usar sem internet"), progresso),
      espaco));

    // ---------------------------------------------------------- sobre
    const ct = loja.conteudo;
    secoes.push(h("div.cartao", h("h2", "Sobre"),
      h("p.pequeno", `Summa ${VERSAO_APP} · modelo ${VERSAO_MODELO} · banco ${ct.versao} (${num(ct.catalogo.length)} questões, gerado em ${data(Date.parse(ct.gerado) || Date.now())})`),
      h("p.mudo.pequeno", "Software livre (AGPL-3.0). Sem conta, sem servidor, sem anúncio, sem coleta de dados. A IA é sua: o Summa só monta os pedidos."),
      h("p.mudo.pequeno", "Como os números são calculados: medida por assunto (teoria de resposta ao item com filtro de Kalman), revisão espaçada FSRS para as pendências, previsão por Monte Carlo do edital e tutor por pontos por minuto. Detalhes em docs/MOTOR-2.md.")));

    // ---------------------------------------------------------- perigo
    secoes.push(h("div.cartao", { style: { borderColor: "#EF535044" } }, h("h2.errado", "Apagar este perfil"),
      h("p.texto-2.pequeno", "Apaga todas as respostas deste perfil neste aparelho. Não tem volta (a não ser por um backup exportado antes)."),
      h("button.botao.pequeno", { on: { click: apagar } }, "Apagar perfil…")));

    limpar(raiz, h("div.pagina.estreita", h("div.cabeca", h("h1", "Ajustes")), secoes));
    if (params.get("redacao") === "1") raiz.querySelector("#redacao")?.scrollIntoView({ block: "start" });
    if (params.get("backup") === "1") raiz.querySelector("#backup")?.scrollIntoView({ block: "start" });
    if (params.get("colar") === "1") { raiz.querySelector("#colar")?.scrollIntoView({ block: "start" }); area.focus(); }
  };

  async function exportar() {
    const p = DB.perfilAtual();
    const b = montarBackup(p, loja.eventos, loja.extra);
    const dia = new Date().toISOString().slice(0, 10);
    baixarJson(`summa-backup-${(p?.nome || "atleta").replace(/[^\w-]+/g, "_")}-${dia}.json`, b);
    prefs.gravar(`backup:${p?.id}`, Date.now());
    toast(`Backup com ${loja.eventos.length} eventos exportado.`);
  }

  async function importarTexto(txt) {
    if (!txt.trim()) return false;
    try { await importarObjeto(extrairBloco(txt)); return true; } catch (e) { erro(e); return false; }
  }

  async function importarObjeto(obj) {
    const ex = exame();
    const r = interpretar(obj, ex?.id);
    if (r.tipo === "backup") {
      const n = await juntarEventos(r.eventos);
      const extra = mesclarExtra(loja.extra, r.extra);
      if (extra.mudou) await gravarExtra(extra.valor);
      toast(n ? `Backup importado: ${n} eventos novos juntados.` : "Nada novo: este backup já estava aqui.");
    } else if (r.tipo === "pacote") {
      if (!r.questoes.length) throw new Error(`Nenhuma questão válida. ${r.erros.slice(0, 3).join(" · ")}`);
      // questão nova herda o nó principal do assunto do edital (assim ela mede o mesmo que as oficiais)
      for (const x of r.questoes) {
        const A = ex && x.cat.c === ex.id ? ex.assuntoPorId.get(x.cat.a) : null;
        const no = A?.nos?.[0]?.no;
        if (A && !x.cat.n && no && no.includes(".")) x.cat.n = no;
      }
      const extra = mesclarExtra(loja.extra, { questoes: r.questoes, concursos: r.concursos });
      const novas = extra.valor.questoes.length - loja.extra.questoes.length;
      if (extra.mudou) await gravarExtra(extra.valor);
      const fora = r.erros.length ? ` (${r.erros.length} com problema ${r.erros.length === 1 ? "ficou" : "ficaram"} de fora)` : "";
      toast(novas === 0 ? `Essas questões já estavam no seu banco${fora}.` : `${novas} ${novas === 1 ? "questão nova importada" : "questões novas importadas"}${fora}.`);
    } else if (r.tipo === "redacao") {
      await registrar({ tipo: "redacao", nota: r.nota, max: r.max, tema: r.tema });
      toast(`Redação registrada: ${num(r.nota, 1)} de ${num(r.max)}.`);
    }
    desenhar();
  }

  async function guardarTudo(botao, progresso) {
    const ct = loja.conteudo;
    const urls = [
      ...ct.indice.fatias.map((f) => urlMidia(`${f.arquivo}?v=${f.hash}`)),
      urlMidia(`${ct.indice.textos.arquivo}?v=${ct.indice.textos.hash}`),
      ...(ct.indice.midia || []).map((m) => urlMidia(m)),
    ];
    botao.disabled = true;
    let feitos = 0, falhas = 0;
    const fila = urls.slice();
    const trabalhador = async () => {
      while (fila.length) {
        const u = fila.shift();
        try { const r = await fetch(u); if (!r.ok) falhas++; await r.arrayBuffer(); } catch { falhas++; }
        feitos++;
        progresso.textContent = `${feitos} de ${urls.length}…`;
      }
    };
    await Promise.all([1, 2, 3, 4].map(trabalhador));
    progresso.textContent = falhas ? `Pronto, com ${falhas} falhas (tente de novo com internet).` : "Pronto: tudo guardado neste aparelho.";
    botao.disabled = false;
  }

  async function apagar() {
    const p = DB.perfilAtual();
    if (!p) return;
    const ok = await confirmarDigitando("Apagar o perfil?", `Todas as respostas de “${p.nome}” neste aparelho serão apagadas.`, "apagar", "Apagar para sempre");
    if (!ok) return;
    loja.db?.fechar();
    loja.db = null;
    await DB.apagarPerfil(p.id);
    const resto = DB.perfis();
    if (resto.length) { await abrirPerfil(resto[0].id); ir("#/hoje"); }
    else { loja.s = null; ir("#/inicio?novo=1"); }
    toast("Perfil apagado.");
  }

  desenhar();
  return { atualizar: () => {} };
}

function mesclarExtra(atual, novo) {
  const qs = new Map((atual.questoes || []).map((q) => [q.id, q]));
  const cs = new Map((atual.concursos || []).map((c) => [c.id, c]));
  let mudou = false;
  for (const q of novo?.questoes || []) if (q?.id && !qs.has(q.id)) { qs.set(q.id, q); mudou = true; }
  for (const c of novo?.concursos || []) if (c?.id && !cs.has(c.id)) { cs.set(c.id, c); mudou = true; }
  return { mudou, valor: { questoes: [...qs.values()], concursos: [...cs.values()] } };
}
