//! TUTOR E FLUXO (D-049). O tutor do motor (`summa_motor::tutor`) alimentado com os dados do
//! atleta: o seu tempo por questão em cada disciplina, a sua prática em cada nó (com
//! esquecimento), o seu volume diário, os dias até a prova e quanto 1 ponto em cada disciplina
//! vale na sua chance de aprovação.
//!
//! **Modo `fluxo`**: um botão e o Summa decide tudo, questão por questão.
//! * Questão nova: o assunto com o maior índice do tutor AGORA (o que mais rende por minuto,
//!   já descontada a prática das últimas horas, o que intercala os assuntos sozinho), questão
//!   inédita na dificuldade desejável (~75% de acerto previsto: Bjork 1994; Wilson et al. 2019).
//! * Revisão: as vencidas do FSRS entram intercaladas, uma a cada duas questões, como questão
//!   irmã inédita do mesmo conceito (D-044); as erradas com certeza primeiro.
//! * Não ranqueada, gabarito na hora, sem fim: a meta do dia é só uma referência.
//! * Cada questão vem com o porquê da escolha (`sessoes.extra.porque`).

use crate::analise::{fim_do_dia, modelo_conhecimento, ritmo, Resp, W_REPETIDA};
use crate::banco::{Banco, ItemInfo};
use crate::importar::agora;
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use summa_motor::estudo::dificuldade_alvo;
use summa_motor::fsrs;
use summa_motor::medida::Modelo;
use summa_motor::num::Rng;
use summa_motor::previsao::OpcoesPrevisao;
use summa_motor::spec::Concurso;
use summa_motor::tutor::{self, Contexto, Indice, ValorPonto};

/// Minutos de ler o comentário e corrigir, somados ao tempo de responder.
pub const MIN_CORRECAO: f64 = 0.5;
/// Janela do volume diário (dias) e respostas mínimas nela para trocar o padrão pelo seu.
const JANELA_VOLUME: f64 = 28.0;
const VOLUME_MIN: f64 = 30.0;
/// Simulações para o valor do ponto (números aleatórios comuns: a diferença é estável).
const N_VALOR_PONTO: usize = 1500;
/// Acerto previsto desejado numa questão de estudo.
pub const ACERTO_ALVO: f64 = 0.75;
/// Questão já errada volta no fluxo (quando as inéditas acabam) depois de tantos dias.
const DIAS_REVER_ERRO: f64 = 3.0;
/// Por que a questão veio da reserva (D-057).
pub const RESERVA_PORQUE: &str = " As inéditas da sua banca neste assunto acabaram: esta é de outra banca ou de outro formato, sobre o mesmo assunto do seu edital. O conteúdo é o mesmo; o estilo da banca você treina nas da banca, que voltam quando houver novas.";
const DIA_MS: f64 = 86_400_000.0;

/// A questão que o fluxo escolheu e por quê.
#[derive(Debug, Clone)]
pub struct Escolha {
    pub id: String,
    pub porque: String,
    /// Revisão com questão irmã: a original que ela revisa.
    pub revisa: Option<String>,
    /// "nova", "revisao" ou "erro" (questão errada antes, quando as inéditas acabam).
    pub tipo: &'static str,
}

impl Banco {
    /// Contexto do tutor para o atleta, sem o valor do ponto (que custa simulação; ver
    /// `valor_do_ponto_de`).
    pub fn contexto_tutor(&self, usuario: i64, cc: &Concurso, resps: &[Resp], t: i64) -> Result<Contexto> {
        let hz = self.horizonte(usuario, cc)?;
        let mut ctx = Contexto::novo(t, hz.dias);
        // ponto por acerto = certa − errada (no certo/errado, acertar soma 1 E evita a errada que tira 1)
        let pt = &cc.spec.pontuacao;
        ctx.fator_pontos = (pt.certa - pt.errada).max(0.1);
        // prática no assunto do edital que cada questão treina (as do concurso e as da mesma
        // banca, D-043), com esquecimento; resposta repetida ensina menos (pode ser memória)
        let pool = self.pool(cc.id())?;
        for r in resps.iter().filter(|r| r.y.is_some() && r.t <= t) {
            if let Some(a) = pool.assunto(&r.questao) {
                ctx.praticar(a, r.t, if r.primeira { 1.0 } else { W_REPETIDA });
            }
        }
        // o seu volume: questões por dia nas últimas 4 semanas (dias parados contam: é o real)
        let desde = t - (JANELA_VOLUME * DIA_MS) as i64;
        let recentes = resps.iter().filter(|r| r.t >= desde && r.y.is_some()).count() as f64;
        if recentes >= VOLUME_MIN {
            ctx.q_dia = (recentes / JANELA_VOLUME).max(5.0);
        }
        // o seu tempo por questão em cada disciplina (mediana) + ler a correção
        let rt = ritmo(cc, resps, &pool, t);
        let geral = rt["geral"]["mediana_s"].as_f64().filter(|_| rt["geral"]["n"].as_u64().unwrap_or(0) >= summa_motor::estrategia::RITMO_MIN_N as u64);
        for d in &cc.disc {
            let propria = rt["disciplinas"].as_array().and_then(|v| v.iter().find(|x| x["id"] == d.id.as_str())).and_then(|x| {
                (x["n"].as_u64().unwrap_or(0) >= summa_motor::estrategia::RITMO_MIN_N as u64).then(|| x["mediana_s"].as_f64()).flatten()
            });
            if let Some(s) = propria.or(geral) {
                ctx.min_q.insert(d.id.clone(), s / 60.0 + MIN_CORRECAO);
            }
        }
        Ok(ctx)
    }

