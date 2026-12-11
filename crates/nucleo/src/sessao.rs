//! SESSÕES (partidas): simulado, sob medida, questão avulsa, treino, pontos fracos, revisão, caderno.
//!
//! | modo | conta no rating? | gabarito |
//! |---|---|---|
//! | `simulado` (prova fixa) | sim (questões inéditas para você) | no fim |
//! | `sob-medida` (prova montada pelo edital) | sim | no fim |
//! | `avulsa` (uma questão por vez, adaptativa) | sim | na hora |
//! | `treino` (filtro livre, as melhores do filtro pela ordem de estudo) | não | na hora |
//! | `fracos` (onde o estudo rende mais) | não | na hora |
//! | `revisao` (FSRS: vencidas hoje) | não | na hora |
//! | `caderno` (seu caderno, na ordem de estudo) | não | na hora |
//! | `fluxo` (o tutor escolhe cada questão na hora, revisões intercaladas; `fluxo.rs`) | não | na hora |

use crate::analise::{fim_do_dia, modelo_conhecimento, modelo_ranqueado};
use crate::banco::{Banco, Filtro, ItemInfo};
use crate::importar::agora;
use anyhow::{anyhow, bail, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use summa_motor::estudo::dificuldade_alvo;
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
    /// modo "aula": as questões que a aula pede, na ordem dela (D-041)
    pub ids: Option<Vec<String>>,
    /// modo "revisao": servir questão irmã inédita no lugar da vencida (D-044; padrão sim)
    pub irma: Option<bool>,
    /// modo "materia": a disciplina ou o assunto do edital (D-059)
    pub foco: Option<Foco>,
}

/// Ranqueada por matéria (D-059): o atleta escolhe a disciplina (ou um assunto) do edital; o
/// algoritmo continua escolhendo cada questão (inédita, na dificuldade que mais mede, assunto
/// sorteado pela composição da disciplina). Conta no rating da disciplina; no geral, só pelo
/// peso dela na prova (a resposta não mexe no nível geral: ver `analise::escolhida`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Foco {
    pub disciplina: Option<String>,
    pub assunto: Option<String>,
}

impl Foco {
    fn vazio(&self) -> bool {
        self.disciplina.is_none() && self.assunto.is_none()
    }
    fn aceita(&self, disc: &str, assunto: &str) -> bool {
        match &self.assunto {
            Some(a) => a == assunto,
            None => self.disciplina.as_deref() == Some(disc),
        }
    }
}

const MODOS_PROVA: [&str; 2] = ["simulado", "sob-medida"];

fn feedback_imediato(modo: &str) -> bool {
    !MODOS_PROVA.contains(&modo)
}

impl Banco {
    /// Questão de treino de aula respondida em `t` depois de a aula estar na pasta? (D-042)
    fn de_aula(&self, questao: &str, t: i64) -> Result<bool> {
        Ok(self.questoes_de_aula()?.get(questao).map_or(false, |&desde| desde <= t))
    }

    pub(crate) fn vistas(&self, usuario: i64) -> Result<HashSet<String>> {
        let mut st = self.c.prepare("SELECT DISTINCT questao FROM questoes_vistas WHERE usuario = ?1")?;
        let v = st.query_map([usuario], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<HashSet<_>>>()?;
        Ok(v)
    }

    pub fn iniciar_sessao(&mut self, usuario: i64, o: &OpcoesSessao) -> Result<Value> {
        let t = agora();
        let mut rng = Rng::new(t as u64 ^ 0x5u64);
        let itens = self.itens()?;
        let vistas = self.vistas(usuario)?;
        let concurso = o.concurso.clone().or_else(|| self.usuario(usuario).ok().and_then(|u| u.concurso_ativo));
        // o que a partida guarda além das questões (`sessoes.extra`; hoje: as irmãs da revisão)
        let mut extra: Option<Value> = None;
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
                // treino de aula não entra na prova sob medida (não contaria no rating, D-042)
                let de_aula = self.questoes_de_aula()?;
                // D-043: as do concurso e as da mesma banca nos assuntos do edital
                let pool = self.pool(&cid)?;
                let com_banca = self.usa_pool_banca(usuario);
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
                            pool.serve(&it.id, com_banca).is_some()
                                && !it.anulada
                                && !usados.contains(&it.id)
                                && !de_aula.contains_key(&it.id)
                                && (it.tipo == "me" || it.tipo == "ce")
                        }, |it| {
                            let mut s = 0.0;
                            let a = pool.assunto(&it.id).unwrap_or("");
                            let disc_do_a = cc.ass.get(a).map(|x| cc.disc[x.disc].id.as_str());
                            if a == alvo { s += 4.0 } else if disc_do_a == Some(disc_id.as_str()) { s += 2.0 } else { s -= 50.0 }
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
            // D-059: a ranqueada numa disciplina ou assunto escolhido, uma questão por vez
            "materia" => {
                let cid = concurso.clone().ok_or_else(|| anyhow!("escolha o concurso"))?;
                let foco = o.foco.clone().filter(|f| !f.vazio()).ok_or_else(|| anyhow!("escolha a matéria (ou o assunto)"))?;
                let id = self.proxima_ranqueada(usuario, &cid, &HashSet::new(), Some(&foco))?.ok_or_else(|| anyhow!("Você já respondeu todas as questões inéditas desta matéria. Questão repetida não conta para o rating: escolha outra matéria ou importe questões novas."))?;
                let cc = self.concurso(&cid)?;
                let nome = cc.spec.disciplinas.iter().find_map(|d| match &foco.assunto {
                    Some(a) => d.assuntos.iter().find(|x| &x.id == a).map(|x| x.nome.clone()),
                    None => (foco.disciplina.as_deref() == Some(d.id.as_str())).then(|| d.nome.clone()),
                });
                extra = Some(json!({ "foco": foco, "nome": nome }));
                (vec![id], true, None, None)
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
                let candidatos = self.ids_filtrados(&f, 5000)?;
                // as melhores do filtro pelo algoritmo (D-026), não um sorteio
                // mesma semente do banco: as 20 do treino são as #1–#20 que a lista mostra
                let mut rng_lista = Rng::new(0x5EED ^ usuario as u64);
                let ids = self.ordenar_por_valor(usuario, concurso.as_deref(), candidatos, o.quantidade.unwrap_or(20), &mut rng_lista)?;
                (ids, false, o.duracao_min, None)
            }
            // D-049: um botão, o tutor escolhe cada questão na hora (fluxo.rs)
            "fluxo" => {
                let cid = concurso.clone().ok_or_else(|| anyhow!("escolha o concurso"))?;
                let (id, ex) = self.iniciar_fluxo(usuario, &cid, o.quantidade)?;
                extra = Some(ex);
                (vec![id], false, None, None)
            }
            "fracos" => {
                let cid = concurso.clone().ok_or_else(|| anyhow!("escolha o concurso"))?;
                let ids = self.selecionar_fracos(usuario, &cid, o.filtro.as_ref(), o.quantidade.unwrap_or(20), &mut rng)?;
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
                let mut fila = fsrs::fila(&ag, fim_do_dia(t));
                // D-063: erros com certeza, depois as pendências, depois o resto
                let pend = self.pendencias(usuario)?;
                crate::pendencias::priorizar(&mut fila, &pend);
                // D-044: o FSRS diz QUANDO; a questão servida é uma irmã inédita do mesmo nó
                let irma = o.irma.unwrap_or(true);
                let (ids, irmas) = self.servir_revisao(usuario, concurso.as_deref(), &fila, o.quantidade.unwrap_or(60), irma, &vistas, &itens, &mut rng)?;
                let na_pend: Vec<&String> = ids.iter().filter(|q| pend.contains_key(*q)).collect();
                if !irmas.is_empty() || !na_pend.is_empty() {
                    extra = Some(json!({ "irmas": irmas, "pendencias": na_pend }));
                }
                (ids, false, None, None)
            }
            "caderno" => {
                let cid = o.caderno.ok_or_else(|| anyhow!("escolha o caderno"))?;
                // o caderno inteiro, da questão que mais rende para a que menos rende (D-026)
                let ids = self.itens_caderno(cid)?;
                let n = ids.len();
                (self.ordenar_por_valor(usuario, concurso.as_deref(), ids, n, &mut rng)?, false, None, None)
            }
            // D-041: as questões de uma aula, na ordem da aula, só as que existem no banco e sem repetição.
            // Não conta no rating (não ranqueada), como o caderno; o feedback é imediato.
            "aula" => {
                let mut vistas_aula = HashSet::new();
                let ids: Vec<String> = o.ids.clone().unwrap_or_default().into_iter()
                    .filter(|q| itens.contains_key(q) && vistas_aula.insert(q.clone()))
                    .collect();
                (ids, false, None, None)
            }
            outro => bail!("modo '{outro}' desconhecido"),
        };
        if ids.is_empty() {
            bail!("nenhuma questão encontrada para esta sessão");
        }
        self.c.execute(
            "INSERT INTO sessoes (usuario, modo, concurso, prova, ranqueada, inicio, duracao_min, estado, extra) VALUES (?1,?2,?3,?4,?5,?6,?7,'aberta',?8)",
            params![usuario, o.modo, concurso, prova, ranqueada as i32, t, duracao, extra.map(|e| e.to_string())],
        )?;
        let sid = self.c.last_insert_rowid();
        for (i, q) in ids.iter().enumerate() {
            self.c.execute("INSERT INTO sessao_itens (sessao, ordem, questao) VALUES (?1,?2,?3)", params![sid, i as i64 + 1, q])?;
        }
        self.sessao(sid)
    }

