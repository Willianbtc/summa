//! TUTOR E FLUXO (D-049). O tutor do motor (`summa_motor::tutor`) alimentado com os dados do
//! atleta: o seu tempo por questão em cada disciplina, a sua prática em cada nó (com
//! esquecimento), o seu volume diário, os dias até a prova e quanto 1 ponto em cada disciplina
//! vale na sua chance de aprovação.
//!
//! **Modo `fluxo`**: um botão e o Summa decide tudo, questão por questão.
//! * Questão nova: o assunto com o maior índice do tutor AGORA (o que mais rende por minuto,
//!   já descontada a prática das últimas horas, o que intercala os assuntos sozinho), questão
//!   inédita na dificuldade desejável (~75% de acerto previsto: Bjork 1994; Wilson et al. 2019).
//! * Revisão: as vencidas do FSRS entram intercaladas, uma a cada duas questões (duas a cada
//!   três quando a fila é maior que o bloco); erros com certeza primeiro, depois as
//!   PENDÊNCIAS (errou, deixou em branco ou chutou: voltam como a própria questão até você
//!   acertar com certeza num outro dia, D-063), depois as outras, como questão irmã inédita
//!   do mesmo conceito (D-044).
//! * Não ranqueada, gabarito na hora. **Em blocos (D-063):** o treinador decide o tamanho (o
//!   que falta da meta do dia, em blocos de até 40 min no seu ritmo), o bloco termina sozinho
//!   e o fim mostra o próximo passo (`proximo_passo`). Pressa (respostas rápidas demais para
//!   resolver) e cansaço (acerto bem abaixo do previsto) viram aviso (`sinal_do_bloco`).
//! * Cada questão vem com o porquê da escolha (`sessoes.extra.porque`).

use crate::analise::{cotas_do_dia, fim_do_dia, medida_do_concurso, modelo_conhecimento, ritmo, Resp, MEDIDAS_DIAGNOSTICO, W_REPETIDA};
use crate::banco::{Banco, ItemInfo, Pool};
use crate::importar::agora;
use crate::pendencias::{pendencias_de, priorizar, verbo, Pendencia};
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
/// Um bloco tem no máximo tantos minutos seguidos no seu ritmo; depois, pausa (D-063).
pub const BLOCO_MAX_MIN: f64 = 40.0;
/// Bloco extra, oferecido depois da meta do dia cumprida.
pub const EXTRA_MIN: f64 = 20.0;
/// Pressa: as últimas tantas respostas, todas abaixo do limite (mediana)…
pub const PRESSA_N: usize = 5;
/// …que é esta fração do seu tempo típico, no máximo `PRESSA_TETO_S`…
pub const PRESSA_FRACAO: f64 = 0.35;
pub const PRESSA_TETO_S: f64 = 15.0;
/// …ou, sem tempo típico medido, este.
pub const PRESSA_SEM_TIPICO_S: f64 = 8.0;
/// Cansaço: nas últimas tantas, acertos abaixo do previsto por pelo menos `CANSACO_DEFICIT`
/// (~2 desvios-padrão de 8 questões perto de 75%), num bloco com pelo menos `CANSACO_MIN`.
pub const CANSACO_N: usize = 8;
pub const CANSACO_DEFICIT: f64 = 2.5;
pub const CANSACO_MIN: usize = 12;

/// A questão que o fluxo escolheu e por quê.
#[derive(Debug, Clone)]
pub struct Escolha {
    pub id: String,
    pub porque: String,
    /// Revisão com questão irmã: a original que ela revisa.
    pub revisa: Option<String>,
    /// "nova", "revisao" ou "erro" (questão errada antes, quando as inéditas acabam).
    pub tipo: &'static str,
    /// Revisão de uma pendência (D-063): a própria questão, até acertar com certeza.
    pub pendencia: bool,
}