    /// Quanto 1 ponto em cada disciplina vale na sua chance de aprovação (e de não ser eliminado).
    pub fn valor_do_ponto_de(&self, usuario: i64, cc: &Concurso, mk: &Modelo, resps: &[Resp], itens: &HashMap<String, ItemInfo>, t: i64) -> HashMap<String, ValorPonto> {
        let mut o = self.contexto_previsao(usuario, cc, resps, itens, t).unwrap_or_else(|_| OpcoesPrevisao::em(t));
        o.n = N_VALOR_PONTO;
        tutor::valor_do_ponto(mk, cc, &o)
    }

    /// O que o tutor recomenda agora, do assunto que mais rende para o que menos rende.
    pub fn tutor(&self, usuario: i64, concurso: &str, n: usize) -> Result<Value> {
        let t = agora();
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let mk = modelo_conhecimento(&resps, &itens);
        let mut ctx = self.contexto_tutor(usuario, &cc, &resps, t)?;
        ctx.valor_ponto = self.valor_do_ponto_de(usuario, &cc, &mk, &resps, &itens, t);
        Ok(resumo_tutor(&cc, &ctx, &tutor::indices(&mk, &cc, &ctx), n))
    }

    /// Escolhe a próxima questão do fluxo. `na_sessao` = questões já servidas nesta partida,
    /// em ordem; `revisoes` = as que entraram como revisão.
    pub fn escolher_fluxo(&self, usuario: i64, cc: &Concurso, valor_ponto: &HashMap<String, ValorPonto>, na_sessao: &[String], revisoes: &HashSet<String>) -> Result<Escolha> {
        let t = agora();
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let vistas = self.vistas(usuario)?;
        let ja: HashSet<&str> = na_sessao.iter().map(|s| s.as_str()).collect();
        let mut rng = Rng::new(t as u64 ^ 0xF1u64 ^ (na_sessao.len() as u64).wrapping_mul(0x9E37_79B9));

        // 1. revisão vencida, intercalada: uma a cada duas (começa por ela se houver erro com certeza)
        let hz = self.horizonte(usuario, cc)?;
        let ag = self.agenda_revisao(usuario, Some(hz.prova))?;
        let fila: Vec<fsrs::ItemAgenda> = fsrs::fila(&ag, fim_do_dia(t)).into_iter().filter(|x| !ja.contains(x.q.as_str())).collect();
        let ultima_revisao = na_sessao.last().map(|q| revisoes.contains(q));
        let vez_da_revisao = match ultima_revisao {
            None => fila.first().map_or(false, |x| x.importante),
            Some(r) => !r,
        };
        if vez_da_revisao && !fila.is_empty() {
            let (ids, irmas) = self.servir_revisao(usuario, Some(cc.id()), &fila[..1], 1, true, &vistas, &itens, &mut rng)?;
            if let Some(id) = ids.into_iter().next().filter(|id| !ja.contains(id.as_str())) {
                let x = &fila[0];
                let revisa = irmas.get(&id).and_then(|v| v.as_str()).map(String::from);
                let dias = ((t - x.ultimo) as f64 / DIA_MS).max(0.0).round() as i64;
                let porque = format!(
                    "Revisão: você viu esta ideia há {dias} dia(s) e a chance de lembrar caiu para ~{}%. Rever agora é o que mais fixa por minuto (FSRS).{}{}",
                    (x.r * 100.0).round(),
                    if x.importante { " Você errou com certeza: é a armadilha que mais tende a se repetir." } else { "" },
                    if revisa.is_some() { " Esta é uma questão irmã inédita do mesmo conceito, para a lembrança valer em questão nova." } else { "" },
                );
                return Ok(Escolha { id, porque, revisa, tipo: "revisao" });
            }
        }

        // 2. questão nova: o assunto de maior índice do tutor agora
        let mk = modelo_conhecimento(&resps, &itens);
        let mut ctx = self.contexto_tutor(usuario, cc, &resps, t)?;
        ctx.valor_ponto = valor_ponto.clone();
        let ix = tutor::indices(&mk, cc, &ctx);
        let ativo = valor_ativo(&ix);
        let pool = self.pool(cc.id())?;
        let com_banca = self.usa_pool_banca(usuario);
        let de_aula = self.questoes_de_aula()?;
        let serve = |it: &ItemInfo| !it.anulada && (it.tipo == "me" || it.tipo == "ce") && !ja.contains(it.id.as_str()) && !de_aula.contains_key(&it.id);
        // por assunto do edital, as candidatas: as do concurso e da banca; à parte, a reserva
        // (outra banca ou outro formato no mesmo assunto, D-057)
        let mut por_assunto: HashMap<&str, Vec<&ItemInfo>> = HashMap::new();
        let mut reserva: HashMap<&str, Vec<&ItemInfo>> = HashMap::new();
        for it in itens.values().filter(|it| serve(it)) {
            if let Some(a) = pool.serve(&it.id, com_banca) {
                por_assunto.entry(a).or_default().push(it);
            } else if let Some(a) = pool.reserva(&it.id, com_banca) {
                reserva.entry(a).or_default().push(it);
            }
        }
        // última resposta de cada questão (para o retorno das erradas quando as inéditas acabam)
        let mut ultima: HashMap<&str, (i64, bool)> = HashMap::new();
        for r in &resps {
            if let Some(y) = r.y {
                ultima.insert(r.questao.as_str(), (r.t, y < 0.5));
            }
        }
        let vale = |it: &ItemInfo, passo: u8| -> bool {
            if passo == 0 {
                !vistas.contains(&it.id)
            } else {
                ultima.get(it.id.as_str()).map_or(false, |&(tu, errou)| errou && (t - tu) as f64 >= DIAS_REVER_ERRO * DIA_MS)
            }
        };
        for (passo, tipo) in [(0u8, "nova"), (1u8, "erro")] {
            for x in &ix {
                // D-057: acabaram as inéditas do concurso e da banca neste assunto? Antes de
                // descer para um assunto que rende menos, a reserva do MESMO assunto
                let mut cands: Vec<&ItemInfo> = por_assunto.get(x.a.as_str()).map(|v| v.iter().copied().filter(|it| vale(it, passo)).collect()).unwrap_or_default();
                let mut de_reserva = false;
                if cands.is_empty() {
                    cands = reserva.get(x.a.as_str()).map(|v| v.iter().copied().filter(|it| vale(it, passo)).collect()).unwrap_or_default();
                    de_reserva = !cands.is_empty();
                }
                if cands.is_empty() {
                    continue;
                }
                let id = perto_do_alvo(&mk, &cands, t, &mut rng);
                let mut porque = tutor::porque(x, ativo);
                if passo == 1 {
                    porque.push_str(" As inéditas deste assunto acabaram: esta você errou há alguns dias.");
                } else if de_reserva {
                    porque.push_str(RESERVA_PORQUE);
                }
                return Ok(Escolha { id, porque, revisa: None, tipo });
            }
        }
        Err(anyhow!("Acabaram as questões inéditas deste concurso. Importe questões novas (a sua IA pode gerá-las) ou faça a revisão."))
    }

