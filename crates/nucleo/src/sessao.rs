//! SESSÕES (partidas): simulado, sob medida, questão avulsa, treino, pontos fracos, revisão, caderno.
//!
//! | modo | conta no rating? | gabarito |
//! |---|---|---|
//! | `simulado` (prova fixa) | sim (questões inéditas para você) | no fim |
//! | `sob-medida` (prova montada pelo edital) | sim | no fim |
//! | `avulsa` (uma questão por vez, adaptativa) | sim | na hora |
//! | `treino` (filtro livre) | não | na hora |
//! | `fracos` (onde o estudo rende mais) | não | na hora |
//! | `revisao` (FSRS: vencidas hoje) | não | na hora |
//! | `caderno` (seu caderno) | não | na hora |

use crate::analise::{fim_do_dia, modelo_conhecimento, modelo_ranqueado};
use crate::banco::{Banco, Filtro, ItemInfo};
use crate::importar::agora;
use anyhow::{anyhow, bail, Result};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use summa_motor::estudo::{dificuldade_alvo, valor_do_estudo};
use summa_motor::fsrs;
use summa_motor::liga::{self, RespostaPartida};
use summa_motor::num::Rng;
use summa_motor::regras::{aplicar_redacao, pontuar, ItemCorrigido};

#[derive(Debug, Clone, Deserialize, Default)]
pub struct OpcoesSessao {
    pub modo: String,
    pub concurso: Option<String>,
    pub prova: Option<String>,
    pub quantidade: Option<usize>,
    pub filtro: Option<Filtro>,
    pub caderno: Option<i64>,
    pub duracao_min: Option<f64>,
}

const MODOS_PROVA: [&str; 2] = ["simulado", "sob-medida"];

fn feedback_imediato(modo: &str) -> bool {
    !MODOS_PROVA.contains(&modo)
}