/// Quantas questões tem o próximo bloco: o que falta da meta, repartido em blocos iguais de até
/// `BLOCO_MAX_MIN` minutos no seu ritmo (`min_q` = minutos por questão, com a correção).
pub fn tamanho_bloco(restante: usize, min_q: f64) -> usize {
    if restante == 0 {
        return 0;
    }
    let blocos = (restante as f64 * min_q.max(0.2) / BLOCO_MAX_MIN).ceil().max(1.0);
    ((restante as f64 / blocos).ceil() as usize).clamp(1, restante)
}

/// O bloco extra (meta cumprida): uns `EXTRA_MIN` minutos, entre 5 e 15 questões.
pub fn tamanho_extra(min_q: f64) -> usize {
    ((EXTRA_MIN / min_q.max(0.2)).round() as usize).clamp(5, 15)
}

/// Minutos por questão, com a leitura da correção: o seu ritmo (mediana) se medido; senão, o
/// passo da prova; senão, o padrão do tutor. Devolve também a fonte ("seu", "prova", "padrao").
pub fn minutos_por_questao(cc: &Concurso, resps: &[Resp], pool: &Pool, t: i64) -> (f64, &'static str) {
    let rt = ritmo(cc, resps, pool, t);
    // o mesmo mínimo do tempo típico da pressa: poucas respostas (ou corridas) não ditam o bloco
    if rt["geral"]["n"].as_u64().unwrap_or(0) >= TIPICO_MIN_N as u64 {
        if let Some(s) = rt["geral"]["mediana_s"].as_f64() {
            return (s / 60.0 + MIN_CORRECAO, "seu");
        }
    }
    match rt["orcamento_s"].as_f64() {
        Some(o) => (o / 60.0 + MIN_CORRECAO, "prova"),
        None => (tutor::param::MIN_Q_PADRAO, "padrao"),
    }
}

/// Uma resposta do bloco, para os sinais de pressa e de cansaço.
#[derive(Debug, Clone)]
pub struct NoBloco {
    pub rid: i64,
    pub y: Option<f64>,
    /// Acerto previsto pelo modelo antes de responder.
    pub p: Option<f64>,
    pub ms: Option<i64>,
}