    /// Começa uma partida de fluxo: devolve (primeira questão, extra da partida).
    pub(crate) fn iniciar_fluxo(&self, usuario: i64, concurso: &str, meta: Option<usize>) -> Result<(String, Value)> {
        let t = agora();
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let mk = modelo_conhecimento(&resps, &itens);
        let vp = self.valor_do_ponto_de(usuario, &cc, &mk, &resps, &itens, t);
        let e = self.escolher_fluxo(usuario, &cc, &vp, &[], &HashSet::new())?;
        let mut extra = json!({"meta": meta, "valor_ponto": vp_json(&vp), "porque": {}, "revisoes": []});
        anotar(&mut extra, &e);
        Ok((e.id, extra))
    }

    /// Acrescenta a próxima questão a uma partida de fluxo aberta.
    pub fn avancar_fluxo(&mut self, sessao: i64) -> Result<Value> {
        let (usuario, concurso, extra): (i64, Option<String>, Option<String>) =
            self.c.query_row("SELECT usuario, concurso, extra FROM sessoes WHERE id = ?1", [sessao], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let cid = concurso.ok_or_else(|| anyhow!("sessão sem concurso"))?;
        let cc = self.concurso(&cid)?;
        let mut extra: Value = extra.and_then(|e| serde_json::from_str(&e).ok()).unwrap_or_else(|| json!({}));
        let vp = vp_de_json(&extra["valor_ponto"]);
        let mut st = self.c.prepare("SELECT questao FROM sessao_itens WHERE sessao = ?1 ORDER BY ordem")?;
        let na_sessao: Vec<String> = st.query_map([sessao], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
        drop(st);
        let revisoes: HashSet<String> = extra["revisoes"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let e = self.escolher_fluxo(usuario, &cc, &vp, &na_sessao, &revisoes)?;
        anotar(&mut extra, &e);
        self.c.execute("INSERT INTO sessao_itens (sessao, ordem, questao) VALUES (?1,?2,?3)", params![sessao, na_sessao.len() as i64 + 1, e.id])?;
        self.c.execute("UPDATE sessoes SET extra = ?1 WHERE id = ?2", params![extra.to_string(), sessao])?;
        self.sessao(sessao)
    }
}

/// O tutor está ordenando pela chance de aprovação (e não só por pontos)?
fn valor_ativo(ix: &[Indice]) -> bool {
    ix.iter().any(|x| x.aprov_hora > 1e-5)
}

/// Resumo para a tela e para a IA: os `n` primeiros assuntos com o porquê.
pub fn resumo_tutor(cc: &Concurso, ctx: &Contexto, ix: &[Indice], n: usize) -> Value {
    let ativo = valor_ativo(ix);
    let lista: Vec<Value> = ix
        .iter()
        .take(n)
        .map(|x| {
            let mut v = json!(x);
            v["porque"] = json!(tutor::porque(x, ativo));
            v["disc_nome"] = json!(cc.disc.iter().find(|d| d.id == x.disc).map(|d| d.nome.clone()).unwrap_or_default());
            v
        })
        .collect();
    json!({
        "dias": ctx.dias, "q_dia": ctx.q_dia, "fator_pontos": ctx.fator_pontos,
        "min_q": ctx.min_q, "por_aprovacao": ativo, "indices": lista,
    })
}

/// Entre as candidatas, uma das 3 mais perto da dificuldade em que você acerta ~75%.
fn perto_do_alvo(mk: &Modelo, cands: &[&ItemInfo], t: i64, rng: &mut Rng) -> String {
    let mut alvos: HashMap<(String, String), f64> = HashMap::new();
    let mut ord: Vec<(f64, &str)> = cands
        .iter()
        .map(|it| {
            let (d, n) = it.chave();
            let ab = *alvos.entry((d.clone(), n.clone())).or_insert_with(|| dificuldade_alvo(mk, &d, &n, it.c, ACERTO_ALVO, t));
            ((it.b - ab).abs(), it.id.as_str())
        })
        .collect();
    ord.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.1.cmp(b.1)));
    let k = ord.len().min(3);
    ord[(rng.u() * k as f64) as usize % k].1.to_string()
}

fn anotar(extra: &mut Value, e: &Escolha) {
    if !extra["porque"].is_object() {
        extra["porque"] = json!({});
    }
    extra["porque"][&e.id] = json!(e.porque);
    if e.tipo == "revisao" {
        if !extra["revisoes"].is_array() {
            extra["revisoes"] = json!([]);
        }
        extra["revisoes"].as_array_mut().unwrap().push(json!(e.id));
    }
    if let Some(orig) = &e.revisa {
        if !extra["irmas"].is_object() {
            extra["irmas"] = json!({});
        }
        extra["irmas"][&e.id] = json!(orig);
    }
}

fn vp_json(vp: &HashMap<String, ValorPonto>) -> Value {
    json!(vp.iter().map(|(k, v)| (k.clone(), json!([v.bruto, v.ordem]))).collect::<serde_json::Map<_, _>>())
}

fn vp_de_json(v: &Value) -> HashMap<String, ValorPonto> {
    v.as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(k, x)| Some((k.clone(), ValorPonto { bruto: x.get(0)?.as_f64()?, ordem: x.get(1)?.as_f64()? })))
                .collect()
        })
        .unwrap_or_default()
}