    /// REVISÃO COM QUESTÃO IRMÃ (D-044). O FSRS continua decidindo QUANDO rever cada conceito;
    /// muda QUAL questão aparece: no lugar da que venceu, uma INÉDITA do mesmo nó da taxonomia
    /// e do mesmo formato (a "irmã"), para a recuperação transferir para questões novas em vez
    /// de virar memória do gabarito (Butler 2010; Pan & Rickard 2018). A resposta à irmã conta
    /// como revisão do cartão da original (`agenda_revisao`). A original volta quando foi erro
    /// com certeza (a ideia errada fixada precisa ser confrontada nela mesma) ou quando não há
    /// irmã. Preferência entre as irmãs: a mesma armadilha (distrator com o mesmo rótulo), a
    /// mesma banca, que caia no edital do concurso, dificuldade parecida.
    /// Devolve as questões e o mapa irmã → original.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn servir_revisao(
        &self,
        usuario: i64,
        concurso: Option<&str>,
        fila: &[fsrs::ItemAgenda],
        n: usize,
        com_irma: bool,
        vistas: &HashSet<String>,
        itens: &HashMap<String, ItemInfo>,
        rng: &mut Rng,
    ) -> Result<(Vec<String>, serde_json::Map<String, Value>)> {
        let mut ids = Vec::new();
        let mut irmas = serde_json::Map::new();
        let mut usadas: HashSet<String> = fila.iter().map(|x| x.q.clone()).collect();
        if !com_irma {
            return Ok((fila.iter().take(n).map(|x| x.q.clone()).collect(), irmas));
        }
        let de_aula = self.questoes_de_aula()?;
        let pool = match concurso {
            Some(c) => self.pool(c).ok(),
            None => None,
        };
        // candidatas por nó: inéditas, válidas, fora do treino de aula
        let mut por_no: HashMap<String, Vec<&ItemInfo>> = HashMap::new();
        for it in itens.values() {
            if it.anulada || vistas.contains(&it.id) || de_aula.contains_key(&it.id) || !(it.tipo == "me" || it.tipo == "ce") {
                continue;
            }
            por_no.entry(it.chave().1).or_default().push(it);
        }
        // última alternativa marcada em cada questão (para achar a irmã com a mesma armadilha)
        let mut marcou: HashMap<String, String> = HashMap::new();
        let resps = self.respostas_usuario(usuario)?;
        // D-063: pendência (errou, deixou em branco ou chutou) volta como ela mesma
        let pend = crate::pendencias::pendencias_de(&resps, itens, &self.ajudadas(usuario)?);
        for r in resps {
            if let (Some(m), Some(y)) = (r.resposta, r.y) {
                if y < 0.5 {
                    marcou.insert(r.questao, m);
                } else {
                    marcou.remove(&r.questao);
                }
            }
        }
        let norm = |s: &str| s.trim().to_lowercase();
        for x in fila.iter().take(n) {
            let Some(orig) = itens.get(&x.q) else { continue };
            if x.importante || pend.contains_key(&x.q) {
                ids.push(x.q.clone());
                continue;
            }
            let armadilha = marcou.get(&x.q).and_then(|m| self.armadilha(&x.q, m)).map(|a| norm(&a));
            let mut melhor: Option<(f64, &str)> = None;
            for c in por_no.get(&orig.chave().1).map(|v| v.as_slice()).unwrap_or(&[]) {
                if c.tipo != orig.tipo || usadas.contains(&c.id) {
                    continue;
                }
                let mut nota = -(c.b - orig.b).abs() + 0.3 * rng.u();
                if c.banca.is_some() && c.banca == orig.banca {
                    nota += 2.0;
                }
                if pool.as_ref().map_or(false, |p| p.assunto(&c.id).is_some()) {
                    nota += 2.0;
                }
                if let Some(a) = &armadilha {
                    let mesma = self.extra_da_questao(&c.id).and_then(|e| e.get("distratores").and_then(|d| d.as_object()).map(|d| {
                        d.values().any(|v| v.as_str().or_else(|| v.get("rotulo").and_then(|r| r.as_str())).map_or(false, |r| norm(r) == *a))
                    }));
                    if mesma == Some(true) {
                        nota += 3.0;
                    }
                }
                if melhor.map_or(true, |(m, _)| nota > m) {
                    melhor = Some((nota, c.id.as_str()));
                }
            }
            match melhor {
                Some((_, irma)) => {
                    usadas.insert(irma.to_string());
                    irmas.insert(irma.to_string(), json!(x.q));
                    ids.push(irma.to_string());
                }
                None => ids.push(x.q.clone()),
            }
        }
        Ok((ids, irmas))
    }

    /// Próxima questão ranqueada: assunto sorteado pela composição do edital, questão inédita
    /// na dificuldade que mais informa (acerto previsto ~65%: máxima informação com chute).
    pub fn proxima_avulsa(&self, usuario: i64, concurso: &str, excluir: &HashSet<String>) -> Result<Option<String>> {
        self.proxima_ranqueada(usuario, concurso, excluir, None)
    }

    /// A próxima questão ranqueada: assunto sorteado pela composição do edital (com foco, só
    /// entre os assuntos do foco, D-059), dificuldade onde a medida rende mais (~65%).
    pub fn proxima_ranqueada(&self, usuario: i64, concurso: &str, excluir: &HashSet<String>, foco: Option<&Foco>) -> Result<Option<String>> {
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let vistas = self.vistas(usuario)?;
        let resps = self.respostas_usuario(usuario)?;
        let mr = modelo_ranqueado(&resps, &itens, None);
        // D-042: a avulsa é ranqueada; treino de aula não conta, então não é sorteado
        let mut excluir = excluir.clone();
        excluir.extend(self.questoes_de_aula()?.into_keys());
        let excluir = &excluir;
        // D-043: as questões do concurso e as da mesma banca nos assuntos do edital
        let pool = self.pool(concurso)?;
        let com_banca = self.usa_pool_banca(usuario);
        let t = agora();
        let mut rng = Rng::new(t as u64 ^ 0xA5A5);
        let mut probs: Vec<(String, f64)> = Vec::new();
        for x in &cc.comp {
            let disc_id = &cc.disc[x.d].id;
            for (a, p) in &x.assuntos {
                if foco.map_or(true, |f| f.aceita(disc_id, a)) {
                    probs.push((a.clone(), p * x.n as f64));
                }
            }
        }
        if foco.is_some() && probs.is_empty() {
            bail!("essa matéria (ou assunto) não está no edital deste concurso");
        }
        let do_foco: HashSet<&str> = probs.iter().map(|x| x.0.as_str()).collect();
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
                    pool.serve(&it.id, com_banca) == Some(alvo.as_str())
                        && !it.anulada
                        && (it.tipo == "me" || it.tipo == "ce")
                        && !vistas.contains(&it.id)
                        && !excluir.contains(&it.id)
                })
                .collect();
            if candidatos.is_empty() {
                continue;
            }
            // dificuldade-alvo pelo nó de cada candidata (o assunto pode juntar nós diferentes)
            let mut alvos: HashMap<(String, String), f64> = HashMap::new();
            let mut dist = |it: &ItemInfo| -> f64 {
                let (d, n) = it.chave();
                let ab = *alvos.entry((d.clone(), n.clone())).or_insert_with(|| dificuldade_alvo(&mr, &d, &n, it.c, 0.65, t));
                (it.b - ab).abs()
            };
            let mut ord: Vec<(f64, &ItemInfo)> = candidatos.iter().map(|it| (dist(it), *it)).collect();
            ord.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then_with(|| a.1.id.cmp(&b.1.id)));
            let k = ord.len().min(5);
            let pick = ord[(rng.u() * k as f64) as usize % k].1;
            return Ok(Some(pick.id.clone()));
        }
        // qualquer inédita do concurso (ou da mesma banca, nos assuntos do edital)
        let resto = itens.values().find(|it| {
            pool.serve(&it.id, com_banca).map_or(false, |a| foco.is_none() || do_foco.contains(a)) && !it.anulada && (it.tipo == "me" || it.tipo == "ce") && !vistas.contains(&it.id) && !excluir.contains(&it.id)
        });
        Ok(resto.map(|it| it.id.clone()))
    }

    /// Acrescenta a próxima questão a uma sessão aberta de questão avulsa ou de fluxo.
    pub fn avancar_avulsa(&mut self, sessao: i64) -> Result<Value> {
        let (usuario, concurso, modo, estado, extra): (i64, Option<String>, String, String, Option<String>) =
            self.c.query_row("SELECT usuario, concurso, modo, estado, extra FROM sessoes WHERE id = ?1", [sessao], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
        if estado != "aberta" {
            bail!("esta sessão já foi encerrada");
        }
        if modo == "fluxo" {
            return self.avancar_fluxo(sessao);
        }
        let foco: Option<Foco> = if modo == "materia" {
            extra.as_deref().and_then(|e| serde_json::from_str::<Value>(e).ok()).and_then(|v| serde_json::from_value(v["foco"].clone()).ok())
        } else {
            None
        };
        let cid = concurso.ok_or_else(|| anyhow!("sessão sem concurso"))?;
        let mut st = self.c.prepare("SELECT questao FROM sessao_itens WHERE sessao = ?1")?;
        let ja: HashSet<String> = st.query_map([sessao], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
        drop(st);
        let id = self
            .proxima_ranqueada(usuario, &cid, &ja, foco.as_ref())?
            .ok_or_else(|| anyhow!(if foco.is_some() { "Acabaram as questões inéditas desta matéria." } else { "Acabaram as questões inéditas deste concurso." }))?;
        let n: i64 = self.c.query_row("SELECT COUNT(*) FROM sessao_itens WHERE sessao = ?1", [sessao], |r| r.get(0))?;
        self.c.execute("INSERT INTO sessao_itens (sessao, ordem, questao) VALUES (?1,?2,?3)", params![sessao, n + 1, id])?;
        self.sessao(sessao)
    }

    /// Pontos fracos: as questões do concurso (ou só as que passam no `filtro`, por exemplo
    /// só as oficiais) que mais aumentam a chance de aprovação.
    fn selecionar_fracos(&self, usuario: i64, concurso: &str, filtro: Option<&Filtro>, n: usize, rng: &mut Rng) -> Result<Vec<String>> {
        let itens = self.itens()?;
        let candidatos: Vec<String> = match filtro {
            Some(f) => {
                let mut f = f.clone();
                f.usuario = Some(usuario);
                if f.concurso.is_none() && f.taxon.is_none() {
                    f.concurso = Some(concurso.to_string());
                }
                self.ids_filtrados(&f, 20_000)?
            }
            None => {
                // D-043: as do concurso e as da mesma banca nos assuntos do edital
                let pool = self.pool(concurso)?;
                let com_banca = self.usa_pool_banca(usuario);
                itens.values().filter(|it| pool.serve(&it.id, com_banca).is_some()).map(|it| it.id.clone()).collect()
            }
        };
        let candidatos: Vec<String> = candidatos
            .into_iter()
            .filter(|id| itens.get(id).map_or(false, |it| !it.anulada && (it.tipo == "me" || it.tipo == "ce")))
            .collect();
        self.ordenar_por_valor(usuario, Some(concurso), candidatos, n, rng)
    }

    /// ORDEM DE ESTUDO (D-026, D-049): devolve até `n` questões de `candidatos`, da que mais
    /// rende para a que menos rende. Nota de cada questão = valor do assunto × encaixe na
    /// dificuldade × novidade, onde
    /// - valor do assunto = índice do TUTOR (`summa_motor::tutor`): pontos de prova por minuto
    ///   de estudo agora (curva de aprendizagem, lote ótimo, espaçamento, o seu tempo na
    ///   disciplina) × o valor do ponto na chance de aprovação; normalizado, com piso de 5%;
    /// - encaixe = perto da dificuldade em que você acerta ~75% (dificuldade desejável);
    /// - novidade = inédita 1; já errada 0,8; já acertada 0,25.
    /// Retorno decrescente: cada questão escolhida de um assunto multiplica o valor dele por
    /// 0,7, para o estudo se intercalar entre os assuntos que rendem, em vez de 20 iguais.
    /// Questão fora da spec do concurso fica com valor baixo; sem concurso, só encaixe e novidade.
    pub(crate) fn ordenar_por_valor(&self, usuario: i64, concurso: Option<&str>, candidatos: Vec<String>, n: usize, rng: &mut Rng) -> Result<Vec<String>> {
        const DECAI: f64 = 0.7;
        const FORA_DA_SPEC: f64 = 0.05;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let mk = modelo_conhecimento(&resps, &itens);
        let t = agora();
        let vistas = self.vistas(usuario)?;
        // última resposta de cada questão: errou?
        let mut ultima: HashMap<&str, (i64, bool)> = HashMap::new();
        for r in &resps {
            if let Some(y) = r.y {
                let e = ultima.entry(r.questao.as_str()).or_insert((i64::MIN, false));
                if r.t >= e.0 {
                    *e = (r.t, y < 0.5);
                }
            }
        }
        let cc = match concurso {
            Some(c) => self.concurso(c).ok(),
            None => None,
        };
        // D-043: questão de outro concurso da mesma banca vale pelo assunto do edital que treina
        let pool_c: Option<std::sync::Arc<crate::banco::Pool>> = match concurso {
            Some(c) => self.pool(c).ok(),
            None => None,
        };
        let valor: Option<HashMap<String, f64>> = match cc.as_ref() {
            Some(cc) => {
                let mut ctx = self.contexto_tutor(usuario, cc, &resps, t)?;
                ctx.valor_ponto = self.valor_do_ponto_de(usuario, cc, &mk, &resps, &itens, t);
                let ix = summa_motor::tutor::indices(&mk, cc, &ctx);
                let max = ix.iter().map(|x| x.nota).fold(0.0, f64::max);
                Some(ix.iter().map(|x| (x.a.clone(), if max > 1e-15 { 0.05 + 0.95 * (x.nota / max).max(0.0) } else { 1.0 })).collect())
            }
            None => None,
        };
        let mut alvo_cache: HashMap<(String, String), f64> = HashMap::new();
        let mut usados = HashSet::new();
        let mut pool: Vec<(String, String, f64)> = Vec::new(); // (id, assunto, nota base)
        for id in candidatos {
            if !usados.insert(id.clone()) {
                continue;
            }
            let Some(it) = itens.get(&id) else {
                pool.push((id, String::new(), 0.01));
                continue;
            };
            let do_edital = pool_c.as_ref().and_then(|p| p.assunto(&id)).map(String::from);
            let assunto = do_edital.clone().or_else(|| it.assunto.clone()).unwrap_or_default();
            let v = match &valor {
                Some(m) => match &do_edital {
                    Some(a) => m.get(a).copied().unwrap_or(FORA_DA_SPEC),
                    None => FORA_DA_SPEC,
                },
                None => 1.0,
            };
            let encaixe = if it.tipo == "me" || it.tipo == "ce" {
                let (d, no) = it.chave();
                let alvo = *alvo_cache.entry((d.clone(), no.clone())).or_insert_with(|| dificuldade_alvo(&mk, &d, &no, it.c, 0.75, t));
                (-0.5 * (it.b - alvo).powi(2)).exp()
            } else {
                1.0
            };
            let novidade = if !vistas.contains(&id) {
                1.0
            } else if ultima.get(id.as_str()).map_or(false, |x| x.1) {
                0.8
            } else {
                0.25
            };
            // desempate pequeno e aleatório: duas sessões seguidas não saem idênticas
            let base = v * (0.3 + 0.7 * encaixe) * novidade * (1.0 + 0.02 * rng.u());
            pool.push((id, assunto, base));
        }
        let mut por_assunto: HashMap<String, i32> = HashMap::new();
        let mut out = Vec::new();
        let mut vivos: Vec<bool> = vec![true; pool.len()];
        while out.len() < n {
            let mut melhor: Option<(usize, f64)> = None;
            for (i, (_, a, base)) in pool.iter().enumerate() {
                if !vivos[i] {
                    continue;
                }
                let k = *por_assunto.get(a).unwrap_or(&0);
                let s = base * DECAI.powi(k);
                if melhor.map_or(true, |(_, m)| s > m) {
                    melhor = Some((i, s));
                }
            }
            let Some((i, _)) = melhor else { break };
            vivos[i] = false;
            *por_assunto.entry(pool[i].1.clone()).or_default() += 1;
            out.push(pool[i].0.clone());
        }
        Ok(out)
    }

    /// Estado da sessão para a tela (gabarito só quando permitido).
    pub fn sessao(&self, sid: i64) -> Result<Value> {
        let s = self
            .c
            .query_row(
                "SELECT id, usuario, modo, concurso, prova, ranqueada, inicio, fim, duracao_min, estado, nota, rating_antes, rating_depois, desempenho, redacao_nota, descartada, extra
                 FROM sessoes WHERE id = ?1",
                [sid],
                |r| {
                    Ok(json!({"id": r.get::<_, i64>(0)?, "usuario": r.get::<_, i64>(1)?, "modo": r.get::<_, String>(2)?,
                        "concurso": r.get::<_, Option<String>>(3)?, "prova": r.get::<_, Option<String>>(4)?, "ranqueada": r.get::<_, i64>(5)? != 0,
                        "inicio": r.get::<_, i64>(6)?, "fim": r.get::<_, Option<i64>>(7)?, "duracao_min": r.get::<_, Option<f64>>(8)?,
                        "estado": r.get::<_, String>(9)?, "nota": r.get::<_, Option<String>>(10)?,
                        "rating_antes": r.get::<_, Option<f64>>(11)?, "rating_depois": r.get::<_, Option<f64>>(12)?, "desempenho": r.get::<_, Option<f64>>(13)?,
                        "redacao_nota": r.get::<_, Option<f64>>(14)?, "descartada": r.get::<_, Option<i64>>(15)?,
                        "extra": r.get::<_, Option<String>>(16)?.and_then(|e| serde_json::from_str::<Value>(&e).ok())}))
                },
            )
            .optional()?
            .ok_or_else(|| anyhow!("sessão {sid} não existe"))?;
        let mut s = s;
        s["nota"] = json!(self.nota_lida(s["concurso"].as_str(), s["nota"].as_str().map(String::from)));
        let modo = s["modo"].as_str().unwrap_or("").to_string();
        let finalizada = s["estado"] == "finalizada";
        let mut st = self.c.prepare(
            "SELECT i.ordem, i.questao, r.id, r.resposta, r.y, r.certeza, r.causa, r.ms, r.devolvida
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
                    r.get::<_, Option<i64>>(8)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(st);
        let mut itens = Vec::new();
        // questão de outro concurso da mesma banca (D-043): aparece na disciplina e no assunto do
        // edital deste concurso, e a tela diz de onde ela veio
        let conc_s = s["concurso"].as_str().map(String::from);
        let edital = conc_s.as_deref().and_then(|c| Some((self.concurso(c).ok()?, self.pool(c).ok()?)));
        for (ordem, q, rid, resp, y, cz, causa, ms, devolvida) in linhas {
            let respondida = rid.is_some();
            // gabarito: no simulado, depois de entregar; nos outros modos, só da que você respondeu
            // (pulada não mostra, nem depois de encerrar). Devolvida ("não li") nunca mostra (D-034).
            let revelar = devolvida.is_none() && if feedback_imediato(&modo) { respondida } else { finalizada };
            let mut qv = self.questao_tela(&q, revelar)?;
            qv["ordem"] = json!(ordem);
            if let (Some((cc, pool)), Some(qc)) = (&edital, qv["concurso"].as_str().map(String::from)) {
                if Some(&qc) != conc_s.as_ref() {
                    // D-057: a da reserva (outra banca ou outro formato) também cai num assunto do edital
                    let da_reserva = pool.assunto(&q).is_none() && pool.reserva(&q, true).is_some();
                    if let Some((a, ai)) = pool.assunto(&q).or_else(|| pool.reserva(&q, true)).and_then(|a| cc.ass.get(a).map(|ai| (a, ai))) {
                        qv["de_outro_concurso"] = qv["concurso_nome"].clone();
                        if da_reserva {
                            qv["de_outra_banca"] = json!(true);
                        }
                        qv["disciplina"] = json!(cc.disc[ai.disc].id);
                        qv["disciplina_nome"] = json!(cc.disc[ai.disc].nome);
                        qv["assunto"] = json!(a);
                        qv["assunto_nome"] = json!(cc.nome_assunto(a));
                    }
                }
            }
            // revisão com questão irmã (D-044): qual questão vencida esta inédita está revisando
            if let Some(orig) = s["extra"]["irmas"].get(&q).and_then(|v| v.as_str()) {
                qv["revisa"] = json!(orig);
            }
            // D-063: reteste de uma pendência (errou, deixou em branco ou chutou)
            if s["extra"]["pendencias"].as_array().map_or(false, |v| v.iter().any(|x| x == q.as_str())) {
                qv["pendencia"] = json!(true);
            }
            // fluxo (D-049): por que o tutor escolheu esta questão
            if let Some(p) = s["extra"]["porque"].get(&q).and_then(|v| v.as_str()) {
                qv["porque"] = json!(p);
                qv["revisao"] = json!(s["extra"]["revisoes"].as_array().map_or(false, |v| v.iter().any(|x| x == q.as_str())));
            }
            qv["resposta"] = json!({"id": rid, "marcada": resp, "y": if revelar { json!(y) } else { Value::Null }, "certeza": cz, "causa": causa, "ms": ms, "devolvida": devolvida});
            itens.push(qv);
        }
        let mut out = s;
        out["itens"] = json!(itens);
        // não alcançadas (D-028): em branco na nota, fora do modelo
        out["nao_alcancadas"] = json!(self.c.query_row(
            "SELECT COUNT(*) FROM respostas r WHERE r.sessao = ?1 AND r.id IN (SELECT id FROM respostas_nao_alcancadas)",
            [sid],
            |r| r.get::<_, i64>(0)
        )?);
        out["feedback_imediato"] = json!(feedback_imediato(&modo));
        // RITMO (D-045): orçamento de tempo por questão para a tela avisar quando você fica para
        // trás; no fim, marcar tudo só onde a errada não desconta
        if !feedback_imediato(&modo) {
            let n = out["itens"].as_array().map_or(0, |v| v.len());
            if let Some((orc, reserva)) = out["duracao_min"].as_f64().and_then(|d| summa_motor::estrategia::orcamento_de_tempo(d, n)) {
                let pont = out["concurso"].as_str().and_then(|c| self.concurso(c).ok()).map(|cc| cc.spec.pontuacao.clone()).unwrap_or_default();
                out["ritmo"] = json!({"orcamento_ms": orc * 1000.0, "reserva_ms": reserva * 60_000.0,
                    "marcar_tudo": pont.errada >= pont.branco});
            }
        } else if let Some(cc) = out["concurso"].as_str().and_then(|c| self.concurso(c).ok()) {
            // treino e ranqueada: o orçamento é o da prova do concurso, para treinar o passo
            let total: usize = cc.disc.iter().map(|d| d.n.round().max(0.0) as usize).sum();
            if let Some((orc, _)) = cc.spec.duracao_min.and_then(|d| summa_motor::estrategia::orcamento_de_tempo(d, total)) {
                out["ritmo"] = json!({"orcamento_ms": orc * 1000.0, "da_prova": true});
            }
        }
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
            .query_row("SELECT COUNT(*) FROM questoes_vistas WHERE usuario = ?1 AND questao = ?2", params![usuario, questao], |r| r.get::<_, i64>(0))?
            == 0;
        let com_ajuda = ranqueada && self.ajudada(sid, questao)?;
        let conta = ranqueada && primeira && !it.anulada && (it.tipo == "me" || it.tipo == "ce") && !self.de_aula(questao, agora())? && !com_ajuda;
        // rating antes (só na avulsa: o "+12" na hora, como nos problemas do chess.com)
        let rating_antes = if (modo == "avulsa" || modo == "materia") && conta { concurso.as_deref().and_then(|c| self.rating(usuario, c, None).ok()) } else { None };
        // D-059: na ranqueada por matéria, também o rating da disciplina da questão (a que o atleta está jogando)
        let disc_antes = match (&rating_antes, modo.as_str(), concurso.as_deref()) {
            (Some(_), "materia", Some(c)) => self.disciplina_no_edital(c, questao)?.and_then(|di| self.rating_disciplina(usuario, c, di).ok().map(|r| (di, r))),
            _ => None,
        };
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
            // D-060: resposta com dicas da IA fica gravada como "ajuda" (evidência escolhida: mede o assunto, não o geral)
            params![usuario, sid, questao, resposta, y, certeza, ms, agora(), ordem, conta as i32, primeira as i32, if com_ajuda { "ajuda" } else { modo.as_str() }],
        )?;
        let rid = self.c.last_insert_rowid();
        if !imediato {
            return Ok(json!({"ok": true, "resposta": rid}));
        }
        let q = self.questao_tela(questao, true)?;
        // a armadilha em que caiu (se a questão descreve o equívoco da alternativa marcada)
        let armadilha = match (y, resposta) {
            (Some(v), Some(m)) if v < 0.5 => crate::analise::rotulo_distrator(&q["extra"], m),
            _ => None,
        };
        let mut out = json!({
            "ok": true, "resposta": rid, "y": y, "correta": q["correta"], "comentario": q["comentario"], "base": q["base"],
            "previsto": previsto, "contou_no_rating": conta, "com_ajuda": com_ajuda, "primeira": primeira,
            "armadilha": armadilha, "distratores": q["extra"]["distratores"],
        });
        if let (Some(antes), Some(c)) = (rating_antes, concurso.as_deref()) {
            let depois = self.registrar_rating(usuario, c, Some(sid))?;
            out["rating"] = json!({"antes": antes.r, "depois": depois.r, "delta": depois.r - antes.r, "faixa": depois.faixa, "provisorio": depois.provisorio});
            if let Some((di, da)) = disc_antes {
                let dd = self.rating_disciplina(usuario, c, di)?;
                let nome = self.concurso(c)?.disc.get(di).map(|d| d.nome.clone()).unwrap_or_default();
                out["rating"]["disciplina"] = json!({"nome": nome, "antes": da.r, "depois": dd.r, "delta": dd.r - da.r, "faixa": dd.faixa});
            }
        }
        // D-063: o que a resposta fez com a pendência da questão (abriu, continua, quitou)
        if let Some(p) = self.efeito_da_resposta(usuario, rid)? {
            out["pendencia"] = p;
        }
        // D-063: no Fluxo, o fim do bloco e os sinais de pressa e de cansaço
        if modo == "fluxo" {
            out["bloco"] = self.depois_da_resposta_fluxo(sid, questao, previsto)?;
        }
        Ok(out)
    }

    /// Índice (em `cc.disc`) da disciplina do edital a que a questão leva: a dela, se é do
    /// concurso; a do assunto do edital, se vem do pool ou da reserva (D-043, D-057).
    fn disciplina_no_edital(&self, concurso: &str, questao: &str) -> Result<Option<usize>> {
        let cc = self.concurso(concurso)?;
        let pool = self.pool(concurso)?;
        let a = pool.assunto(questao).or_else(|| pool.reserva.get(questao).map(|s| s.as_str()));
        Ok(a.and_then(|a| cc.ass.get(a)).map(|x| x.disc))
    }

    /// D-060: o atleta pediu ajuda à IA ANTES de responder esta questão nesta partida. A resposta
    /// dele já não mede o que ele sabe sozinho: não entra no rating (continua no domínio, como
    /// treino). Guardado em `sessoes.extra.ajudadas`.
    pub fn marcar_ajuda(&self, sid: i64, questao: &str) -> Result<()> {
        // só vale ANTES de responder: estudar o erro depois da resposta não muda a resposta (D-063)
        let respondida: i64 = self.c.query_row("SELECT COUNT(*) FROM respostas WHERE sessao = ?1 AND questao = ?2", params![sid, questao], |r| r.get(0))?;
        if respondida > 0 {
            return Ok(());
        }
        let extra: Option<String> = self.c.query_row("SELECT extra FROM sessoes WHERE id = ?1", [sid], |r| r.get(0))?;
        let mut v: Value = extra.and_then(|e| serde_json::from_str(&e).ok()).filter(|v: &Value| v.is_object()).unwrap_or_else(|| json!({}));
        let mut lista: Vec<Value> = v["ajudadas"].as_array().cloned().unwrap_or_default();
        if !lista.iter().any(|x| x.as_str() == Some(questao)) {
            lista.push(json!(questao));
        }
        v["ajudadas"] = json!(lista);
        self.c.execute("UPDATE sessoes SET extra = ?1 WHERE id = ?2", params![v.to_string(), sid])?;
        Ok(())
    }

    fn ajudada(&self, sid: i64, questao: &str) -> Result<bool> {
        let extra: Option<String> = self.c.query_row("SELECT extra FROM sessoes WHERE id = ?1", [sid], |r| r.get(0))?;
        Ok(extra
            .and_then(|e| serde_json::from_str::<Value>(&e).ok())
            .map_or(false, |v| v["ajudadas"].as_array().map_or(false, |a| a.iter().any(|x| x.as_str() == Some(questao)))))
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
                // a questão de outro concurso da mesma banca (sob medida, D-043) conta na disciplina
                // deste edital a que o nó dela leva
                let pool = self.pool(cid)?;
                let corrigidos: Vec<ItemCorrigido> = linhas
                    .iter()
                    .filter_map(|(q, y, _)| {
                        let it = itens.get(q)?;
                        if it.tipo == "disc" || it.tipo == "red" {
                            return None;
                        }
                        let d = if it.concurso.as_deref() == Some(cid.as_str()) {
                            None
                        } else {
                            pool.assunto(q).and_then(|a| cc.ass.get(a)).map(|ai| cc.disc[ai.disc].id.clone())
                        };
                        Some(ItemCorrigido { d: d.or_else(|| it.disciplina.clone()).unwrap_or_default(), y: *y, anulada: it.anulada })
                    })
                    .collect();
                let nota = aplicar_redacao(&cc, pontuar(&cc, &corrigidos), redacao_nota);
                nota_json = serde_json::to_value(&nota)?;
                // questões não respondidas viram "em branco" registradas. As omitidas (antes da
                // última tocada) contam como "não sabia" se inéditas; as não alcançadas (depois
                // dela) ficam só na nota da partida (visão `respostas_nao_alcancadas`, D-028).
                let t = agora();
                let de_aula = self.questoes_de_aula()?;
                for (q, _, rid) in &linhas {
                    if rid.is_none() {
                        let primeira: bool = self.c.query_row("SELECT COUNT(*) FROM questoes_vistas WHERE usuario = ?1 AND questao = ?2", params![usuario, q], |r| r.get::<_, i64>(0))? == 0;
                        let ordem: i64 = self.c.query_row("SELECT ordem FROM sessao_itens WHERE sessao = ?1 AND questao = ?2", params![sid, q], |r| r.get(0))?;
                        let conta = primeira && itens.get(q).map_or(false, |it| !it.anulada && (it.tipo == "me" || it.tipo == "ce"))
                            && de_aula.get(q).map_or(true, |&desde| desde > t);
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

    /// Tira uma partida do histórico (D-027): sai do rating, do domínio, da revisão e das
    /// estatísticas. Não apaga nada; `restaurar_sessao` desfaz. Partida aberta é encerrada
    /// sem nota (as questões em branco não viram erro). Simulado descartado antes de entregar
    /// não queima nenhuma questão: o gabarito nunca apareceu (D-034).
    pub fn descartar_sessao(&mut self, sid: i64) -> Result<Value> {
        let usuario: i64 = self.c.query_row("SELECT usuario FROM sessoes WHERE id = ?1", [sid], |r| r.get(0)).optional()?.ok_or_else(|| anyhow!("sessão {sid} não existe"))?;
        let t = agora();
        self.c.execute("UPDATE sessoes SET descartada = ?1, fim = COALESCE(fim, ?1), estado = CASE WHEN estado = 'aberta' THEN 'abandonada' ELSE estado END WHERE id = ?2 AND descartada IS NULL", params![t, sid])?;
        self.recalcular_primeiras(usuario, Some(sid))?;
        self.novo_ponto_rating(usuario)?;
        Ok(json!({"ok": true, "sessao": sid}))
    }

    /// Refaz as marcas de todos os usuários (depois de uma migração que muda o que conta).
    pub(crate) fn refazer_marcas_de_todos(&mut self) -> Result<()> {
        let us: Vec<i64> = {
            let mut st = self.c.prepare("SELECT id FROM usuarios")?;
            let v = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            v
        };
        for u in us {
            self.recalcular_primeiras(u, None)?;
            self.novo_ponto_rating(u)?;
        }
        Ok(())
    }

    /// Depois de mudar o que conta, o gráfico do rating ganha um ponto com o valor certo.
    fn novo_ponto_rating(&self, usuario: i64) -> Result<()> {
        let mut st = self.c.prepare("SELECT DISTINCT concurso FROM historico_rating WHERE usuario = ?1 AND concurso IS NOT NULL")?;
        let cs = st.query_map([usuario], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        drop(st);
        for c in cs {
            if self.concurso(&c).is_ok() {
                self.registrar_rating(usuario, &c, None)?;
            }
        }
        Ok(())
    }

    pub fn restaurar_sessao(&mut self, sid: i64) -> Result<Value> {
        let usuario: i64 = self.c.query_row("SELECT usuario FROM sessoes WHERE id = ?1", [sid], |r| r.get(0)).optional()?.ok_or_else(|| anyhow!("sessão {sid} não existe"))?;
        self.c.execute("UPDATE sessoes SET descartada = NULL WHERE id = ?1", [sid])?;
        self.recalcular_primeiras(usuario, Some(sid))?;
        self.novo_ponto_rating(usuario)?;
        Ok(json!({"ok": true, "sessao": sid}))
    }

    /// Descarta TODAS as partidas do usuário (recomeçar do zero). Também reversível, uma a uma.
    pub fn descartar_historico(&mut self, usuario: i64) -> Result<Value> {
        let t = agora();
        let n = self.c.execute(
            "UPDATE sessoes SET descartada = ?1, fim = COALESCE(fim, ?1), estado = CASE WHEN estado = 'aberta' THEN 'abandonada' ELSE estado END WHERE usuario = ?2 AND descartada IS NULL",
            params![t, usuario],
        )?;
        self.recalcular_primeiras(usuario, None)?;
        self.novo_ponto_rating(usuario)?;
        Ok(json!({"ok": true, "descartadas": n}))
    }

    /// Restaura várias partidas de uma vez (D-055), com uma recontagem só no fim.
    pub fn restaurar_sessoes(&mut self, ids: &[i64]) -> Result<Value> {
        let mut usuarios: Vec<i64> = Vec::new();
        let mut n = 0usize;
        for &sid in ids {
            let u: Option<i64> =
                self.c.query_row("SELECT usuario FROM sessoes WHERE id = ?1 AND descartada IS NOT NULL", [sid], |r| r.get(0)).optional()?;
            let Some(u) = u else { continue };
            n += self.c.execute("UPDATE sessoes SET descartada = NULL WHERE id = ?1", [sid])?;
            if !usuarios.contains(&u) {
                usuarios.push(u);
            }
        }
        for u in usuarios {
            self.recalcular_primeiras(u, None)?;
            self.novo_ponto_rating(u)?;
        }
        Ok(json!({"ok": true, "restauradas": n}))
    }

    /// Partidas do usuário que estão valendo (não descartadas).
    pub fn ativas_do_usuario(&self, usuario: i64) -> Result<Vec<i64>> {
        let mut st = self.c.prepare("SELECT id FROM sessoes WHERE usuario = ?1 AND descartada IS NULL")?;
        let v = st.query_map([usuario], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// O peso de um conjunto de partidas (D-055): quantas respostas, acertos e minutos de
    /// questão há nelas, e quais foram feitas A SÉRIO (`partida_seria`). Serve para o atleta ver
    /// o que está prestes a tirar das contas antes de descartar, e para achar trabalho sério que
    /// ficou descartado.
    pub fn peso_das_partidas(&self, ids: &[i64]) -> Result<Value> {
        let mut st_r = self.c.prepare("SELECT ms, y FROM respostas WHERE sessao = ?1 AND resposta IS NOT NULL")?;
        let mut st_s = self.c.prepare("SELECT inicio FROM sessoes WHERE id = ?1")?;
        let mut por = Vec::new();
        let (mut tot, mut ser) = (Peso::default(), Peso::default());
        let mut ids_serias = Vec::new();
        let mut inicios = Vec::new();
        for &sid in ids {
            let Some(inicio) = st_s.query_row([sid], |r| r.get::<_, i64>(0)).optional()? else { continue };
            let linhas = st_r
                .query_map([sid], |r| Ok((r.get::<_, Option<i64>>(0)?.unwrap_or(0), r.get::<_, Option<f64>>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let ms: Vec<i64> = linhas.iter().map(|(m, _)| *m).collect();
            let p = Peso {
                partidas: 1,
                respondidas: linhas.len(),
                acertos: linhas.iter().filter(|(_, y)| y.map_or(false, |y| y >= 0.5)).count(),
                ms: ms.iter().sum(),
            };
            let seria = partida_seria(&ms);
            tot.somar(&p);
            if seria {
                ser.somar(&p);
                ids_serias.push(sid);
                inicios.push(inicio);
            }
            por.push(json!({"id": sid, "inicio": inicio, "respondidas": p.respondidas, "acertos": p.acertos,
                "minutos": p.ms as f64 / 60_000.0, "mediana_s": mediana(&ms) as f64 / 1000.0, "seria": seria}));
        }
        let mut serias = ser.json();
        serias["ids"] = json!(ids_serias);
        serias["inicios"] = json!(inicios);
        let mut out = tot.json();
        out["serias"] = serias;
        out["por_partida"] = json!(por);
        Ok(out)
    }

    /// Refaz as marcas "1ª resposta" e "conta no rating" depois de descartar/restaurar/devolver
    /// (todas as questões da partida, ou todas as do usuário).
    fn recalcular_primeiras(&mut self, usuario: i64, sessao: Option<i64>) -> Result<()> {
        let questoes: Vec<String> = match sessao {
            Some(s) => {
                let mut st = self.c.prepare("SELECT questao FROM sessao_itens WHERE sessao = ?1 UNION SELECT questao FROM respostas WHERE sessao = ?1")?;
                let v = st.query_map([s], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
                v
            }
            None => {
                let mut st = self.c.prepare("SELECT DISTINCT questao FROM respostas WHERE usuario = ?1")?;
                let v = st.query_map([usuario], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
                v
            }
        };
        self.recalcular_questoes(usuario, &questoes)
    }

    /// Uma questão deixa de ser inédita (D-027, D-028, D-034) por:
    /// - uma resposta válida (fora de partida descartada, não devolvida, não "não alcançada");
    /// - uma resposta de verdade (não em branco) numa partida descartada que MOSTROU o gabarito
    ///   (simulado entregue, ou treino/ranqueada, que mostram na hora);
    /// - a marca de uma partida excluída para sempre (`vistas_guardadas`).
    /// Devolvida e não alcançada não contam em nada. Mesma regra da visão `respostas_vistas`.
    fn recalcular_questoes(&mut self, usuario: i64, questoes: &[String]) -> Result<()> {
        let itens = self.itens()?;
        let de_aula = self.questoes_de_aula()?;
        let tx = self.c.transaction()?;
        {
            let mut st = tx.prepare(
                "SELECT r.id, r.resposta IS NOT NULL, s.descartada IS NOT NULL,
                        COALESCE(s.modo IN ('simulado', 'sob-medida') AND s.estado <> 'finalizada', 0),
                        r.devolvida IS NOT NULL, r.id IN (SELECT id FROM respostas_nao_alcancadas),
                        COALESCE(s.ranqueada, 0), r.sessao IS NULL, r.ranqueada, r.t
                 FROM respostas r LEFT JOIN sessoes s ON s.id = r.sessao WHERE r.usuario = ?1 AND r.questao = ?2 ORDER BY r.t, r.id",
            )?;
            let mut guardada = tx.prepare("SELECT t FROM vistas_guardadas WHERE usuario = ?1 AND questao = ?2")?;
            let mut up = tx.prepare("UPDATE respostas SET primeira = ?1, ranqueada = ?2 WHERE id = ?3")?;
            for q in questoes {
                let conta_tipo = itens.get(q).map_or(false, |it| !it.anulada && (it.tipo == "me" || it.tipo == "ce"));
                let aula_desde = de_aula.get(q).copied();
                let vista_em: Option<i64> = guardada.query_row(params![usuario, q], |r| r.get(0)).optional()?;
                let linhas = st
                    .query_map(params![usuario, q], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, bool>(1)?,
                            r.get::<_, bool>(2)?,
                            r.get::<_, bool>(3)?,
                            r.get::<_, bool>(4)?,
                            r.get::<_, bool>(5)?,
                            r.get::<_, i64>(6)? != 0,
                            r.get::<_, bool>(7)?,
                            r.get::<_, i64>(8)? != 0,
                            r.get::<_, i64>(9)?,
                        ))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                let mut vista = false;
                for (id, respondeu, descartada, prova_sem_entrega, devolvida, nao_alcancada, sessao_ranq, sem_sessao, ranq_atual, t) in linhas {
                    if vista_em.map_or(false, |g| g <= t) {
                        vista = true;
                    }
                    if devolvida || nao_alcancada {
                        continue;
                    }
                    if descartada {
                        vista |= respondeu && !prova_sem_entrega;
                        continue;
                    }
                    let primeira = !vista;
                    // D-042: treino de aula respondido depois de a aula estar na pasta não conta
                    let ranq = if sem_sessao { ranq_atual && primeira } else { sessao_ranq && primeira && conta_tipo && aula_desde.map_or(true, |d| d > t) };
                    up.execute(params![primeira as i32, ranq as i32, id])?;
                    vista = true;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// DEVOLVER (D-034): "não li esta questão". A resposta sai de todas as contas (rating,
    /// domínio, revisão, estatísticas), a questão volta a ser inédita e o gabarito dela deixa de
    /// aparecer. `desfazer` traz de volta. Vale para respostas de partidas já encerradas.
    /// Quem devolve uma questão cujo gabarito leu engana só o próprio rating: a tela avisa.
    pub fn devolver(&mut self, respostas: &[i64], desfazer: bool) -> Result<Value> {
        let t = agora();
        let mut por_usuario: HashMap<i64, HashSet<String>> = HashMap::new();
        let mut n = 0;
        for &rid in respostas {
            let (usuario, questao, estado): (i64, String, Option<String>) = self
                .c
                .query_row(
                    "SELECT r.usuario, r.questao, s.estado FROM respostas r LEFT JOIN sessoes s ON s.id = r.sessao WHERE r.id = ?1",
                    [rid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?
                .ok_or_else(|| anyhow!("resposta {rid} não existe"))?;
            if estado.as_deref() == Some("aberta") {
                bail!("encerre a partida antes de devolver questões dela");
            }
            n += if desfazer {
                self.c.execute("UPDATE respostas SET devolvida = NULL WHERE id = ?1 AND devolvida IS NOT NULL", [rid])?
            } else {
                self.c.execute("UPDATE respostas SET devolvida = ?1 WHERE id = ?2 AND devolvida IS NULL", params![t, rid])?
            };
            por_usuario.entry(usuario).or_default().insert(questao);
        }
        for (u, qs) in por_usuario {
            let qs: Vec<String> = qs.into_iter().collect();
            self.recalcular_questoes(u, &qs)?;
            self.novo_ponto_rating(u)?;
        }
        Ok(json!({"ok": true, "alteradas": n}))
    }

    /// Todas as respostas de uma partida encerrada (para "não li nenhuma destas").
    pub fn devolver_sessao(&mut self, sid: i64, desfazer: bool) -> Result<Value> {
        let ids: Vec<i64> = {
            let mut st = self.c.prepare("SELECT id FROM respostas WHERE sessao = ?1")?;
            let v = st.query_map([sid], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            v
        };
        self.devolver(&ids, desfazer)
    }

    /// EXCLUIR PARA SEMPRE uma partida já descartada (D-034). Some a partida, as respostas, as
    /// correções e os pontos dela no gráfico. Não dá para restaurar. Fica só a marca "esta
    /// questão já foi vista" das que você respondeu vendo o gabarito (`vistas_guardadas`), para o
    /// rating continuar justo; com `devolver`, nem isso (você diz que não leu nenhuma).
    pub fn excluir_sessao(&mut self, sid: i64, devolver: bool) -> Result<Value> {
        let (usuario, descartada): (i64, Option<i64>) = self
            .c
            .query_row("SELECT usuario, descartada FROM sessoes WHERE id = ?1", [sid], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?
            .ok_or_else(|| anyhow!("sessão {sid} não existe"))?;
        if descartada.is_none() {
            bail!("só dá para excluir partida descartada: descarte antes");
        }
        let copia = crate::pasta::backup_antes_de_apagar(&self.pasta)?;
        let (vistas, questoes) = self.excluir_sessoes(usuario, &[sid], devolver)?;
        Ok(json!({"ok": true, "excluidas": 1, "ficaram_vistas": vistas, "questoes": questoes, "copia": copia.map(|p| p.to_string_lossy().to_string())}))
    }

    /// Exclui para sempre TODAS as partidas descartadas do usuário.
    pub fn excluir_descartadas(&mut self, usuario: i64, devolver: bool) -> Result<Value> {
        let ids: Vec<i64> = {
            let mut st = self.c.prepare("SELECT id FROM sessoes WHERE usuario = ?1 AND descartada IS NOT NULL")?;
            let v = st.query_map([usuario], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            v
        };
        if ids.is_empty() {
            return Ok(json!({"ok": true, "excluidas": 0, "ficaram_vistas": 0, "questoes": 0}));
        }
        let copia = crate::pasta::backup_antes_de_apagar(&self.pasta)?;
        let (vistas, questoes) = self.excluir_sessoes(usuario, &ids, devolver)?;
        Ok(json!({"ok": true, "excluidas": ids.len(), "ficaram_vistas": vistas, "questoes": questoes, "copia": copia.map(|p| p.to_string_lossy().to_string())}))
    }

    /// Quantas questões destas partidas ficariam marcadas como vistas se fossem excluídas agora
    /// (para a tela dizer antes de excluir).
    pub fn vistas_das_partidas(&self, sessoes: &[i64]) -> Result<i64> {
        let mut qs = HashSet::new();
        let mut st = self.c.prepare("SELECT DISTINCT questao FROM respostas_vistas WHERE sessao = ?1")?;
        for s in sessoes {
            for q in st.query_map([s], |r| r.get::<_, String>(0))? {
                qs.insert(q?);
            }
        }
        Ok(qs.len() as i64)
    }

    pub fn descartadas_do_usuario(&self, usuario: i64) -> Result<Vec<i64>> {
        let mut st = self.c.prepare("SELECT id FROM sessoes WHERE usuario = ?1 AND descartada IS NOT NULL")?;
        let v = st.query_map([usuario], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Devolve (vistas guardadas, questões tocadas).
    fn excluir_sessoes(&mut self, usuario: i64, sessoes: &[i64], devolver: bool) -> Result<(i64, usize)> {
        let t = agora();
        let mut questoes: HashSet<String> = HashSet::new();
        let tx = self.c.transaction()?;
        let mut guardadas = 0i64;
        for &sid in sessoes {
            {
                let mut st = tx.prepare("SELECT questao FROM sessao_itens WHERE sessao = ?1 UNION SELECT questao FROM respostas WHERE sessao = ?1")?;
                for q in st.query_map([sid], |r| r.get::<_, String>(0))? {
                    questoes.insert(q?);
                }
            }
            if devolver {
                tx.execute("UPDATE respostas SET devolvida = ?1 WHERE sessao = ?2 AND devolvida IS NULL", params![t, sid])?;
            }
            // a marca "já vista" das que tiveram o gabarito à mostra (a mais antiga vale)
            guardadas += tx.execute(
                "INSERT INTO vistas_guardadas (usuario, questao, t)
                 SELECT usuario, questao, MIN(t) FROM respostas_vistas WHERE sessao = ?1 GROUP BY usuario, questao
                 ON CONFLICT (usuario, questao) DO UPDATE SET t = MIN(t, excluded.t)",
                [sid],
            )? as i64;
            tx.execute("DELETE FROM correcoes WHERE resposta IN (SELECT id FROM respostas WHERE sessao = ?1)", [sid])?;
            tx.execute("DELETE FROM respostas WHERE sessao = ?1", [sid])?;
            tx.execute("DELETE FROM sessao_itens WHERE sessao = ?1", [sid])?;
            tx.execute("DELETE FROM historico_rating WHERE sessao = ?1", [sid])?;
            tx.execute("DELETE FROM sessoes WHERE id = ?1 AND usuario = ?2", params![sid, usuario])?;
        }
        tx.commit()?;
        let qs: Vec<String> = questoes.into_iter().collect();
        self.recalcular_questoes(usuario, &qs)?;
        self.novo_ponto_rating(usuario)?;
        Ok((guardadas, qs.len()))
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
                    (SELECT COUNT(*) FROM respostas r WHERE r.sessao = s.id AND r.resposta IS NOT NULL),
                    s.descartada,
                    (SELECT COUNT(*) FROM respostas r WHERE r.sessao = s.id AND r.devolvida IS NOT NULL)
             FROM sessoes s WHERE s.usuario = ?1 ORDER BY s.inicio DESC LIMIT ?2",
        )?;
        let v = st
            .query_map(params![usuario, limite as i64], |r| {
                let nota: Option<String> = r.get(10)?;
                let concurso: Option<String> = r.get(2)?;
                let nota = self.nota_lida(concurso.as_deref(), nota);
                Ok(json!({"id": r.get::<_, i64>(0)?, "modo": r.get::<_, String>(1)?, "concurso": r.get::<_, Option<String>>(2)?,
                    "prova": r.get::<_, Option<String>>(3)?, "inicio": r.get::<_, i64>(4)?, "fim": r.get::<_, Option<i64>>(5)?,
                    "estado": r.get::<_, String>(6)?, "rating_antes": r.get::<_, Option<f64>>(7)?, "rating_depois": r.get::<_, Option<f64>>(8)?,
                    "desempenho": r.get::<_, Option<f64>>(9)?,
                    "nota": nota.map(|n| json!({"pontos": n["pontos"], "max": n["max"], "aprovado": n["aprovado"], "parcial": n["parcial"]})),
                    "itens": r.get::<_, i64>(11)?, "acertos": r.get::<_, i64>(12)?, "respondidas": r.get::<_, i64>(13)?,
                    "descartada": r.get::<_, Option<i64>>(14)?, "devolvidas": r.get::<_, i64>(15)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
}

/// Respostas mínimas para uma partida contar como feita a sério (D-055).
pub const SERIA_MIN_RESPOSTAS: usize = 3;
/// Tempo do meio (mediana) mínimo por questão, em ms, para uma partida contar como a sério.
/// Ler um enunciado de concurso leva mais que isso; abaixo, parece clique sem ler ou teste.
pub const SERIA_MIN_MEDIANA_MS: i64 = 15_000;

/// Partida feita A SÉRIO (D-055): 3 ou mais respostas e mediana de 15 s ou mais por questão.
/// Descartar foi feito para o contrário (partida aberta sem querer, teste, alguém usando a
/// conta: D-027); uma partida a sério que sai das contas apaga a prova do trabalho feito, e
/// por isso a tela mostra os números antes e oferece a volta depois.
pub fn partida_seria(ms_das_respostas: &[i64]) -> bool {
    ms_das_respostas.len() >= SERIA_MIN_RESPOSTAS && mediana(ms_das_respostas) >= SERIA_MIN_MEDIANA_MS
}

fn mediana(v: &[i64]) -> i64 {
    if v.is_empty() {
        return 0;
    }
    let mut s = v.to_vec();
    s.sort_unstable();
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        (s[n / 2 - 1] + s[n / 2]) / 2
    }
}

#[derive(Default)]
struct Peso {
    partidas: usize,
    respondidas: usize,
    acertos: usize,
    ms: i64,
}

impl Peso {
    fn somar(&mut self, o: &Peso) {
        self.partidas += o.partidas;
        self.respondidas += o.respondidas;
        self.acertos += o.acertos;
        self.ms += o.ms;
    }
    fn json(&self) -> Value {
        json!({"partidas": self.partidas, "respondidas": self.respondidas, "acertos": self.acertos,
               "acerto": if self.respondidas > 0 { Some(self.acertos as f64 / self.respondidas as f64) } else { None },
               "minutos": self.ms as f64 / 60_000.0})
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