fn mediana_de(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Sinal do treinador no meio do bloco (D-063), o mais grave primeiro:
/// * **pressa**: as últimas `PRESSA_N` respostas com mediana abaixo de `PRESSA_FRACAO` do seu
///   tempo típico (no máximo `PRESSA_TETO_S`; sem tempo típico, `PRESSA_SEM_TIPICO_S`). É marcar
///   sem resolver: queima inédita, entra na medida e enche a revisão de erros que não são seus.
///   Leva os ids das respostas corridas do fim do bloco, para devolver;
/// * **cansaço**: num bloco com `CANSACO_MIN` ou mais, as últimas `CANSACO_N` acertaram
///   `CANSACO_DEFICIT` ou mais abaixo da soma do acerto previsto.
pub fn sinal_do_bloco(rs: &[NoBloco], tipico_s: Option<f64>) -> Option<Value> {
    let limite = tipico_s.map_or(PRESSA_SEM_TIPICO_S, |t| (PRESSA_FRACAO * t).min(PRESSA_TETO_S));
    if rs.len() >= PRESSA_N {
        let mut s: Vec<f64> = rs[rs.len() - PRESSA_N..].iter().filter_map(|r| r.ms).map(|m| m as f64 / 1000.0).collect();
        if s.len() == PRESSA_N {
            let med = mediana_de(&mut s);
            if med < limite {
                let corridas: Vec<i64> = rs.iter().rev().take_while(|r| r.ms.map_or(false, |m| (m as f64) / 1000.0 < limite)).map(|r| r.rid).collect();
                return Some(json!({"tipo": "pressa", "mediana_s": med, "tipico_s": tipico_s, "limite_s": limite, "n": PRESSA_N, "corridas": corridas}));
            }
        }
    }
    if rs.len() >= CANSACO_MIN {
        let ult: Vec<(f64, f64)> = rs[rs.len() - CANSACO_N..].iter().filter_map(|r| Some((r.y?, r.p?))).collect();
        if ult.len() == CANSACO_N {
            let acertos: f64 = ult.iter().map(|x| x.0).sum();
            let esperado: f64 = ult.iter().map(|x| x.1).sum();
            if esperado - acertos >= CANSACO_DEFICIT {
                return Some(json!({"tipo": "cansaco", "n": CANSACO_N, "acertos": acertos, "esperado": esperado}));
            }
        }
    }
    None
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
    /// em ordem; `revisoes` = as que entraram como revisão; `bloco` = tamanho do bloco (decide
    /// quanto dele vai para a revisão).
    pub fn escolher_fluxo(&self, usuario: i64, cc: &Concurso, valor_ponto: &HashMap<String, ValorPonto>, na_sessao: &[String], revisoes: &HashSet<String>, bloco: usize) -> Result<Escolha> {
        let t = agora();
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let vistas = self.vistas(usuario)?;
        let ja: HashSet<&str> = na_sessao.iter().map(|s| s.as_str()).collect();
        let mut rng = Rng::new(t as u64 ^ 0xF1u64 ^ (na_sessao.len() as u64).wrapping_mul(0x9E37_79B9));

        // 1. revisão vencida, intercalada (D-063): erros com certeza, depois as pendências,
        // depois o resto; metade do bloco, ou dois terços quando a fila é do tamanho do bloco
        let hz = self.horizonte(usuario, cc)?;
        let ag = self.agenda_revisao(usuario, Some(hz.prova))?;
        let pend = pendencias_de(&resps, &itens, &self.ajudadas(usuario)?);
        let mut fila: Vec<fsrs::ItemAgenda> = fsrs::fila(&ag, fim_do_dia(t)).into_iter().filter(|x| !ja.contains(x.q.as_str())).collect();
        priorizar(&mut fila, &pend);
        let n_rev = na_sessao.iter().filter(|q| revisoes.contains(*q)).count();
        let urgente = fila.first().map_or(false, |x| x.importante || pend.contains_key(&x.q));
        if vez_da_revisao(na_sessao.len(), n_rev, fila.len(), bloco, urgente) {
            let (ids, irmas) = self.servir_revisao(usuario, Some(cc.id()), &fila[..1], 1, true, &vistas, &itens, &mut rng)?;
            if let Some(id) = ids.into_iter().next().filter(|id| !ja.contains(id.as_str())) {
                let x = &fila[0];
                let revisa = irmas.get(&id).and_then(|v| v.as_str()).map(String::from);
                let p = pend.get(&x.q).filter(|_| revisa.is_none());
                let porque = match p {
                    Some(p) => porque_pendencia(p, x.importante, t),
                    None => {
                        let dias = ((t - x.ultimo) as f64 / DIA_MS).max(0.0).round() as i64;
                        format!(
                            "Revisão: você viu esta ideia há {dias} dia(s) e a chance de lembrar caiu para ~{}%. Rever agora é o que mais fixa por minuto (FSRS).{}{}",
                            (x.r * 100.0).round(),
                            if x.importante { " Você errou com certeza: é a armadilha que mais tende a se repetir." } else { "" },
                            if revisa.is_some() { " Esta é uma questão irmã inédita do mesmo conceito, para a lembrança valer em questão nova." } else { "" },
                        )
                    }
                };
                return Ok(Escolha { id, porque, revisa, tipo: "revisao", pendencia: p.is_some() });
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
                return Ok(Escolha { id, porque, revisa: None, tipo, pendencia: false });
            }
        }
        Err(anyhow!("Acabaram as questões inéditas deste concurso. Importe questões novas (a sua IA pode gerá-las) ou faça a revisão."))
    }

    /// Começa uma partida de fluxo: devolve (primeira questão, extra da partida). Sem
    /// `quantidade`, o treinador decide o bloco (D-063): o que falta da meta do dia, em blocos
    /// de até `BLOCO_MAX_MIN` minutos no seu ritmo; meta cumprida, um bloco extra curto.
    pub(crate) fn iniciar_fluxo(&self, usuario: i64, concurso: &str, quantidade: Option<usize>) -> Result<(String, Value)> {
        let t = agora();
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let hz = self.horizonte(usuario, &cc)?;
        let pool = self.pool(cc.id())?;
        let dia = self.dia_de_estudo(usuario, &cc, &hz, &resps, &pool, t)?;
        let restante = dia.meta.saturating_sub(dia.feitas);
        let (bloco, extra_do_dia) = match quantidade.filter(|&n| n > 0) {
            Some(n) => (n, false),
            None if restante > 0 => (tamanho_bloco(restante, dia.min_q), false),
            None => (tamanho_extra(dia.min_q), true),
        };
        let mk = modelo_conhecimento(&resps, &itens);
        let vp = self.valor_do_ponto_de(usuario, &cc, &mk, &resps, &itens, t);
        let e = self.escolher_fluxo(usuario, &cc, &vp, &[], &HashSet::new(), bloco)?;
        let mut extra = json!({
            "meta": bloco, "valor_ponto": vp_json(&vp), "porque": {}, "revisoes": [], "previsto": {},
            "bloco": {"n": bloco, "extra": extra_do_dia, "escolhido": quantidade.is_some(), "meta_dia": dia.meta, "feitas_antes": dia.feitas,
                      "min_q": dia.min_q, "tipico_s": dia.tipico_s},
        });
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
        let bloco = extra["meta"].as_u64().unwrap_or(0) as usize;
        let e = self.escolher_fluxo(usuario, &cc, &vp, &na_sessao, &revisoes, bloco)?;
        anotar(&mut extra, &e);
        self.c.execute("INSERT INTO sessao_itens (sessao, ordem, questao) VALUES (?1,?2,?3)", params![sessao, na_sessao.len() as i64 + 1, e.id])?;
        self.c.execute("UPDATE sessoes SET extra = ?1 WHERE id = ?2", params![extra.to_string(), sessao])?;
        self.sessao(sessao)
    }

    /// Depois de cada resposta no Fluxo (D-063): guarda o acerto previsto, conta o bloco e
    /// diz se há sinal de pressa ou de cansaço.
    pub(crate) fn depois_da_resposta_fluxo(&self, sessao: i64, questao: &str, previsto: f64) -> Result<Value> {
        let extra: Option<String> = self.c.query_row("SELECT extra FROM sessoes WHERE id = ?1", [sessao], |r| r.get(0))?;
        let mut extra: Value = extra.and_then(|e| serde_json::from_str(&e).ok()).filter(|v: &Value| v.is_object()).unwrap_or_else(|| json!({}));
        if !extra["previsto"].is_object() {
            extra["previsto"] = json!({});
        }
        extra["previsto"][questao] = json!(previsto);
        self.c.execute("UPDATE sessoes SET extra = ?1 WHERE id = ?2", params![extra.to_string(), sessao])?;
        let mut st = self.c.prepare("SELECT id, questao, y, ms FROM respostas WHERE sessao = ?1 AND devolvida IS NULL ORDER BY t, id")?;
        let rs: Vec<NoBloco> = st
            .query_map([sessao], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<f64>>(2)?, r.get::<_, Option<i64>>(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .map(|(rid, q, y, ms)| NoBloco { rid, y, p: extra["previsto"][q.as_str()].as_f64(), ms })
            .collect();
        let n = extra["meta"].as_u64().unwrap_or(0) as usize;
        let tipico = extra["bloco"]["tipico_s"].as_f64();
        Ok(json!({"feitas": rs.len(), "n": n, "fim": n > 0 && rs.len() >= n, "sinal": sinal_do_bloco(&rs, tipico)}))
    }

    /// O dia de estudo do atleta: a meta (a dele, ou a da fase), o que já fez hoje e o ritmo.
    pub(crate) fn dia_de_estudo(&self, usuario: i64, cc: &Concurso, hz: &summa_motor::estudo::Horizonte, resps: &[Resp], pool: &Pool, t: i64) -> Result<DiaEstudo> {
        let (padrao, ranqueadas_meta) = cotas_do_dia(hz.fase, hz.dias);
        let escolhida = self.usuario(usuario)?.config["meta_dia"].as_u64().filter(|&n| n > 0).map(|n| n as usize);
        let ini = fim_do_dia(t) - DIA_MS as i64;
        let hoje: Vec<&Resp> = resps.iter().filter(|r| r.t > ini).collect();
        let feitas = hoje.iter().filter(|r| de_estudo(r.modo.as_deref())).count();
        let ranqueadas = hoje.iter().filter(|r| matches!(r.modo.as_deref(), Some("avulsa" | "materia" | "ajuda"))).count();
        let (min_q, fonte) = minutos_por_questao(cc, resps, pool, t);
        let rt = ritmo(cc, resps, pool, t);
        let tipico_s = rt["geral"]["mediana_s"].as_f64().filter(|_| rt["geral"]["n"].as_u64().unwrap_or(0) >= TIPICO_MIN_N as u64);
        Ok(DiaEstudo { meta: escolhida.unwrap_or(padrao), escolhida: escolhida.is_some(), padrao, feitas, ranqueadas, ranqueadas_meta, min_q, ritmo: fonte, tipico_s })
    }

    /// O próximo passo que o treinador decide (D-063), o mesmo no painel e no fim de cada
    /// bloco: descanso na véspera; senão o próximo bloco do Fluxo enquanto falta meta; senão as
    /// revisões que ainda vencem hoje; senão as ranqueadas do dia; senão, dia feito.
    pub fn proximo_passo(&self, usuario: i64, concurso: &str) -> Result<Value> {
        let t = agora();
        let cc = self.concurso(concurso)?;
        let hz = self.horizonte(usuario, &cc)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let pool = self.pool(cc.id())?;
        let dia = self.dia_de_estudo(usuario, &cc, &hz, &resps, &pool, t)?;
        let pend = pendencias_de(&resps, &itens, &self.ajudadas(usuario)?);
        let ag = self.agenda_revisao(usuario, Some(hz.prova))?;
        let fim_hoje = fim_do_dia(t);
        let fila = fsrs::fila(&ag, fim_hoje);
        let pend_hoje = fila.iter().filter(|x| pend.contains_key(&x.q)).count();
        let amanha = ag.iter().filter(|x| x.vence > fim_hoje && x.vence <= fim_hoje + DIA_MS as i64).count();
        let curta = hz.fase == "semana-da-prova" && hz.dias < 3.0;
        let medidas = medida_do_concurso(&cc, &resps, &itens).medidas;
        let diagnostico = medidas < MEDIDAS_DIAGNOSTICO && !curta && hz.fase != "vespera";
        let vistas = self.vistas_do_usuario(usuario)?;
        let ineditas = self.ineditas_para(usuario, concurso, &itens, &vistas)?.0;
        let restante = dia.meta.saturating_sub(dia.feitas);
        let mut out = json!({
            "diagnostico": diagnostico,
            "dia": {"meta": dia.meta, "escolhida": dia.escolhida, "padrao": dia.padrao, "feitas": dia.feitas, "restante": restante,
                    "ranqueadas": dia.ranqueadas, "ranqueadas_meta": dia.ranqueadas_meta, "min_q": dia.min_q, "ritmo": dia.ritmo},
            "pendencias": {"total": pend.len(), "hoje": pend_hoje},
            "revisoes": {"hoje": fila.len(), "amanha": amanha},
        });
        let s = |n: usize, um: &str, varios: &str| format!("{n} {}", if n == 1 { um } else { varios });
        let ritmo_txt = match dia.ritmo {
            "seu" => format!("no seu ritmo (~{} por questão, com a correção)", minutos(dia.min_q)),
            "prova" => format!("no passo da prova (~{} por questão, com a correção; o seu ritmo passa a valer com {TIPICO_MIN_N} respostas)", minutos(dia.min_q)),
            _ => format!("~{} por questão (estimativa até o Summa medir o seu ritmo)", minutos(dia.min_q)),
        };
        if hz.fase == "vespera" {
            out["acao"] = json!("descanso");
            out["titulo"] = json!("Véspera: descanse");
            out["texto"] = json!("Sono consolida a memória (Walker 2017; Diekelmann & Born 2010). Revisão leve de 20 minutos no máximo, material da prova separado, dormir cedo.");
        } else if restante > 0 {
            let n = tamanho_bloco(restante, dia.min_q);
            let blocos = restante.div_ceil(n);
            out["acao"] = json!("fluxo");
            out["bloco"] = json!(n);
            out["titulo"] = json!(if dia.feitas == 0 { format!("Bloco de {n} questões") } else { format!("Próximo bloco: {n} questões") });
            let min_bloco = ((n as f64 * dia.min_q).round() as i64).max(1);
            let blocos_txt = if blocos == 1 { format!("um bloco de ~{min_bloco} min") } else { format!("{blocos} blocos de ~{min_bloco} min, com pausa entre eles") };
            let mut partes = vec![if dia.feitas == 0 {
                format!("Meta de hoje: {}, {ritmo_txt}: {blocos_txt}.", s(dia.meta, "questão", "questões"))
            } else {
                format!("Faltam {} das {} de hoje, {ritmo_txt}: {blocos_txt}.", restante, dia.meta)
            }];
            if pend_hoje > 0 {
                partes.push(format!(
                    "Entram primeiro {} (o que você errou ou chutou), na própria questão, intercaladas com questões novas.",
                    s(pend_hoje, "pendência que vence hoje", "pendências que vencem hoje")
                ));
            } else if !fila.is_empty() {
                partes.push(format!("{} entram intercaladas.", s(fila.len(), "revisão vencida", "revisões vencidas")));
            }
            partes.push("O bloco termina sozinho; o tutor escolhe cada questão.".into());
            out["texto"] = json!(partes.join(" "));
            out["botao"] = json!(format!("Começar o bloco ({n})"));
        } else if !fila.is_empty() {
            let n = fila.len().min(60);
            out["acao"] = json!("revisao");
            out["titulo"] = json!(format!("Meta cumprida. Falta a revisão: {}", s(fila.len(), "vence hoje", "vencem hoje")));
            out["texto"] = json!(format!(
                "{}Rever no dia certo é o que mais fixa por minuto; deixar para depois faz a chance de lembrar cair.",
                if pend_hoje > 0 { format!("{} (errou ou chutou), na própria questão, até acertar com certeza. ", s(pend_hoje, "é pendência", "são pendências")) } else { String::new() }
            ));
            out["botao"] = json!(format!("Revisar {}", s(n, "questão", "questões")));
        } else if !diagnostico && dia.ranqueadas_meta > 0 && dia.ranqueadas < dia.ranqueadas_meta && ineditas > 0 {
            let n = dia.ranqueadas_meta - dia.ranqueadas;
            out["acao"] = json!("avulsa");
            out["titulo"] = json!(format!("Meta e revisão feitas. Falta a medida: {}", s(n, "questão ranqueada", "questões ranqueadas")));
            out["texto"] = json!("Questão inédita, na dificuldade que mais informa: é a medida limpa do seu nível, a que alimenta a chance de aprovação. Uma por vez, sem pressa.");
            out["botao"] = json!("Ranqueada");
            out["quantidade"] = json!(n);
        } else {
            let extra = tamanho_extra(dia.min_q);
            out["acao"] = json!("fim");
            out["titulo"] = json!("Hoje está feito");
            out["texto"] = json!(format!(
                "Meta de {} cumprida ({} hoje){}. Amanhã {}. Parar aqui também é treino: o sono fixa o que você fez hoje.",
                dia.meta,
                s(dia.feitas, "questão", "questões"),
                if pend.is_empty() { String::new() } else { format!("; {} esperando o dia delas", s(pend.len(), "pendência", "pendências")) },
                if amanha == 0 { "não vence revisão".to_string() } else { format!("{}", s(amanha, "revisão vence", "revisões vencem")) }
            ));
            out["extra"] = json!(extra);
            out["botao"] = json!(format!("Mais um bloco curto ({extra})"));
        }
        Ok(out)
    }
}

/// O dia de estudo (ver `Banco::dia_de_estudo`).
#[derive(Debug, Clone)]
pub struct DiaEstudo {
    pub meta: usize,
    /// O atleta escolheu a meta (senão, é a da fase).
    pub escolhida: bool,
    pub padrao: usize,
    /// Questões de estudo (fora simulado e ranqueada) respondidas hoje.
    pub feitas: usize,
    pub ranqueadas: usize,
    pub ranqueadas_meta: usize,
    pub min_q: f64,
    pub ritmo: &'static str,
    /// Segundos típicos por questão (mediana), se já medidos com folga: base do aviso de pressa.
    pub tipico_s: Option<f64>,
}

/// Respostas mínimas para o tempo típico valer no aviso de pressa.
pub const TIPICO_MIN_N: usize = 20;

/// A resposta conta na meta de estudo do dia? (simulado e ranqueada têm tarefa própria)
pub fn de_estudo(modo: Option<&str>) -> bool {
    !matches!(modo, Some("simulado" | "avulsa" | "materia" | "ajuda"))
}

/// É a vez de uma revisão no Fluxo? A partida só abre com revisão se a primeira da fila é erro
/// com certeza ou pendência (`urgente`); depois, as revisões ficam em metade do bloco, ou dois
/// terços quando a fila vencida é do tamanho do bloco ou maior (D-063).
pub fn vez_da_revisao(servidas: usize, revisoes: usize, fila: usize, bloco: usize, urgente: bool) -> bool {
    if fila == 0 {
        return false;
    }
    if servidas == 0 {
        return urgente;
    }
    let (num, den) = if bloco > 0 && fila >= bloco { (2, 3) } else { (1, 2) };
    (revisoes + 1) * den <= num * (servidas + 1)
}

fn minutos(m: f64) -> String {
    if m < 1.0 {
        format!("{} s", (m * 60.0).round() as i64)
    } else {
        let r = (m * 2.0).round() / 2.0;
        if (r - r.round()).abs() < 1e-9 { format!("{} min", r as i64) } else { format!("{} min", format!("{r:.1}").replace('.', ",")) }
    }
}

/// Por que esta pendência voltou agora.
fn porque_pendencia(p: &Pendencia, importante: bool, t: i64) -> String {
    let dias = ((t - p.ultimo) as f64 / DIA_MS).max(0.0).round() as i64;
    let quando = match dias {
        0 => "hoje".to_string(),
        1 => "ontem".to_string(),
        d => format!("há {d} dias"),
    };
    format!(
        "Pendência: você {} esta questão {quando}{}. Ela volta, ela mesma, até você acertar com certeza num outro dia: é a prova de que agora sabe, e não de que lembra a letra.{}",
        verbo(p.motivo),
        if p.falhas > 1 { format!(" ({} falhas até aqui)", p.falhas) } else { String::new() },
        if importante { " Você errou com certeza: é a armadilha que mais tende a se repetir." } else { "" },
    )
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
    if e.pendencia {
        if !extra["pendencias"].is_array() {
            extra["pendencias"] = json!([]);
        }
        extra["pendencias"].as_array_mut().unwrap().push(json!(e.id));
    }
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

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn bloco_reparte_a_meta_em_blocos_iguais_de_ate_40_min() {
        // 30 questões a 1,5 min = 45 min: 2 blocos de 15
        assert_eq!(tamanho_bloco(30, 1.5), 15);
        // 30 a 1 min = 30 min: um bloco só
        assert_eq!(tamanho_bloco(30, 1.0), 30);
        // 30 a 3 min = 90 min: 3 blocos de 10
        assert_eq!(tamanho_bloco(30, 3.0), 10);
        // falta pouco: o bloco é o que falta
        assert_eq!(tamanho_bloco(4, 1.5), 4);
        assert_eq!(tamanho_bloco(0, 1.5), 0);
        // questão muito longa: uma por bloco, nunca zero
        assert_eq!(tamanho_bloco(3, 60.0), 1);
        // o extra: ~20 min, entre 5 e 15
        assert_eq!(tamanho_extra(1.5), 13);
        assert_eq!(tamanho_extra(0.5), 15);
        assert_eq!(tamanho_extra(6.0), 5);
    }

    #[test]
    fn revisao_fica_em_metade_do_bloco_ou_dois_tercos_com_fila_grande() {
        // abre com revisão só se for urgente (erro com certeza ou pendência)
        assert!(!vez_da_revisao(0, 0, 5, 20, false));
        assert!(vez_da_revisao(0, 0, 5, 20, true));
        assert!(!vez_da_revisao(3, 1, 0, 20, true), "sem fila, sem revisão");
        // fila pequena: nova, revisão, nova, revisão...
        let mut seq = Vec::new();
        let (mut serv, mut rev) = (0, 0);
        for _ in 0..10 {
            let r = vez_da_revisao(serv, rev, 5, 20, false);
            seq.push(r);
            serv += 1;
            rev += r as usize;
        }
        assert_eq!(rev, 5, "{seq:?}");
        assert!(seq.windows(2).all(|w| !(w[0] && w[1])), "{seq:?}");
        // fila do tamanho do bloco: dois terços
        let (mut serv, mut rev) = (0, 0);
        for _ in 0..12 {
            rev += vez_da_revisao(serv, rev, 30, 12, false) as usize;
            serv += 1;
        }
        assert_eq!(rev, 8);
    }

    fn nb(rid: i64, y: f64, p: f64, s: f64) -> NoBloco {
        NoBloco { rid, y: Some(y), p: Some(p), ms: Some((s * 1000.0) as i64) }
    }

    #[test]
    fn pressa_e_cansaco_viram_sinal() {
        // ritmo normal: nada
        let calmo: Vec<NoBloco> = (0..10).map(|i| nb(i, 1.0, 0.75, 50.0)).collect();
        assert!(sinal_do_bloco(&calmo, Some(55.0)).is_none());
        // 5 seguidas em 4 s com típico de 50 s: pressa, com as corridas do fim do bloco
        let mut corrido = calmo.clone();
        corrido.extend((10..16).map(|i| nb(i, 0.0, 0.75, 4.0)));
        let s = sinal_do_bloco(&corrido, Some(50.0)).unwrap();
        assert_eq!(s["tipo"], "pressa");
        assert_eq!(s["corridas"].as_array().unwrap().len(), 6);
        // sem tempo típico: 8 s é o limite
        let rapido: Vec<NoBloco> = (0..5).map(|i| nb(i, 1.0, 0.75, 6.0)).collect();
        assert_eq!(sinal_do_bloco(&rapido, None).unwrap()["tipo"], "pressa");
        let devagar: Vec<NoBloco> = (0..5).map(|i| nb(i, 1.0, 0.75, 12.0)).collect();
        assert!(sinal_do_bloco(&devagar, None).is_none());
        // quem resolve rápido de verdade (típico 20 s) não leva bronca a 9 s
        let agil: Vec<NoBloco> = (0..6).map(|i| nb(i, 1.0, 0.75, 9.0)).collect();
        assert!(sinal_do_bloco(&agil, Some(20.0)).is_none());
        // cansaço: 12+ no bloco e as últimas 8 com 3 acertos onde o previsto era 6
        let mut cansado: Vec<NoBloco> = (0..6).map(|i| nb(i, 1.0, 0.75, 60.0)).collect();
        cansado.extend((6..14).map(|i| nb(i, if i % 3 == 0 { 1.0 } else { 0.0 }, 0.75, 60.0)));
        assert_eq!(sinal_do_bloco(&cansado, Some(60.0)).unwrap()["tipo"], "cansaco");
        // poucas no bloco: ainda não
        assert!(sinal_do_bloco(&cansado[4..], Some(60.0)).is_none());
    }
}
