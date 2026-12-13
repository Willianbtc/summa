// Início: nome, concurso e data da prova. Três decisões e o treino começa; o resto o tutor decide.

import { h, limpar, simbolo, num, erro, data } from "../ui/base.js";
import * as DB from "../dados/db.js";
import { loja, abrirPerfil, registrar } from "../loja.js";
import { carregarConteudo } from "../dados/conteudo.js";
import { inicioDoDia } from "../motor/num.js";
import { ir } from "../app.js";

export default async function telaInicio(raiz, params) {
  const trocar = params.get("trocar") === "1";
  const novo = params.get("novo") === "1" || !DB.perfilAtual();
  let conteudo = loja.conteudo;
  if (!conteudo) {
    limpar(raiz, h("div.carregando", h("div.girando"), "Abrindo o banco de questões…"));
    conteudo = await carregarConteudo();
  }
  const specs = [...conteudo.specs.values()].sort((a, b) => (a.ordem ?? 99) - (b.ordem ?? 99));
  const contagem = new Map();
  for (const q of conteudo.catalogo) contagem.set(q.c, (contagem.get(q.c) || 0) + 1);
  const hoje0 = inicioDoDia(Date.now());

  let escolhido = loja.s?.alvo?.concurso || specs.find((s) => !s.data_prova || Date.parse(s.data_prova + "T12:00") >= hoje0)?.id || specs[0]?.id;
  const nome = h("input.campo", { placeholder: "Seu nome ou apelido", maxLength: 40, autocomplete: "nickname", value: novo ? "" : DB.perfilAtual()?.nome || "" });
  const dataCampo = h("input.campo", { type: "date", style: { maxWidth: "220px" } });
  const semData = h("input", { type: "checkbox", id: "semdata" });
  const notaData = h("p.mudo.pequeno");

  const cartoes = h("div.concursos");
  const desenhar = () => {
    limpar(cartoes, specs.map((s) => {
      const passou = s.data_prova && Date.parse(s.data_prova + "T12:00") < hoje0;
      const nq = (s.disciplinas || []).reduce((a, d) => a + (d.questoes || 0), 0);
      return h("button.concurso" + (s.id === escolhido ? ".sel" : ""), { type: "button", on: { click: () => { escolhido = s.id; desenhar(); acertarData(); } } },
        h("b", s.curto || s.nome),
        h("small", `${s.banca} · ${nq} questões · ${(s.duracao_min / 60).toLocaleString("pt-BR", { maximumFractionDigits: 1 })} h`),
        h("small", passou ? `Prova feita em ${data(Date.parse(s.data_prova + "T12:00"))}` : s.data_prova ? `Prova em ${data(Date.parse(s.data_prova + "T12:00"))}` : "Edital ainda não publicado"),
        h("small.contagem", `${num(contagem.get(s.id) || 0)} questões no banco`));
    }));
  };
  const acertarData = () => {
    const s = conteudo.specs.get(escolhido);
    const futura = s?.data_prova && Date.parse(s.data_prova + "T12:00") >= hoje0;
    dataCampo.value = futura ? s.data_prova : "";
    semData.checked = !futura;
    atualizarNota();
  };
  const atualizarNota = () => {
    dataCampo.disabled = semData.checked;
    notaData.textContent = semData.checked
      ? "Sem data: o Summa usa uma prova fictícia daqui a 90 dias (nunca a menos de 45) para planejar. Quando sair o edital, troque em Ajustes."
      : "Com a data, o plano muda de fase sozinho: base, construção, reta final, semana da prova.";
  };
  semData.addEventListener("change", atualizarNota);

  const comecar = h("button.botao.primario", { type: "button", on: { click: confirmar } }, novo ? "Começar a treinar" : "Confirmar");
  async function confirmar() {
    try {
      comecar.disabled = true;
      let dataProva = null;
      if (!semData.checked) {
        const ms = Date.parse(dataCampo.value + "T09:00");
        if (!(ms > Date.now())) { comecar.disabled = false; return erro(new Error("A data da prova precisa ser no futuro (ou marque “ainda não sei”).")); }
        dataProva = ms;
      }
      if (novo) {
        const id = DB.criarPerfil(nome.value);
        await abrirPerfil(id);
      } else if (!loja.db) {
        await abrirPerfil(DB.perfilAtual().id);
      }
      const atual = loja.s.alvo;
      if (!atual || atual.concurso !== escolhido || (atual.dataProva || null) !== dataProva) {
        await registrar({ tipo: "alvo", concurso: escolhido, dataProva });
      }
      ir("#/hoje");
    } catch (e) {
      comecar.disabled = false;
      erro(e);
    }
  }

  desenhar();
  acertarData();
  limpar(raiz, h("div.boas-vindas",
    h("div.topo", simbolo(52), h("div", h("h1", "Summa"), h("div.rotulo-topo", { style: { marginTop: "6px" } }, "Treino para concurso público"))),
    h("p.lema", "A prova é uma disputa por vagas. O Summa mede a sua posição nela, em pontos, e escolhe cada questão para você subir."),
    novo ? h("div.provas-de-forca",
      h("div", h("b", "Placar honesto"), "Milhares de provas sorteadas pelo edital dizem onde você está: abaixo do corte, classificado ou no 1º lugar, com a incerteza à vista."),
      h("div", h("b", "Um botão"), "O tutor escolhe a questão que mais rende pontos por minuto. Você só treina; errou, ela volta até sair com certeza."),
      h("div", h("b", "Só seu"), "Sem conta, sem anúncio, funciona sem internet. Tudo fica neste aparelho.")) : null,
    novo ? [h("label.rotulo", "Como chamo você?"), nome] : null,
    h("label.rotulo", trocar ? "Trocar de concurso" : "Qual concurso?"),
    cartoes,
    h("label.rotulo", "Data da prova"),
    h("div.linha", dataCampo, h("label.linha.pequeno", { for: "semdata", style: { gap: "6px", cursor: "pointer" } }, semData, "Ainda não sei")),
    notaData,
    h("div.acoes", { style: { justifyContent: "flex-start" } },
      trocar ? h("button.botao", { type: "button", on: { click: () => history.back() } }, "Voltar") : null,
      !novo || !DB.perfis().length ? null : h("button.botao", { type: "button", on: { click: () => ir("#/hoje") } }, "Cancelar"),
      comecar),
    h("p.mudo.minimo", { style: { marginTop: "28px" } }, "Tudo fica neste aparelho: nada é enviado para servidor nenhum. Para levar para outro aparelho, use o backup em Ajustes."),
  ));
  (novo ? nome : comecar).focus();
}