impl Banco {
    fn vistas(&self, usuario: i64) -> Result<HashSet<String>> {
        let mut st = self.c.prepare("SELECT DISTINCT questao FROM respostas WHERE usuario = ?1")?;
        let v = st.query_map([usuario], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<HashSet<_>>>()?;
        Ok(v)
    }

    pub fn iniciar_sessao(&mut self, usuario: i64, o: &OpcoesSessao) -> Result<Value> {
        let t = agora();
        let mut rng = Rng::new(t as u64 ^ 0x5u64);
        let itens = self.itens()?;
        let vistas = self.vistas(usuario)?;
        let concurso = o.concurso.clone().or_else(|| self.usuario(usuario).ok().and_then(|u| u.concurso_ativo));
        let (ids, ranqueada, duracao, prova): (Vec<String>, bool, Option<f64>, Option<String>) = match o.modo.as_str() {
            "simulado" => {
                let pid = o.prova.clone().ok_or_else(|| anyhow!("escolha a prova"))?;
                let mut st = self.c.prepare("SELECT questao FROM prova_itens WHERE prova = ?1 ORDER BY numero")?;
                let ids = st.query_map([&pid], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
                let dur: Option<f64> = self.c.query_row("SELECT duracao_min FROM provas WHERE id = ?1", [&pid], |r| r.get(0)).optional()?.flatten();
                (ids, true, dur.or(o.duracao_min), Some(pid))
            }
            "sob-medida" => {
                let cid = concurso.clone().ok_or_else(|| anyhow!("escolha o concurso"))?;
                let cc = self.concurso(&cid)?;
                let total: f64 = cc.comp.iter().map(|x| x.n as f64).sum();
                let fator = o.quantidade.map(|q| q as f64 / total.max(1.0)).unwrap_or(1.0).min(1.0);
                let mut ids = Vec::new();
                let mut usados = HashSet::new();
                for x in &cc.comp {
                    let n = ((x.n as f64) * fator).round().max(1.0) as usize;
                    for _ in 0..n {
                        // assunto sorteado pela composição do edital
                        let u = rng.u();
                        let mut acc = 0.0;
                        let mut alvo = x.assuntos.last().map(|a| a.0.clone()).unwrap_or_default();
                        for (a, p) in &x.assuntos {
                            acc += p;
                            if u <= acc {
                                alvo = a.clone();
                                break;
                            }
                        }
                        let disc_id = &cc.disc[x.d].id;
                        let escolhido = escolher_item(&itens, &mut rng, |it| {
                            it.concurso.as_deref() == Some(cid.as_str())
                                && !it.anulada
                                && !usados.contains(&it.id)
                                && (it.tipo == "me" || it.tipo == "ce")
                        }, |it| {
                            let mut s = 0.0;
                            if it.assunto.as_deref() == Some(alvo.as_str()) { s += 4.0 } else if it.disciplina.as_deref() == Some(disc_id.as_str()) { s += 2.0 } else { s -= 50.0 }
                            if !vistas.contains(&it.id) { s += 3.0 }
                            s
                        });
                        if let Some(id) = escolhido {
                            usados.insert(id.clone());
                            ids.push(id);
                        }
                    }
                }
                let dur = cc.spec.duracao_min.map(|d| d * ids.len() as f64 / total.max(1.0));
                (ids, true, o.duracao_min.or(dur), None)
            }
            "avulsa" => {
                let cid = concurso.clone().ok_or_else(|| anyhow!("escolha o concurso"))?;
                let id = self.proxima_avulsa(usuario, &cid, &HashSet::new())?.ok_or_else(|| anyhow!("Você já respondeu todas as questões inéditas deste concurso. Questão repetida não conta para o rating: importe questões novas (a sua IA pode gerá-las)."))?;
                (vec![id], true, None, None)
            }
            "treino" => {
                let mut f = o.filtro.clone().unwrap_or_default();
                f.usuario = Some(usuario);
                if f.concurso.is_none() && f.taxon.is_none() {
                    f.concurso = concurso.clone();
                }
                let mut ids = self.ids_filtrados(&f, 5000)?;
                // inéditas primeiro, depois as erradas, depois o resto; embaralhado dentro de cada grupo
                embaralhar(&mut ids, &mut rng);
                ids.sort_by_key(|id| if vistas.contains(id) { 1 } else { 0 });
                ids.truncate(o.quantidade.unwrap_or(20));
                (ids, false, o.duracao_min, None)
            }
            "fracos" => {
                let cid = concurso.clone().ok_or_else(|| anyhow!("escolha o concurso"))?;
                let ids = self.selecionar_fracos(usuario, &cid, o.quantidade.unwrap_or(20), &mut rng)?;
                (ids, false, o.duracao_min, None)
            }
            "revisao" => {
                let prova = match &concurso {
                    Some(c) => {
                        let cc = self.concurso(c)?;
                        Some(self.horizonte(usuario, &cc)?.prova)
                    }
                    None => None,
                };
                let ag = self.agenda_revisao(usuario, prova)?;
                let fila = fsrs::fila(&ag, fim_do_dia(t));
                let ids: Vec<String> = fila.into_iter().map(|x| x.q).take(o.quantidade.unwrap_or(60)).collect();
                (ids, false, None, None)
            }
            "caderno" => {
                let cid = o.caderno.ok_or_else(|| anyhow!("escolha o caderno"))?;
                (self.itens_caderno(cid)?, false, None, None)
            }
            outro => bail!("modo '{outro}' desconhecido"),
        };
        if ids.is_empty() {
            bail!("nenhuma questão encontrada para esta sessão");
        }
        self.c.execute(
            "INSERT INTO sessoes (usuario, modo, concurso, prova, ranqueada, inicio, duracao_min, estado) VALUES (?1,?2,?3,?4,?5,?6,?7,'aberta')",
            params![usuario, o.modo, concurso, prova, ranqueada as i32, t, duracao],
        )?;
        let sid = self.c.last_insert_rowid();
        for (i, q) in ids.iter().enumerate() {
            self.c.execute("INSERT INTO sessao_itens (sessao, ordem, questao) VALUES (?1,?2,?3)", params![sid, i as i64 + 1, q])?;
        }
        self.sessao(sid)
    }

    /// Próxima questão ranqueada: assunto sorteado pela composição do edital, questão inédita
    /// na dificuldade que mais informa (acerto previsto ~65%: máxima informação com chute).
    pub fn proxima_avulsa(&self, usuario: i64, concurso: &str, excluir: &HashSet<String>) -> Result<Option<String>> {
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let vistas = self.vistas(usuario)?;
        let resps = self.respostas_usuario(usuario)?;
        let mr = modelo_ranqueado(&resps, &itens, None);
        let t = agora();
        let mut rng = Rng::new(t as u64 ^ 0xA5A5);
        let mut probs: Vec<(String, f64)> = Vec::new();
        for x in &cc.comp {
            for (a, p) in &x.assuntos {
                probs.push((a.clone(), p * x.n as f64));
            }
        }
        let tot: f64 = probs.iter().map(|x| x.1).sum::<f64>().max(1e-9);
        for _tentativa in 0..12 {
            let u = rng.u() * tot;
            let mut acc = 0.0;
            let mut alvo = probs.last().map(|x| x.0.clone()).unwrap_or_default();
            for (a, p) in &probs {
                acc += p;
                if u <= acc {
                    alvo = a.clone();
                    break;
                }
            }
            let candidatos: Vec<&ItemInfo> = itens
                .values()
                .filter(|it| {
                    it.concurso.as_deref() == Some(concurso)
                        && it.assunto.as_deref() == Some(alvo.as_str())
                        && !it.anulada
                        && (it.tipo == "me" || it.tipo == "ce")
                        && !vistas.contains(&it.id)
                        && !excluir.contains(&it.id)
                })
                .collect();
            if candidatos.is_empty() {
                continue;
            }
            let (d, n) = candidatos[0].chave();
            let alvo_b = dificuldade_alvo(&mr, &d, &n, candidatos[0].c, 0.65, t);
            let mut ord: Vec<&&ItemInfo> = candidatos.iter().collect();
            ord.sort_by(|a, b| (a.b - alvo_b).abs().partial_cmp(&(b.b - alvo_b).abs()).unwrap());
            let k = ord.len().min(5);
            let pick = ord[(rng.u() * k as f64) as usize % k];
            return Ok(Some(pick.id.clone()));
        }
        // qualquer inédita do concurso
        let resto = itens.values().find(|it| {
            it.concurso.as_deref() == Some(concurso) && !it.anulada && (it.tipo == "me" || it.tipo == "ce") && !vistas.contains(&it.id) && !excluir.contains(&it.id)
        });
        Ok(resto.map(|it| it.id.clone()))
    }

    /// Acrescenta a próxima questão avulsa a uma sessão avulsa aberta.
    pub fn avancar_avulsa(&mut self, sessao: i64) -> Result<Value> {
        let (usuario, concurso): (i64, Option<String>) =
            self.c.query_row("SELECT usuario, concurso FROM sessoes WHERE id = ?1", [sessao], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let cid = concurso.ok_or_else(|| anyhow!("sessão sem concurso"))?;
        let mut st = self.c.prepare("SELECT questao FROM sessao_itens WHERE sessao = ?1")?;
        let ja: HashSet<String> = st.query_map([sessao], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
        drop(st);
        let id = self.proxima_avulsa(usuario, &cid, &ja)?.ok_or_else(|| anyhow!("Acabaram as questões inéditas deste concurso."))?;
        let n: i64 = self.c.query_row("SELECT COUNT(*) FROM sessao_itens WHERE sessao = ?1", [sessao], |r| r.get(0))?;
        self.c.execute("INSERT INTO sessao_itens (sessao, ordem, questao) VALUES (?1,?2,?3)", params![sessao, n + 1, id])?;
        self.sessao(sessao)
    }

    fn selecionar_fracos(&self, usuario: i64, concurso: &str, n: usize, rng: &mut Rng) -> Result<Vec<String>> {
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let mk = modelo_conhecimento(&resps, &itens);
        let t = agora();
        let (_, valor) = valor_do_estudo(&mk, &cc, t, 600, 0.5);
        let alvos: Vec<String> = valor.iter().take(4).map(|v| v.a.clone()).collect();
        let vistas = self.vistas(usuario)?;
        let erradas: HashSet<String> = resps.iter().filter(|r| r.y.map_or(false, |y| y < 0.5)).map(|r| r.questao.clone()).collect();
        let mut out = Vec::new();
        let mut usados = HashSet::new();
        for i in 0..n {
            let alvo = &alvos[i % alvos.len().max(1)];
            let escolhido = escolher_item(&itens, rng, |it| {
                it.concurso.as_deref() == Some(concurso) && !it.anulada && !usados.contains(&it.id) && (it.tipo == "me" || it.tipo == "ce")
            }, |it| {
                let mut s = 0.0;
                if it.assunto.as_deref() == Some(alvo.as_str()) { s += 5.0 } else { s -= 50.0 }
                if !vistas.contains(&it.id) { s += 2.0 } else if erradas.contains(&it.id) { s += 1.5 }
                // zona de dificuldade desejável: acerto previsto de 75%
                let (d, no) = it.chave();
                let alvo_b = dificuldade_alvo(&mk, &d, &no, it.c, 0.75, t);
                s -= (it.b - alvo_b).abs();
                s
            });
            if let Some(id) = escolhido {
                usados.insert(id.clone());
                out.push(id);
            }
        }
        Ok(out)
    }

    /// Estado da sessão para a tela (gabarito só quando permitido).
    pub fn sessao(&self, sid: i64) -> Result<Value> {
        let s = self
            .c
            .query_row(
                "SELECT id, usuario, modo, concurso, prova, ranqueada, inicio, fim, duracao_min, estado, nota, rating_antes, rating_depois, desempenho, redacao_nota
                 FROM sessoes WHERE id = ?1",
                [sid],
                |r| {
                    Ok(json!({"id": r.get::<_, i64>(0)?, "usuario": r.get::<_, i64>(1)?, "modo": r.get::<_, String>(2)?,
                        "concurso": r.get::<_, Option<String>>(3)?, "prova": r.get::<_, Option<String>>(4)?, "ranqueada": r.get::<_, i64>(5)? != 0,
                        "inicio": r.get::<_, i64>(6)?, "fim": r.get::<_, Option<i64>>(7)?, "duracao_min": r.get::<_, Option<f64>>(8)?,
                        "estado": r.get::<_, String>(9)?, "nota": r.get::<_, Option<String>>(10)?.and_then(|n| serde_json::from_str::<Value>(&n).ok()),
                        "rating_antes": r.get::<_, Option<f64>>(11)?, "rating_depois": r.get::<_, Option<f64>>(12)?, "desempenho": r.get::<_, Option<f64>>(13)?,
                        "redacao_nota": r.get::<_, Option<f64>>(14)?}))
                },
            )
            .optional()?
            .ok_or_else(|| anyhow!("sessão {sid} não existe"))?;
        let modo = s["modo"].as_str().unwrap_or("").to_string();
        let finalizada = s["estado"] == "finalizada";
        let mut st = self.c.prepare(
            "SELECT i.ordem, i.questao, r.id, r.resposta, r.y, r.certeza, r.causa, r.ms
             FROM sessao_itens i LEFT JOIN respostas r ON r.sessao = i.sessao AND r.questao = i.questao
             WHERE i.sessao = ?1 ORDER BY i.ordem",
        )?;
        let linhas = st
            .query_map([sid], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<f64>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<i64>>(7)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(st);
        let mut itens = Vec::new();
        for (ordem, q, rid, resp, y, cz, causa, ms) in linhas {
            let respondida = rid.is_some();
            let revelar = finalizada || (feedback_imediato(&modo) && respondida);
            let mut qv = self.questao_tela(&q, revelar)?;
            qv["ordem"] = json!(ordem);
            qv["resposta"] = json!({"id": rid, "marcada": resp, "y": if revelar { json!(y) } else { Value::Null }, "certeza": cz, "causa": causa, "ms": ms});
            itens.push(qv);
        }
        let mut out = s;
        out["itens"] = json!(itens);
        out["feedback_imediato"] = json!(feedback_imediato(&modo));
        Ok(out)
    }

    /// Registra (ou troca, no simulado) a resposta a uma questão da sessão.
    pub fn responder(&mut self, sid: i64, questao: &str, resposta: Option<&str>, certeza: Option<u8>, ms: Option<i64>) -> Result<Value> {
        let (usuario, modo, ranqueada, estado, concurso): (i64, String, bool, String, Option<String>) = self.c.query_row(
            "SELECT usuario, modo, ranqueada, estado, concurso FROM sessoes WHERE id = ?1",
            [sid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0, r.get(3)?, r.get(4)?)),
        )?;
        if estado != "aberta" {
            bail!("esta sessão já foi encerrada");
        }
        let ordem: i64 = self
            .c
            .query_row("SELECT ordem FROM sessao_itens WHERE sessao = ?1 AND questao = ?2", params![sid, questao], |r| r.get(0))
            .optional()?
            .ok_or_else(|| anyhow!("a questão não pertence a esta sessão"))?;
        let itens = self.itens()?;
        let it = itens.get(questao).ok_or_else(|| anyhow!("questão desconhecida"))?.clone();
        let resposta = resposta.map(|r| r.trim()).filter(|r| !r.is_empty());
        let y = match it.tipo.as_str() {
            "me" | "ce" => resposta.map(|r| if Some(r) == it.correta.as_deref() { 1.0 } else { 0.0 }),
            _ => None, // discursiva/redação: nota vem da correção
        };
        let existente: Option<i64> =
            self.c.query_row("SELECT id FROM respostas WHERE sessao = ?1 AND questao = ?2", params![sid, questao], |r| r.get(0)).optional()?;
        let imediato = feedback_imediato(&modo);
        if let Some(rid) = existente {
            if imediato {
                bail!("questão já respondida nesta sessão");
            }
            self.c.execute(
                "UPDATE respostas SET resposta = ?1, y = ?2, certeza = ?3, ms = COALESCE(ms, 0) + COALESCE(?4, 0), t = ?5 WHERE id = ?6",
                params![resposta, y, certeza, ms, agora(), rid],
            )?;
            return Ok(json!({"ok": true, "resposta": rid}));
        }
        let primeira: bool = self
            .c
            .query_row("SELECT COUNT(*) FROM respostas WHERE usuario = ?1 AND questao = ?2", params![usuario, questao], |r| r.get::<_, i64>(0))?
            == 0;
        let conta = ranqueada && primeira && !it.anulada && (it.tipo == "me" || it.tipo == "ce");
        // rating antes (só na avulsa: o "+12" na hora, como nos problemas do chess.com)
        let rating_antes = if modo == "avulsa" && conta { concurso.as_deref().and_then(|c| self.rating(usuario, c, None).ok()) } else { None };
        let previsto = {
            let resps = self.respostas_usuario(usuario)?;
            let mk = modelo_conhecimento(&resps, &itens);
            let (d, n) = it.chave();
            let h = mk.habilidade_no(&d, &n, agora());
            summa_motor::medida::p_int(h.m, h.v, it.b, it.vb, it.c)
        };
        self.c.execute(
            "INSERT INTO respostas (usuario, sessao, questao, resposta, y, certeza, ms, t, ordem, ranqueada, primeira, modo)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![usuario, sid, questao, resposta, y, certeza, ms, agora(), ordem, conta as i32, primeira as i32, modo],
        )?;
        let rid = self.c.last_insert_rowid();
        if !imediato {
            return Ok(json!({"ok": true, "resposta": rid}));
        }
        let q = self.questao_tela(questao, true)?;
        let mut out = json!({
            "ok": true, "resposta": rid, "y": y, "correta": q["correta"], "comentario": q["comentario"], "base": q["base"],
            "previsto": previsto, "contou_no_rating": conta, "primeira": primeira,
        });
        if let (Some(antes), Some(c)) = (rating_antes, concurso.as_deref()) {
            let depois = self.registrar_rating(usuario, c, Some(sid))?;
            out["rating"] = json!({"antes": antes.r, "depois": depois.r, "delta": depois.r - antes.r, "faixa": depois.faixa, "provisorio": depois.provisorio});
        }
        Ok(out)
    }

    pub fn marcar_causa(&self, resposta: i64, causa: &str) -> Result<()> {
        self.c.execute("UPDATE respostas SET causa = ?1 WHERE id = ?2", params![causa, resposta])?;
        Ok(())
    }

    /// Encerra a sessão: corrige pela regra da banca, calcula rating antes/depois e desempenho.
    pub fn finalizar(&mut self, sid: i64, redacao_nota: Option<f64>) -> Result<Value> {
        let (usuario, modo, concurso, estado): (i64, String, Option<String>, String) =
            self.c.query_row("SELECT usuario, modo, concurso, estado FROM sessoes WHERE id = ?1", [sid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        if estado == "finalizada" {
            return self.sessao(sid);
        }
        let itens = self.itens()?;
        let mut st = self.c.prepare(
            "SELECT i.questao, r.y, r.id FROM sessao_itens i LEFT JOIN respostas r ON r.sessao = i.sessao AND r.questao = i.questao WHERE i.sessao = ?1 ORDER BY i.ordem",
        )?;
        let linhas = st
            .query_map([sid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<f64>>(1)?, r.get::<_, Option<i64>>(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(st);
        let mut nota_json = Value::Null;
        let (mut rating_antes, mut rating_depois, mut desempenho) = (None, None, None);
        if let Some(cid) = &concurso {
            let cc = self.concurso(cid)?;
            if MODOS_PROVA.contains(&modo.as_str()) {
                let corrigidos: Vec<ItemCorrigido> = linhas
                    .iter()
                    .filter_map(|(q, y, _)| {
                        let it = itens.get(q)?;
                        if it.tipo == "disc" || it.tipo == "red" {
                            return None;
                        }
                        Some(ItemCorrigido { d: it.disciplina.clone().unwrap_or_default(), y: *y, anulada: it.anulada })
                    })
                    .collect();
                let nota = aplicar_redacao(&cc, pontuar(&cc, &corrigidos), redacao_nota);
                nota_json = serde_json::to_value(&nota)?;
                // questões não respondidas viram "em branco" registradas (contam no rating se inéditas)
                let t = agora();
                for (q, _, rid) in &linhas {
                    if rid.is_none() {
                        let primeira: bool = self.c.query_row("SELECT COUNT(*) FROM respostas WHERE usuario = ?1 AND questao = ?2", params![usuario, q], |r| r.get::<_, i64>(0))? == 0;
                        let ordem: i64 = self.c.query_row("SELECT ordem FROM sessao_itens WHERE sessao = ?1 AND questao = ?2", params![sid, q], |r| r.get(0))?;
                        let conta = primeira && itens.get(q).map_or(false, |it| !it.anulada && (it.tipo == "me" || it.tipo == "ce"));
                        self.c.execute(
                            "INSERT INTO respostas (usuario, sessao, questao, resposta, y, certeza, ms, t, ordem, ranqueada, primeira, modo) VALUES (?1,?2,?3,NULL,NULL,NULL,0,?4,?5,?6,?7,?8)",
                            params![usuario, sid, q, t, ordem, conta as i32, primeira as i32, modo],
                        )?;
                    }
                }
            }
            let antes = self.rating(usuario, cid, Some(sid))?;
            let depois = self.registrar_rating(usuario, cid, Some(sid))?;
            rating_antes = Some(antes.r);
            rating_depois = Some(depois.r);
            // desempenho só desta partida
            let resps = self.respostas_usuario(usuario)?;
            let partida: Vec<RespostaPartida> = resps
                .iter()
                .filter(|r| r.sessao == Some(sid) && r.ranqueada)
                .filter_map(|r| itens.get(&r.questao).map(|it| RespostaPartida { y: r.y, c: it.c, b: it.b }))
                .collect();
            desempenho = liga::desempenho(&partida, antes.theta).map(|x| x.1);
        }
        self.c.execute(
            "UPDATE sessoes SET estado = 'finalizada', fim = ?1, nota = ?2, rating_antes = ?3, rating_depois = ?4, desempenho = ?5, redacao_nota = ?6 WHERE id = ?7",
            params![agora(), if nota_json.is_null() { None } else { Some(nota_json.to_string()) }, rating_antes, rating_depois, desempenho, redacao_nota, sid],
        )?;
        self.sessao(sid)
    }

    pub fn abandonar(&self, sid: i64) -> Result<()> {
        self.c.execute("UPDATE sessoes SET estado = 'abandonada', fim = ?1 WHERE id = ?2 AND estado = 'aberta'", params![agora(), sid])?;
        Ok(())
    }

    pub fn sessoes_recentes(&self, usuario: i64, limite: usize) -> Result<Vec<Value>> {
        let mut st = self.c.prepare(
            "SELECT s.id, s.modo, s.concurso, s.prova, s.inicio, s.fim, s.estado, s.rating_antes, s.rating_depois, s.desempenho, s.nota,
                    (SELECT COUNT(*) FROM sessao_itens i WHERE i.sessao = s.id),
                    (SELECT COUNT(*) FROM respostas r WHERE r.sessao = s.id AND r.y >= 0.5),
                    (SELECT COUNT(*) FROM respostas r WHERE r.sessao = s.id AND r.resposta IS NOT NULL)
             FROM sessoes s WHERE s.usuario = ?1 ORDER BY s.inicio DESC LIMIT ?2",
        )?;
        let v = st
            .query_map(params![usuario, limite as i64], |r| {
                let nota: Option<String> = r.get(10)?;
                Ok(json!({"id": r.get::<_, i64>(0)?, "modo": r.get::<_, String>(1)?, "concurso": r.get::<_, Option<String>>(2)?,
                    "prova": r.get::<_, Option<String>>(3)?, "inicio": r.get::<_, i64>(4)?, "fim": r.get::<_, Option<i64>>(5)?,
                    "estado": r.get::<_, String>(6)?, "rating_antes": r.get::<_, Option<f64>>(7)?, "rating_depois": r.get::<_, Option<f64>>(8)?,
                    "desempenho": r.get::<_, Option<f64>>(9)?,
                    "nota": nota.and_then(|n| serde_json::from_str::<Value>(&n).ok()).map(|n| json!({"pontos": n["pontos"], "max": n["max"], "aprovado": n["aprovado"]})),
                    "itens": r.get::<_, i64>(11)?, "acertos": r.get::<_, i64>(12)?, "respondidas": r.get::<_, i64>(13)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
}

fn embaralhar<T>(v: &mut [T], rng: &mut Rng) {
    for i in (1..v.len()).rev() {
        let j = (rng.u() * (i + 1) as f64) as usize % (i + 1);
        v.swap(i, j);
    }
}

/// Escolhe o item de maior pontuação entre os que passam no filtro (desempate aleatório).
fn escolher_item(
    itens: &HashMap<String, ItemInfo>,
    rng: &mut Rng,
    filtro: impl Fn(&ItemInfo) -> bool,
    pontua: impl Fn(&ItemInfo) -> f64,
) -> Option<String> {
    let mut melhor: Option<(f64, &str)> = None;
    for it in itens.values() {
        if !filtro(it) {
            continue;
        }
        let s = pontua(it) + rng.u() * 0.9;
        if melhor.map_or(true, |(m, _)| s > m) {
            melhor = Some((s, it.id.as_str()));
        }
    }
    melhor.map(|(_, id)| id.to_string())
}
