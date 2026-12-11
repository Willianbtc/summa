//! ANÁLISE: modelos do usuário, rating, previsão, revisão FSRS, pontos fracos e plano do dia.

use crate::banco::{Banco, ItemInfo};
use crate::importar::agora;
use anyhow::Result;
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use summa_motor::estrategia::{calibrar_ce, estimar_redacao, mediana, orcamento_de_tempo, prior_redacao, situacao_ritmo};
use summa_motor::estudo::{horizonte, projetar, valor_do_estudo_com, Horizonte, ID_REDACAO};
use summa_motor::fsrs::{self, OpcoesAgenda, Revisao};
use summa_motor::liga::{self, Rating};
use summa_motor::medida::Evento;
use summa_motor::meta::metacognicao;
use summa_motor::num::DIA_MS;
use summa_motor::previsao::{prever, OpcoesPrevisao};
use summa_motor::spec::{cobertura_por_disciplina, sobreposicao};
use summa_motor::{Concurso, Modelo};

/// Peso de uma resposta repetida no modelo de conhecimento (pode ser memória do gabarito).
pub const W_REPETIDA: f64 = 0.35;

#[derive(Debug, Clone, Serialize)]
pub struct Resp {
    pub id: i64,
    pub sessao: Option<i64>,
    pub questao: String,
    pub resposta: Option<String>,
    pub y: Option<f64>,
    pub certeza: Option<u8>,
    pub causa: Option<String>,
    pub ms: Option<i64>,
    pub t: i64,
    pub ordem: Option<i64>,
    pub ranqueada: bool,
    pub primeira: bool,
    pub modo: Option<String>,
}

impl Banco {
    pub fn respostas_usuario(&self, usuario: i64) -> Result<Vec<Resp>> {
        let mut st = self.c.prepare(
            "SELECT id, sessao, questao, resposta, y, certeza, causa, ms, t, ordem, ranqueada, primeira, modo
             FROM respostas_validas WHERE usuario = ?1 ORDER BY t, id",
        )?;
        let v = st
            .query_map([usuario], |r| {
                Ok(Resp {
                    id: r.get(0)?,
                    sessao: r.get(1)?,
                    questao: r.get(2)?,
                    resposta: r.get(3)?,
                    y: r.get(4)?,
                    certeza: r.get::<_, Option<i64>>(5)?.map(|x| x as u8),
                    causa: r.get(6)?,
                    ms: r.get(7)?,
                    t: r.get(8)?,
                    ordem: r.get(9)?,
                    ranqueada: r.get::<_, i64>(10)? != 0,
                    primeira: r.get::<_, i64>(11)? != 0,
                    modo: r.get(12)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
}

/// A resposta entra no modelo? (discursiva ainda sem correção não entra; anulada não entra)
fn evento_de(r: &Resp, it: &ItemInfo, w: f64) -> Option<Evento> {
    if it.anulada {
        return None;
    }
    let pendente = (it.tipo == "disc" || it.tipo == "red") && r.y.is_none();
    if pendente {
        return None;
    }
    let (disc, no) = it.chave();
    Some(Evento { t: r.t, disc, no, y: r.y, cz: r.certeza, c: it.c, b: it.b, vb: it.vb, w, foco: escolhida(r.modo.as_deref()) })
}

/// Rating de uma disciplina: θ equivalente nas vagas dela, com a incerteza honesta (a camada
/// da disciplina é uma só para os assuntos dela; o geral entra pela carga). D-059.
pub fn rating_da_disciplina(m: &Modelo, cc: &Concurso, di: usize, ativo: bool, t: i64) -> Rating {
    let tp = m.theta_disciplina(cc, di, t);
    liga::rating_de(tp.theta, tp.sd, tp.esperado, 0, ativo)
}

/// D-059: o assunto desta resposta foi escolhido pelo próprio atleta (ranqueada por matéria,
/// treino por filtro, caderno, aula; D-060: ou respondida com dicas da IA, "ajuda")? Então ela mede a disciplina e o nó, nunca o nível geral:
/// quem treina só a matéria em que é forte não sobe nas outras por tabela. Ranqueada geral,
/// simulado, Fluxo, revisão e pontos fracos têm o assunto escolhido pelo edital ou pelo
/// algoritmo e continuam medindo tudo.
pub fn escolhida(modo: Option<&str>) -> bool {
    matches!(modo, Some("materia" | "treino" | "caderno" | "aula" | "ajuda"))
}

/// Modelo de CONHECIMENTO: todas as respostas (repetidas pesam menos).
pub fn modelo_conhecimento(resps: &[Resp], itens: &HashMap<String, ItemInfo>) -> Modelo {
    let evs: Vec<Evento> = resps
        .iter()
        .filter_map(|r| itens.get(&r.questao).and_then(|it| evento_de(r, it, if r.primeira { 1.0 } else { W_REPETIDA })))
        .collect();
    Modelo::replay(&evs)
}

/// Com menos respostas medidas NOS ASSUNTOS DO EDITAL do que isto, a chance de aprovação do
/// concurso não aparece (seria só o ponto de partida do modelo).
pub const MEDIDAS_MOSTRAR: usize = 10;
/// A partir daqui a chance fica firme, se a prova também estiver coberta (ver `SEM_MEDIDA_MAX`).
pub const MEDIDAS_FIRME: usize = 30;
/// Fração máxima da prova (em pontos) em disciplinas sem NENHUMA resposta medida para a chance
/// ser chamada de firme.
pub const SEM_MEDIDA_MAX: f64 = 0.10;
/// Um nó só representa um assunto do edital (para dizer se a disciplina foi medida) se tiver
/// pelo menos esta fração das questões do assunto.
pub const NO_MINIMO: f64 = 0.10;

/// Quanto da prova de um concurso as respostas do atleta já mediram (D-062).
///
/// O modelo de conhecimento tem uma camada geral comum a todos os concursos: o que se sabe de
/// crase no BB vale para a crase do INSS. Por isso uma disciplina que o atleta nunca respondeu
/// ainda tem estimativa: o candidato médio, puxado pelo nível geral dele. Isso é suposição, não
/// medida. Esta conta separa as duas coisas: só valem as 1ªs respostas cujo nó cai nos assuntos
/// DESTE edital, e cada disciplina da prova sem nenhuma delas é listada com o peso que tem.
#[derive(Debug, Clone, Serialize)]
pub struct MedidaDoConcurso {
    /// 1ªs respostas que caem nos assuntos deste edital.
    pub medidas: usize,
    /// Por disciplina do edital (mesma ordem de `cc.disc`).
    pub por_disciplina: Vec<usize>,
    /// Disciplinas que valem ponto e não têm nenhuma resposta medida: (nome, fração da prova).
    pub sem_medida: Vec<(String, f64)>,
    pub fracao_sem_medida: f64,
    /// A chance de aprovação já é número (e não "—").
    pub mostrar: bool,
    /// A chance de aprovação já é medida firme, e não provisória.
    pub firme: bool,
}

pub fn medida_do_concurso(cc: &Concurso, resps: &[Resp], itens: &HashMap<String, ItemInfo>) -> MedidaDoConcurso {
    let nd = cc.disc.len();
    let mut nos: Vec<HashSet<String>> = vec![HashSet::new(); nd];
    let mut peso = vec![0.0; nd];
    for v in cc.vagas() {
        if v.d >= nd {
            continue;
        }
        peso[v.d] += v.w.max(0.0);
        // o mapa traz até 6 nós por assunto, contados nas questões do concurso; um nó com uma
        // ou outra questão classificada de passagem não faz a disciplina "medida"
        let ks = cc.chaves(&v.a);
        let soma: f64 = ks.iter().map(|k| k.peso.max(0.0)).sum::<f64>();
        for k in ks {
            if soma <= 0.0 || k.peso.max(0.0) / soma >= NO_MINIMO {
                nos[v.d].insert(k.no);
            }
        }
    }
    let mut por_disciplina = vec![0usize; nd];
    let mut medidas = 0;
    for r in resps.iter().filter(|r| r.primeira) {
        let Some(it) = itens.get(&r.questao) else { continue };
        // a mesma regra do modelo: anulada e discursiva sem correção não medem
        if evento_de(r, it, 1.0).is_none() {
            continue;
        }
        let no = it.chave().1;
        let mut ds: HashSet<usize> = nos.iter().enumerate().filter(|(_, ns)| ns.contains(&no)).map(|(d, _)| d).collect();
        // questão do próprio concurso conta sempre na disciplina dela
        if it.concurso.as_deref() == Some(cc.id()) {
            if let Some(a) = it.assunto.as_ref().and_then(|a| cc.ass.get(a)) {
                ds.insert(a.disc);
            }
        }
        for &d in &ds {
            if d < nd {
                por_disciplina[d] += 1;
            }
        }
        medidas += !ds.is_empty() as usize;
    }
    let total: f64 = peso.iter().sum::<f64>().max(1e-9);
    let sem_medida: Vec<(String, f64)> = (0..nd)
        .filter(|&d| peso[d] > 0.0 && por_disciplina[d] == 0)
        .map(|d| (cc.disc[d].nome.clone(), peso[d] / total))
        .collect();
    let fracao_sem_medida = sem_medida.iter().map(|(_, f)| f).sum::<f64>();
    MedidaDoConcurso {
        medidas,
        por_disciplina,
        firme: medidas >= MEDIDAS_FIRME && fracao_sem_medida <= SEM_MEDIDA_MAX,
        mostrar: medidas >= MEDIDAS_MOSTRAR,
        sem_medida,
        fracao_sem_medida,
    }
}

impl MedidaDoConcurso {
    /// As disciplinas sem medida para a tela: [{nome, fracao}], da que mais pesa para a que menos.
    pub fn sem_medida_json(&self) -> Value {
        let mut v = self.sem_medida.clone();
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        json!(v.iter().map(|(n, f)| json!({"nome": n, "fracao": f})).collect::<Vec<_>>())
    }
}

/// A chance de acerto que o modelo de conhecimento dava a cada resposta ANTES dela (replay
/// prequencial: prevê, depois aprende). `None` = a resposta não entra no modelo. É a base das
/// descobertas sobre a rotina (D-054): resíduo = acerto − esta chance.
pub fn previsoes(resps: &[Resp], itens: &HashMap<String, ItemInfo>) -> Vec<Option<f64>> {
    let mut evs: Vec<(usize, Evento)> = resps
        .iter()
        .enumerate()
        .filter_map(|(k, r)| itens.get(&r.questao).and_then(|it| evento_de(r, it, if r.primeira { 1.0 } else { W_REPETIDA })).map(|e| (k, e)))
        .collect();
    evs.sort_by_key(|(_, e)| e.t); // estável: a mesma ordem do replay
    let mut m = Modelo::novo();
    let mut out = vec![None; resps.len()];
    for (k, e) in &evs {
        out[*k] = Some(m.observar(e));
    }
    out
}

/// Modelo RANQUEADO: só a primeira resposta a cada questão, em sessão ranqueada.
pub fn modelo_ranqueado(resps: &[Resp], itens: &HashMap<String, ItemInfo>, excluir_sessao: Option<i64>) -> Modelo {
    let evs: Vec<Evento> = resps
        .iter()
        .filter(|r| r.ranqueada && r.primeira && (excluir_sessao.is_none() || r.sessao != excluir_sessao))
        .filter_map(|r| itens.get(&r.questao).and_then(|it| evento_de(r, it, 1.0)))
        .collect();
    Modelo::replay(&evs)
}

impl Banco {
    /// Redações corrigidas do usuário: (instante, nota / máximo). Vêm das correções de questões
    /// de redação (ou marcadas `"tipo": "redacao"` no bloco da IA) e da nota de redação lançada
    /// ao entregar um simulado.
    pub fn redacoes_corrigidas(&self, usuario: i64) -> Result<Vec<(i64, f64)>> {
        let mut out = Vec::new();
        {
            let mut st = self.c.prepare(
                "SELECT c.t, c.nota, c.max FROM correcoes c LEFT JOIN questoes q ON q.id = c.questao
                 WHERE c.usuario = ?1 AND (q.tipo = 'red' OR json_extract(c.dados, '$.tipo') IN ('red', 'redacao'))",
            )?;
            let v = st.query_map([usuario], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?)))?;
            for x in v {
                let (t, n, m) = x?;
                if m > 0.0 {
                    out.push((t, (n / m).clamp(0.0, 1.0)));
                }
            }
        }
        let mut st = self.c.prepare(
            "SELECT COALESCE(fim, inicio), redacao_nota, concurso FROM sessoes WHERE usuario = ?1 AND redacao_nota IS NOT NULL AND descartada IS NULL",
        )?;
        let v = st.query_map([usuario], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, Option<String>>(2)?)))?;
        for x in v {
            let (t, n, c) = x?;
            let max = c.and_then(|c| self.concurso(&c).ok()).and_then(|cc| cc.spec.redacao.as_ref().map(|r| r.pontos)).unwrap_or(100.0);
            if max > 0.0 {
                out.push((t, (n / max).clamp(0.0, 1.0)));
            }
        }
        out.sort_by_key(|x| x.0);
        Ok(out)
    }

    /// O que a previsão precisa saber do atleta além do modelo (D-032): o nível de redação e,
    /// onde a errada desconta, a calibração da certeza no formato da prova (só 1ªs respostas).
    pub fn contexto_previsao(&self, usuario: i64, cc: &Concurso, resps: &[Resp], itens: &HashMap<String, ItemInfo>, t: i64) -> Result<OpcoesPrevisao> {
        let mut o = OpcoesPrevisao::em(t);
        if cc.spec.redacao.is_some() {
            o.redacao = Some(estimar_redacao(&self.redacoes_corrigidas(usuario)?, t, prior_redacao(cc)));
        }
        if cc.spec.pontuacao.errada < 0.0 {
            let tipo = cc.spec.formato.tipo.as_str();
            let dados: Vec<(f64, u8)> = resps
                .iter()
                .filter(|r| r.primeira)
                .filter_map(|r| {
                    let it = itens.get(&r.questao)?;
                    (it.tipo == tipo && !it.anulada).then_some(())?;
                    Some((r.y.filter(|y| *y == 0.0 || *y == 1.0)?, r.certeza?))
                })
                .collect();
            o.calib = Some(calibrar_ce(&dados, &cc.spec.pontuacao));
        }
        Ok(o)
    }

    /// Data da prova (oficial ou fictícia conservadora) para um usuário e concurso.
    pub fn horizonte(&self, usuario: i64, cc: &Concurso) -> Result<Horizonte> {
        let u = self.usuario(usuario)?;
        let inicio = u.config.get(format!("inicio_plano:{}", cc.id())).and_then(|x| x.as_i64()).unwrap_or(u.criado);
        let oficial = cc.spec.data_prova.as_deref().and_then(data_ms);
        Ok(horizonte(oficial, inicio, agora()))
    }

    /// Fez simulado completo deste concurso nos últimos 21 dias? (exigência de Mestre ou acima)
    /// Completo = com tamanho de prova do edital (D-042): treino de aula de 3 questões não vale.
    pub fn ativo_em_simulado(&self, usuario: i64, concurso: &str) -> Result<bool> {
        self.simulado_completo_desde(usuario, concurso, agora() - liga::DIAS_ATIVIDADE * DIA_MS as i64)
    }

    /// Terminou um simulado completo deste concurso desde o instante `desde` (ms)?
    pub fn simulado_completo_desde(&self, usuario: i64, concurso: &str, desde: i64) -> Result<bool> {
        let mut st = self.c.prepare(
            "SELECT nota FROM sessoes WHERE usuario = ?1 AND concurso = ?2 AND modo IN ('simulado','sob-medida') AND estado = 'finalizada' AND descartada IS NULL AND fim >= ?3",
        )?;
        let notas = st.query_map(params![usuario, concurso, desde], |r| r.get::<_, Option<String>>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(notas.into_iter().any(|n| self.nota_lida(Some(concurso), n).map_or(false, |v| v["parcial"] == false)))
    }

    pub fn rating(&self, usuario: i64, concurso: &str, excluir_sessao: Option<i64>) -> Result<Rating> {
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let m = modelo_ranqueado(&resps, &itens, excluir_sessao);
        Ok(liga::rating(&m, &cc, self.ativo_em_simulado(usuario, concurso)?, agora()))
    }

    /// Rating de uma disciplina do edital (índice em `cc.disc`), o mesmo do painel (D-059).
    pub fn rating_disciplina(&self, usuario: i64, concurso: &str, di: usize) -> Result<Rating> {
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let m = modelo_ranqueado(&resps, &itens, None);
        Ok(rating_da_disciplina(&m, &cc, di, self.ativo_em_simulado(usuario, concurso)?, agora()))
    }

    pub fn registrar_rating(&self, usuario: i64, concurso: &str, sessao: Option<i64>) -> Result<Rating> {
        let r = self.rating(usuario, concurso, None)?;
        self.c.execute(
            "INSERT INTO historico_rating (usuario, concurso, t, rating, theta, sd, sessao) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![usuario, concurso, agora(), r.r, r.theta, r.sd, sessao],
        )?;
        Ok(r)
    }

    /// Agenda FSRS de todas as questões já respondidas.
    pub fn agenda_revisao(&self, usuario: i64, prova: Option<i64>) -> Result<Vec<fsrs::ItemAgenda>> {
        let itens = self.itens()?;
        let irmas = self.irmas_da_revisao(usuario)?;
        let revs: Vec<Revisao> = self
            .respostas_usuario(usuario)?
            .into_iter()
            .filter_map(|r| {
                // D-044: a resposta a uma irmã servida na revisão é uma revisão do cartão da original
                let q = r.sessao.and_then(|s| irmas.get(&(s, r.questao.clone()))).cloned().unwrap_or_else(|| r.questao.clone());
                let it = itens.get(&q)?;
                if it.anulada || ((it.tipo == "disc" || it.tipo == "red") && r.y.is_none()) {
                    return None;
                }
                Some(Revisao { t: r.t, no: it.chave().1, q, y: r.y, cz: r.certeza })
            })
            .collect();
        Ok(fsrs::agenda(&revs, &OpcoesAgenda::em(agora(), prova)))
    }

    /// (partida, irmã) → original, de todas as revisões com questão irmã do usuário (D-044),
    /// também as que o fluxo intercalou (D-049).
    pub fn irmas_da_revisao(&self, usuario: i64) -> Result<HashMap<(i64, String), String>> {
        let mut st = self.c.prepare("SELECT id, extra FROM sessoes WHERE usuario = ?1 AND modo IN ('revisao', 'fluxo') AND extra IS NOT NULL")?;
        let linhas = st.query_map([usuario], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut out = HashMap::new();
        for (sid, e) in linhas {
            let Ok(v) = serde_json::from_str::<Value>(&e) else { continue };
            if let Some(m) = v.get("irmas").and_then(|m| m.as_object()) {
                for (irma, orig) in m {
                    if let Some(o) = orig.as_str() {
                        out.insert((sid, irma.clone()), o.to_string());
                    }
                }
            }
        }
        Ok(out)
    }

    /// O painel do atleta: tudo o que a tela inicial mostra, calculado na hora.
    pub fn painel(&self, usuario: i64, concurso: &str) -> Result<Value> {
        let t = agora();
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let mk = modelo_conhecimento(&resps, &itens);
        let mr = modelo_ranqueado(&resps, &itens, None);
        let ativo = self.ativo_em_simulado(usuario, concurso)?;
        let rating = liga::rating(&mr, &cc, ativo, t);
        let hz = self.horizonte(usuario, &cc)?;
        let mc_cc = medida_do_concurso(&cc, &resps, &itens);

        // previsão hoje (modelo de conhecimento: é o que você sabe, não só o ranqueado), com as
        // regras do edital que dependem do atleta: redação e certo/errado (D-032)
        let mut o = self.contexto_previsao(usuario, &cc, &resps, &itens, t)?;
        o.n = 4000;
        let hoje = prever(&mk, &cc, &o);
        // projeção para o dia da prova
        let serie = self.serie_theta(usuario, concurso)?;
        let pj = projetar(&serie, hz.dias);
        let mut o2 = o.clone();
        o2.ajuste_global = pj.ganho;
        o2.sd_extra = pj.sd_extra;
        let no_dia = prever(&mk, &cc, &o2);

        // onde o estudo rende mais
        let mut ov = o.clone();
        ov.n = 800;
        let (_, valor) = valor_do_estudo_com(&mk, &cc, &ov, 0.5);

        // D-049: o tutor (o que mais rende AGORA, por minuto) — o "Próximo passo" da tela
        let mut ctx_t = self.contexto_tutor(usuario, &cc, &resps, t)?;
        let mut ot = o.clone();
        ot.n = 1500;
        ctx_t.valor_ponto = summa_motor::tutor::valor_do_ponto(&mk, &cc, &ot);
        let ix_t = summa_motor::tutor::indices(&mk, &cc, &ctx_t);
        let tutor = crate::fluxo::resumo_tutor(&cc, &ctx_t, &ix_t, 10);

        // disciplinas: domínio, rating da disciplina, questões disponíveis
        let mut disciplinas = Vec::new();
        let vagas = cc.vagas();
        for (di, d) in cc.disc.iter().enumerate() {
            let vs: Vec<_> = vagas.iter().filter(|v| v.d == di).collect();
            let wt: f64 = vs.iter().map(|v| v.w).sum::<f64>().max(1e-9);
            let mut dom = 0.0;
            for v in &vs {
                dom += v.w / wt * mk.dominio(&cc, &v.a, t).p;
            }
            // D-059: a mesma conta do rating geral, só com as vagas da disciplina
            let rd = rating_da_disciplina(&mr, &cc, di, ativo, t);
            let assuntos: Vec<Value> = cc
                .spec
                .disciplinas
                .get(di)
                .map(|sd| {
                    sd.assuntos
                        .iter()
                        .map(|a| {
                            let dm = mk.dominio(&cc, &a.id, t);
                            json!({"id": a.id, "nome": a.nome, "dominio": dm.p, "saber": dm.saber, "sd": dm.sd,
                                   "incidencia": a.incidencia, "edital": a.edital,
                                   "esperadas": vagas.iter().filter(|v| v.a == a.id).map(|v| v.esperadas).sum::<f64>()})
                        })
                        .collect()
                })
                .unwrap_or_default();
            disciplinas.push(json!({"id": d.id, "nome": d.nome, "questoes_prova": d.n, "peso": d.peso, "dominio": dom,
                "rating": rd.r, "faixa": rd.faixa, "assuntos": assuntos, "medidas": mc_cc.por_disciplina.get(di).copied().unwrap_or(0)}));
        }

        // revisão FSRS
        let agenda = self.agenda_revisao(usuario, Some(hz.prova))?;
        let fim_dia = fim_do_dia(t);
        let fila = fsrs::fila(&agenda, fim_dia);
        let importantes = fila.iter().filter(|x| x.importante).count();

        // números do atleta
        let hoje_ini = fim_dia - DIA_MS as i64;
        let feitas_hoje = resps.iter().filter(|r| r.t >= hoje_ini).count();
        let dadas: Vec<&Resp> = resps.iter().filter(|r| r.y.is_some()).collect();
        let acerto = if dadas.is_empty() { None } else { Some(dadas.iter().map(|r| r.y.unwrap()).sum::<f64>() / dadas.len() as f64) };
        let mc = metacognicao(&resps.iter().filter_map(|r| Some((r.y?, r.certeza?))).collect::<Vec<_>>());
        let dias_ativos_30 = {
            let desde = t - 30 * DIA_MS as i64;
            let mut dias: Vec<i64> = resps.iter().filter(|r| r.t >= desde).map(|r| r.t / DIA_MS as i64).collect();
            dias.sort();
            dias.dedup();
            dias.len()
        };
        // inéditas que servem ao concurso: as dele e as da mesma banca nos assuntos do edital (D-043)
        let pool = self.pool(concurso)?;
        let com_banca = self.usa_pool_banca(usuario);
        let vistas = self.vistas_do_usuario(usuario)?;
        let (disponiveis, disponiveis_banca, disponiveis_reserva) = self.ineditas_para(usuario, concurso, &itens, &vistas)?;
        let historico = self.historico_rating(usuario, concurso)?;
        let ritmo = ritmo(&cc, &resps, &pool, t);
        // Quanto o modelo já MEDIU: só a 1ª resposta a cada questão é medida limpa; e, para a
        // chance DESTE concurso, só as que caem nos assuntos do edital dele (D-062).
        let medidas_todas = resps.iter().filter(|r| r.primeira).count();
        let medidas = mc_cc.medidas;
        // D-048: o ensaio geral da semana da prova já foi feito? (simulado completo nos 5 dias antes da prova)
        let ensaio_feito = hz.fase == "semana-da-prova" && self.simulado_completo_desde(usuario, concurso, hz.prova - 5 * DIA_MS as i64)?;
        let mut plano = plano_do_dia(&hz, fila.len(), importantes, disponiveis, &valor, feitas_hoje, medidas, ensaio_feito);
        if let Some(ts) = plano["tarefas"].as_array_mut() {
            for tf in ts.iter_mut().filter(|tf| tf["tipo"] == "fluxo") {
                let nomes: Vec<String> = ix_t.iter().take(3).map(|x| x.nome.clone()).collect();
                tf["detalhe"] = json!(nomes.join(" · "));
            }
        }
        // redação que elimina e nunca foi medida: tarefa própria (antes do treino)
        if let (Some(rd), Some(est)) = (cc.spec.redacao.as_ref().filter(|r| r.pontos > 0.0), o.redacao) {
            if !est.medida && hz.fase != "vespera" {
                if let Some(ts) = plano["tarefas"].as_array_mut() {
                    let p_ok = hoje.redacao.as_ref().map_or(0.0, |r| r.p_ok);
                    let pos = ts.iter().position(|t| t["tipo"] == "fluxo").unwrap_or(ts.len());
                    ts.insert(pos, json!({"tipo": "redacao", "titulo": "Escrever uma redação no tempo da prova e corrigir com a IA",
                        "detalhe": format!("A redação vale {} e elimina abaixo de {}.", rd.pontos, rd.minimo),
                        "porque": format!("Nenhuma redação corrigida: o Summa supõe {:.0}% de chance de você passar no mínimo, e isso pesa na sua chance de aprovação. Cada redação corrigida troca a suposição pela sua medida.", p_ok * 100.0)}));
                }
            }
        }

        // D-063: o próximo passo que o treinador decide (o mesmo que a tela de resultado mostra)
        // e a baixa no plano do dia: o que já foi feito hoje aparece feito
        let proximo = self.proximo_passo(usuario, concurso)?;
        if let Some(ts) = plano["tarefas"].as_array_mut() {
            let dia = &proximo["dia"];
            let feitas = dia["feitas"].as_u64().unwrap_or(0);
            for tf in ts.iter_mut() {
                match tf["tipo"].as_str() {
                    Some("fluxo") => {
                        let meta = dia["meta"].as_u64().unwrap_or(0);
                        tf["quantidade"] = json!(meta);
                        tf["titulo"] = json!(if hz.fase == "semana-da-prova" && hz.dias < 3.0 {
                            format!("Fluxo curto: {meta} questões")
                        } else {
                            format!("Fluxo: {meta} questões hoje, em blocos, cada uma escolhida pelo tutor")
                        });
                        tf["progresso"] = json!(feitas);
                        tf["feito"] = json!(meta > 0 && feitas >= meta);
                    }
                    Some("avulsa") => {
                        let n = dia["ranqueadas_meta"].as_u64().unwrap_or(0);
                        let r = dia["ranqueadas"].as_u64().unwrap_or(0);
                        tf["quantidade"] = json!(n);
                        tf["progresso"] = json!(r);
                        tf["feito"] = json!(n > 0 && r >= n);
                    }
                    Some("revisao") => {
                        let p = proximo["pendencias"]["hoje"].as_u64().unwrap_or(0);
                        let mut partes: Vec<String> = tf["detalhe"].as_str().filter(|s| !s.is_empty()).map(|s| vec![s.to_string()]).unwrap_or_default();
                        if p > 0 {
                            partes.push(format!("{p} {} (erros e chutes, na própria questão)", if p == 1 { "pendência" } else { "pendências" }));
                        }
                        partes.push("o Fluxo já intercala todas".into());
                        tf["detalhe"] = json!(partes.join(" · "));
                    }
                    Some("simulado") => {
                        let janela = if hz.fase == "reta-final" { 3 } else { 7 };
                        tf["feito"] = json!(self.simulado_completo_desde(usuario, concurso, t - janela * DIA_MS as i64)?);
                    }
                    _ => {}
                }
            }
        }

        // D-055: trabalho feito a sério que está fora das contas (partidas descartadas)
        let guardado = {
            let ids = self.descartadas_do_usuario(usuario)?;
            if ids.is_empty() {
                Value::Null
            } else {
                let p = self.peso_das_partidas(&ids)?;
                if p["serias"]["respondidas"].as_u64().unwrap_or(0) > 0 { p["serias"].clone() } else { Value::Null }
            }
        };

        Ok(json!({
            "guardado": guardado,
            "concurso": {"id": cc.id(), "nome": cc.spec.nome, "curto": cc.spec.curto, "banca": cc.spec.banca, "cargo": cc.spec.cargo,
                         "data_prova": cc.spec.data_prova, "duracao_min": cc.spec.duracao_min, "classificacao": cc.spec.classificacao},
            "horizonte": hz,
            "rating": rating,
            "faixas": liga::significado_faixas(cc.disc.first().map_or(0.2, |d| d.c)),
            "previsao_hoje": hoje,
            "previsao_dia_da_prova": no_dia,
            "projecao": pj,
            "valor_estudo": valor.iter().take(10).collect::<Vec<_>>(),
            "tutor": tutor,
            "disciplinas": disciplinas,
            "revisao": {"hoje": fila.len(), "importantes": importantes, "total": agenda.len()},
            "numeros": {"respondidas": resps.len(), "medidas": medidas, "medidas_todas": medidas_todas,
                        "previsao_mostrar": mc_cc.mostrar, "previsao_firme": mc_cc.firme,
                        "sem_medida": mc_cc.sem_medida_json(), "fracao_sem_medida": mc_cc.fracao_sem_medida, "hoje": feitas_hoje, "acerto": acerto, "dias_ativos_30": dias_ativos_30,
                        "disponiveis_ineditas": disponiveis, "disponiveis_mesma_banca": disponiveis_banca, "disponiveis_reserva": disponiveis_reserva, "pool_banca": com_banca,
                        "auditoria": auditoria(&mk), "auditoria_dificuldade": auditoria_dificuldade(&resps, &itens)},
            "metacognicao": mc,
            "ritmo": ritmo,
            "armadilhas": self.armadilhas(&resps, &itens)?,
            "estrategia_ce": o.calib,
            "id_redacao": ID_REDACAO,
            "historico_rating": historico,
            "plano": plano,
            "proximo": proximo,
        }))
    }

    /// Questões que o usuário já viu (a única pergunta "já viu?" do programa: `questoes_vistas`).
    pub fn vistas_do_usuario(&self, usuario: i64) -> Result<HashSet<String>> {
        let mut st = self.c.prepare("SELECT DISTINCT questao FROM questoes_vistas WHERE usuario = ?1")?;
        let v = st.query_map([usuario], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<HashSet<_>>>()?;
        Ok(v)
    }

    /// Inéditas que servem a um concurso: as dele e, com o pool ligado, as da mesma banca nos
    /// assuntos do edital (D-043). Devolve (total, das quais de outros concursos, reserva): a
    /// reserva são as inéditas de outra banca ou de outro formato nos assuntos do edital, que o
    /// Fluxo usa quando as do assunto acabam (D-057); não entram no total.
    pub fn ineditas_para(&self, usuario: i64, concurso: &str, itens: &HashMap<String, ItemInfo>, vistas: &HashSet<String>) -> Result<(i64, i64, i64)> {
        let pool = self.pool(concurso)?;
        let com_banca = self.usa_pool_banca(usuario);
        let (mut total, mut da_banca) = (0i64, 0i64);
        let valida = |id: &str| itens.get(id).map_or(false, |it| !it.anulada && (it.tipo == "me" || it.tipo == "ce") && !vistas.contains(id));
        for (id, (_, propria)) in &pool.mapa {
            if !valida(id) || !(*propria || com_banca) {
                continue;
            }
            total += 1;
            da_banca += (!*propria) as i64;
        }
        let reserva = if com_banca { pool.reserva.keys().filter(|id| valida(id)).count() as i64 } else { 0 };
        Ok((total, da_banca, reserva))
    }

    /// Qual concurso? (D-056) Todos os concursos do banco vistos com a MESMA medida do atleta:
    /// o modelo mede nós da taxonomia, não concursos, então o que ele já sabe vale em todos.
    /// Para cada um: a prova (banca, data, questões), o acerto previsto numa questão média do
    /// edital, a chance de aprovação (só com 10+ respostas inéditas, como no painel, D-030), as
    /// inéditas à disposição e quanto da prova cai nos mesmos nós do concurso ativo.
    pub fn comparar_concursos(&self, usuario: i64) -> Result<Value> {
        let t = agora();
        let u = self.usuario(usuario)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let mk = modelo_conhecimento(&resps, &itens);
        let medidas = resps.iter().filter(|r| r.primeira).count();
        let vistas = self.vistas_do_usuario(usuario)?;
        let ativo = u.concurso_ativo.as_deref().and_then(|id| self.concurso(id).ok());
        let todos: Vec<_> = self.listar_concursos()?.into_iter().filter_map(|rc| self.concurso(&rc.id).ok().map(|cc| (rc, cc))).collect();
        let mut out = Vec::new();
        for (rc, cc) in &todos {
            let cc = cc.clone();
            let hz = self.horizonte(usuario, &cc)?;
            let vagas = cc.vagas();
            let wt: f64 = vagas.iter().map(|v| v.w).sum::<f64>().max(1e-9);
            let dominio: f64 = vagas.iter().map(|v| v.w * mk.dominio(&cc, &v.a, t).p).sum::<f64>() / wt;
            // D-062: o número só aparece com respostas nos assuntos DESTE edital
            let mc_cc = medida_do_concurso(&cc, &resps, &itens);
            let previsao = if mc_cc.mostrar {
                let mut o = self.contexto_previsao(usuario, &cc, &resps, &itens, t)?;
                o.n = 2000;
                let p = prever(&mk, &cc, &o);
                json!({"p_aprov": p.p_aprov, "p_imed": p.p_imed, "p_elim": p.p_elim, "nota": p.quantis.p50, "p10": p.quantis.p10,
                       "p90": p.quantis.p90, "max": p.max, "corte": p.corte, "meta": p.meta.aprovacao})
            } else {
                Value::Null
            };
            let (ineditas, da_banca, reserva) = self.ineditas_para(usuario, &rc.id, &itens, &vistas)?;
            // para quem ainda não escolheu: o que estudar para este serve também para quais (D-058)
            let mut parecidos: Vec<Value> = todos
                .iter()
                .filter(|(o, _)| o.id != rc.id)
                .map(|(o, occ)| json!({"id": o.id, "curto": if o.curto.is_empty() { &o.nome } else { &o.curto }, "sobreposicao": sobreposicao(&cc, occ)}))
                .collect();
            parecidos.sort_by(|a, b| b["sobreposicao"].as_f64().partial_cmp(&a["sobreposicao"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
            let (sobre, comum) = match &ativo {
                Some(a) if a.id() != cc.id() => {
                    let cob = cobertura_por_disciplina(a, &cc);
                    let comum: Vec<Value> = cc.disc.iter().zip(&cob).filter(|(_, c)| **c >= 0.5).map(|(d, c)| json!({"nome": d.nome, "cobertura": c})).collect();
                    (Some(sobreposicao(a, &cc)), comum)
                }
                _ => (None, Vec::new()),
            };
            out.push(json!({
                "id": rc.id, "nome": rc.nome, "curto": rc.curto, "banca": rc.banca, "cargo": rc.cargo,
                "ativo": ativo.as_ref().map_or(false, |a| a.id() == cc.id()),
                "data_prova": rc.data_prova, "horizonte": hz,
                "questoes_prova": cc.disc.iter().map(|d| d.n).sum::<f64>(), "disciplinas": cc.disc.len(),
                "redacao": cc.spec.redacao.as_ref().map_or(false, |r| r.pontos > 0.0),
                "errada_desconta": cc.spec.pontuacao.errada < 0.0,
                "dominio": dominio, "previsao": previsao,
                "medidas": mc_cc.medidas, "previsao_firme": mc_cc.firme, "sem_medida": mc_cc.sem_medida_json(), "fracao_sem_medida": mc_cc.fracao_sem_medida,
                "ineditas": ineditas, "ineditas_da_banca": da_banca, "ineditas_reserva": reserva, "questoes_banco": rc.questoes,
                "sobreposicao": sobre, "em_comum": comum, "parecidos": parecidos,
            }));
        }
        Ok(json!({"medidas": medidas, "ativo": u.concurso_ativo, "concursos": out}))
    }

    /// θ da prova ao longo do tempo (fotos semanais, replay do modelo de conhecimento).
    pub fn serie_theta(&self, usuario: i64, concurso: &str) -> Result<Vec<(i64, f64)>> {
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        if resps.len() < 30 {
            return Ok(vec![]);
        }
        let semana = 7 * DIA_MS as i64;
        let (ini, fim) = (resps.first().unwrap().t, agora());
        let mut out = Vec::new();
        let mut m = Modelo::novo();
        let mut i = 0;
        let mut corte = ini + semana;
        while corte <= fim + semana {
            while i < resps.len() && resps[i].t <= corte {
                let r = &resps[i];
                if let Some(it) = itens.get(&r.questao) {
                    if let Some(e) = evento_de(r, it, if r.primeira { 1.0 } else { W_REPETIDA }) {
                        m.observar(&e);
                    }
                }
                i += 1;
            }
            out.push((corte.min(fim), m.theta_prova(&cc, corte.min(fim)).theta));
            corte += semana;
        }
        Ok(out)
    }

    pub fn historico_rating(&self, usuario: i64, concurso: &str) -> Result<Vec<Value>> {
        let mut st = self.c.prepare("SELECT h.t, h.rating, h.sessao FROM historico_rating h WHERE h.usuario = ?1 AND h.concurso = ?2
             AND NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = h.sessao AND s.descartada IS NOT NULL) ORDER BY h.t")?;
        let v = st
            .query_map(params![usuario, concurso], |r| Ok(json!({"t": r.get::<_, i64>(0)?, "r": r.get::<_, f64>(1)?, "sessao": r.get::<_, Option<i64>>(2)?})))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Relatório completo para a IA treinadora (vai para `saida/`).
    pub fn exportar_desempenho(&self, usuario: i64, concurso: &str) -> Result<Value> {
        let mut p = self.painel(usuario, concurso)?;
        let u = self.usuario(usuario)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        // erros recentes com causa, certeza, a alternativa marcada e a armadilha em que caiu
        // (para a IA diagnosticar o equívoco e gerar questões contra ele)
        let erros: Vec<Value> = resps
            .iter()
            .rev()
            .filter(|r| r.y.map_or(false, |y| y < 0.5))
            .take(80)
            .filter_map(|r| {
                let it = itens.get(&r.questao)?;
                let armadilha = r.resposta.as_deref().and_then(|m| self.armadilha(&r.questao, m));
                Some(json!({"questao": r.questao, "assunto": it.assunto, "taxon": it.taxon, "marcou": r.resposta, "correta": it.correta,
                    "armadilha": armadilha, "certeza": r.certeza, "causa": r.causa, "t": r.t}))
            })
            .collect();
        let causas = {
            let mut m: HashMap<String, u32> = HashMap::new();
            for r in &resps {
                if let Some(c) = &r.causa {
                    *m.entry(c.clone()).or_default() += 1;
                }
            }
            m
        };
        let medidas = p["numeros"]["medidas"].as_u64().unwrap_or(0) as usize;
        let mut leitura = vec![
            "rating = limite inferior de 84% de confiança; dominio = chance de acertar questão média do banco; valor_estudo = ganho na chance de aprovação se o assunto subir meio logit.".to_string(),
            "Só a 1ª resposta a cada questão é medida limpa (numeros.medidas). Questões não alcançadas no simulado (depois da última tocada) contam na nota da partida, mas não entram no modelo.".to_string(),
        ];
        leitura.push("numeros.medidas conta só as 1ªs respostas nos assuntos DESTE edital (D-062); numeros.medidas_todas, as de qualquer concurso. O nível geral do modelo é comum a todos os concursos, então disciplina sem nenhuma resposta (numeros.sem_medida) ainda tem domínio e entra na chance de aprovação: ali é o candidato médio puxado pelo nível geral, suposição e não medida.".to_string());
        if medidas < MEDIDAS_DIAGNOSTICO {
            leitura.push(format!(
                "ATENÇÃO: só {medidas} respostas medidas nos assuntos deste edital. Chance de aprovação e valor_estudo ainda são quase só o edital (prior do candidato médio): não chame de ponto fraco o que não foi medido; recomende um simulado completo antes de tudo."
            ));
        }
        if let Some(sm) = p["numeros"]["sem_medida"].as_array().filter(|v| !v.is_empty()) {
            let nomes: Vec<String> = sm.iter().map(|x| format!("{} ({:.0}% da prova)", x["nome"].as_str().unwrap_or("?"), x["fracao"].as_f64().unwrap_or(0.0) * 100.0)).collect();
            leitura.push(format!(
                "Disciplinas sem NENHUMA resposta medida: {}. O domínio delas não é medida; a chance de aprovação é provisória enquanto elas somarem mais de {:.0}% da prova.",
                nomes.join(", "),
                SEM_MEDIDA_MAX * 100.0
            ));
        }
        leitura.push("ritmo = mediana do tempo por questão (até confirmar) em cada disciplina, contra o orçamento da prova (duração menos a reserva para a folha de respostas, dividida pelas questões). 'lento' = risco de deixar questões sem resposta no fim: treine essa disciplina com relógio.".to_string());
        if p["numeros"]["pool_banca"].as_bool() == Some(true) && p["numeros"]["disponiveis_mesma_banca"].as_i64().unwrap_or(0) > 0 {
            leitura.push("disponiveis_ineditas inclui questões de outros concursos da MESMA banca nos assuntos deste edital (disponiveis_mesma_banca): a ranqueada, o sob medida e os pontos fracos já as usam, e elas contam no rating como as do concurso.".to_string());
        }
        if p["numeros"]["disponiveis_reserva"].as_i64().unwrap_or(0) > 0 {
            leitura.push("disponiveis_reserva: inéditas de OUTRA banca (ou de outro formato) nos mesmos assuntos do edital. Não entram na ranqueada nem no simulado; o Fluxo as usa num assunto quando as da banca acabam ali, antes de descer para um assunto que rende menos (D-057).".to_string());
        }
        leitura.push("tutor (D-049) = o que estudar AGORA: indices[] em ordem de pontos_hora (pontos na prova ganhos por hora de estudo naquele assunto) e aprov_hora (p.p. de chance de aprovação por hora; estimativa, a velocidade de aprender é suposição igual para todos). Já conta o quanto o atleta ainda aprende no assunto (prática acumulada), o espaçamento (praticou há pouco rende menos), o tempo dele por questão na disciplina e quanto vale um ponto ali. `porque` explica cada um. O modo Fluxo do app serve uma questão de cada vez nessa ordem, com as revisões intercaladas: é a recomendação padrão de treino.".to_string());
        leitura.push("Revisão (D-044): quando uma questão vence, o Summa serve uma questão IRMÃ inédita do mesmo nó (mesma armadilha, mesma banca quando há); a original só volta se foi erro com certeza ou se não houver irmã. A resposta à irmã conta como revisão do conceito.".to_string());
        if p["armadilhas"].as_array().map_or(false, |a| !a.is_empty()) {
            leitura.push("armadilhas = equívocos em que o atleta caiu (rótulo do distrator marcado, campo `distratores` da questão). Gere questões cujos distratores repitam essas armadilhas com roupa nova.".to_string());
        }
        if let Some(ad) = p["numeros"]["auditoria_dificuldade"].as_object() {
            leitura.push(format!(
                "Dificuldade das questões: {} estão classificadas pela IA com protocolo (D-046, nível 1–5 → b de −1,2 a +1,2 logit). numeros.auditoria_dificuldade compara as previsões com × sem essa classificação nas respostas inéditas a questões classificadas (Brier menor é melhor; veredito só com {AUDITORIA_DIF_MIN}+ respostas e diferença acima de 2 erros padrão). Veredito atual: {}. Questões sem classificação ainda são tratadas como médias: classificar mais (habilidade summa-dificuldade) melhora a seleção pela dificuldade-alvo.",
                ad.get("classificadas").and_then(|x| x.as_u64()).unwrap_or(0),
                ad.get("veredito").and_then(|x| x.as_str()).unwrap_or("medindo")
            ));
        }
        p["versao"] = crate::versao();
        p["usuario"] = json!({"id": u.id, "nome": u.nome});
        p["erros_recentes"] = json!(erros);
        p["causas_do_erro"] = json!(causas);
        p["gerado_em"] = json!(chrono::Local::now().to_rfc3339());
        p["como_ler"] = json!(leitura);
        let dir = self.pasta.join("saida");
        let _ = std::fs::create_dir_all(&dir);
        let nome = format!("desempenho-{}-{}.json", u.id, concurso);
        std::fs::write(dir.join(&nome), serde_json::to_string_pretty(&p)?)?;
        Ok(p)
    }
}

/// Rótulo do equívoco de uma alternativa errada: `distratores: {"B": "rótulo"}` ou
/// `{"B": {"rotulo": "...", "explica": "..."}}`.
pub fn rotulo_distrator(extra: &Value, letra: &str) -> Option<String> {
    let d = extra.get("distratores")?.get(letra)?;
    let s = d.as_str().map(String::from).or_else(|| d.get("rotulo").and_then(|x| x.as_str()).map(String::from))?;
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

impl Banco {
    pub(crate) fn extra_da_questao(&self, questao: &str) -> Option<Value> {
        let s: Option<String> = self.c.query_row("SELECT extra FROM questoes WHERE id = ?1", [questao], |r| r.get(0)).ok().flatten();
        s.and_then(|s| serde_json::from_str(&s).ok())
    }

    /// A armadilha em que a pessoa caiu ao marcar `marcou` (se a questão a descreve).
    pub fn armadilha(&self, questao: &str, marcou: &str) -> Option<String> {
        let e = self.extra_da_questao(questao)?;
        rotulo_distrator(&e, marcou).or_else(|| e.get("armadilha").and_then(|x| x.as_str()).map(String::from))
    }

    /// Armadilhas recorrentes: o mesmo equívoco (rótulo do distrator marcado), por nó, em todas
    /// as respostas válidas erradas. É o diagnóstico de concepção errada que o acerto/erro
    /// sozinho não mostra (análise de distratores; Gierl, Bulut, Guo & Zhang 2017).
    pub fn armadilhas(&self, resps: &[Resp], itens: &HashMap<String, ItemInfo>) -> Result<Vec<Value>> {
        struct Ac {
            no: Option<String>,
            vezes: u32,
            com_certeza: u32,
            ultima: i64,
            questoes: Vec<String>,
        }
        let mut cache: HashMap<String, Option<Value>> = HashMap::new();
        let mut por: HashMap<(String, String), Ac> = HashMap::new();
        for r in resps.iter().filter(|r| r.y.map_or(false, |y| y < 0.5)) {
            let Some(m) = r.resposta.as_deref() else { continue };
            let e = cache.entry(r.questao.clone()).or_insert_with(|| self.extra_da_questao(&r.questao));
            let Some(rot) = e.as_ref().and_then(|e| rotulo_distrator(e, m)) else { continue };
            let it = itens.get(&r.questao);
            let no = it.and_then(|i| i.taxon.clone().or_else(|| i.assunto.clone()));
            let a = por.entry((no.clone().unwrap_or_default(), rot)).or_insert(Ac { no, vezes: 0, com_certeza: 0, ultima: 0, questoes: vec![] });
            a.vezes += 1;
            a.com_certeza += (r.certeza == Some(2)) as u32;
            a.ultima = a.ultima.max(r.t);
            if a.questoes.len() < 5 && !a.questoes.contains(&r.questao) {
                a.questoes.push(r.questao.clone());
            }
        }
        let mut v: Vec<((String, String), Ac)> = por.into_iter().collect();
        v.sort_by(|a, b| (b.1.vezes, b.1.com_certeza, b.1.ultima).cmp(&(a.1.vezes, a.1.com_certeza, a.1.ultima)));
        Ok(v.into_iter()
            .take(20)
            .map(|((_, rot), a)| json!({"armadilha": rot, "no": a.no, "vezes": a.vezes, "com_certeza": a.com_certeza, "ultima": a.ultima, "questoes": a.questoes}))
            .collect())
    }
}

/// RITMO (D-045): quanto tempo você leva por questão em cada disciplina, contra o orçamento
/// da prova (`orcamento_de_tempo`: duração menos a reserva para a folha, ÷ questões). Mediana
/// do tempo até confirmar, nas respostas dos últimos 60 dias às questões que caem no edital
/// (as do concurso e as da mesma banca). Usa o `ms` que toda resposta já grava (AVALIACAO 4.6):
/// a disciplina lenta é a que deixa questões sem resposta no fim da prova real.
pub fn ritmo(cc: &Concurso, resps: &[Resp], pool: &crate::banco::Pool, t: i64) -> Value {
    let total: usize = cc.disc.iter().map(|d| d.n.round().max(0.0) as usize).sum();
    let orc = cc.spec.duracao_min.and_then(|d| orcamento_de_tempo(d, total));
    let desde = t - 60 * DIA_MS as i64;
    let mut por: Vec<Vec<f64>> = vec![Vec::new(); cc.disc.len()];
    let mut todas = Vec::new();
    for r in resps.iter().filter(|r| r.t >= desde && r.resposta.is_some()) {
        let Some(ms) = r.ms.filter(|&m| m > 0 && m < 30 * 60_000) else { continue };
        let Some(ai) = pool.assunto(&r.questao).and_then(|a| cc.ass.get(a)) else { continue };
        if !matches!(cc.disc[ai.disc].tipo.as_str(), "me" | "ce") {
            continue;
        }
        por[ai.disc].push(ms as f64 / 1000.0);
        todas.push(ms as f64 / 1000.0);
    }
    let orc_s = orc.map(|o| o.0);
    let n = todas.len();
    let m = mediana(&mut todas);
    let mut disciplinas: Vec<Value> = Vec::new();
    // tempo da prova inteira no seu ritmo: Σ (questões da disciplina × sua mediana nela; na
    // disciplina com menos de 5 respostas, a sua mediana geral)
    let mut soma = 0.0;
    for (i, d) in cc.disc.iter().enumerate() {
        if d.n < 1.0 || !matches!(d.tipo.as_str(), "me" | "ce") {
            continue;
        }
        let nd = por[i].len();
        let md = mediana(&mut por[i]);
        soma += d.n * if nd >= summa_motor::estrategia::RITMO_MIN_N { md } else { m }.unwrap_or(0.0);
        if let Some(md) = md {
            disciplinas.push(json!({"id": d.id, "nome": d.nome, "mediana_s": md, "n": nd, "questoes_prova": d.n,
                "situacao": orc_s.map_or("pouco", |o| situacao_ritmo(md, o, nd))}));
        }
    }
    let previsto_min = (n >= summa_motor::estrategia::RITMO_MIN_N).then_some(soma / 60.0);
    json!({"orcamento_s": orc_s, "reserva_min": orc.map(|o| o.1), "duracao_min": cc.spec.duracao_min,
           "geral": {"mediana_s": m, "n": n}, "prova_no_seu_ritmo_min": previsto_min, "disciplinas": disciplinas})
}

/// Abaixo disto a comparação com × sem a dificuldade da IA ainda é ruído (D-046).
pub const AUDITORIA_DIF_MIN: usize = 30;

/// A dificuldade classificada pela IA ajuda a prever o acerto do atleta? (D-046) O mesmo replay
/// prequencial do modelo de conhecimento duas vezes, com e sem as classificações; compara as
/// previsões feitas ANTES de cada resposta inédita (binária) a uma questão classificada.
/// Diferença pareada de Brier com erro padrão: só há veredito quando passa de 2 erros padrão.
pub fn auditoria_dificuldade(resps: &[Resp], itens: &HashMap<String, ItemInfo>) -> Value {
    let classificadas = itens.values().filter(|it| it.nivel_ia.is_some()).count();
    if classificadas == 0 {
        return json!(null);
    }
    let mut evs: Vec<(Evento, Evento, bool)> = Vec::new();
    for r in resps {
        let Some(it) = itens.get(&r.questao) else { continue };
        let Some(com) = evento_de(r, it, if r.primeira { 1.0 } else { W_REPETIDA }) else { continue };
        let mut sem = com.clone();
        if let Some((b, vb)) = it.sem_ia {
            sem.b = b;
            sem.vb = vb;
        }
        evs.push((com, sem, it.sem_ia.is_some()));
    }
    evs.sort_by_key(|e| e.0.t); // estável: a mesma ordem do replay
    let (mut mc, mut msem) = (Modelo::novo(), Modelo::novo());
    let (mut bc, mut bs, mut lc, mut ls) = (0.0, 0.0, 0.0, 0.0);
    let mut dif: Vec<f64> = Vec::new();
    let ll = |p: f64, y: f64| -(if y > 0.5 { p } else { 1.0 - p }).clamp(1e-6, 1.0).ln();
    for (com, sem, classificada) in &evs {
        let pc = mc.observar(com);
        let ps = msem.observar(sem);
        let Some(y) = com.y else { continue };
        if !*classificada || com.w < 0.999 || !(y == 0.0 || y == 1.0) {
            continue;
        }
        let (ec, es) = ((pc - y).powi(2), (ps - y).powi(2));
        bc += ec;
        bs += es;
        lc += ll(pc, y);
        ls += ll(ps, y);
        dif.push(ec - es);
    }
    let n = dif.len();
    if n == 0 {
        return json!({"classificadas": classificadas, "n": 0, "veredito": "medindo"});
    }
    let nf = n as f64;
    let media = dif.iter().sum::<f64>() / nf;
    let ep = if n > 1 { (dif.iter().map(|d| (d - media).powi(2)).sum::<f64>() / (nf - 1.0)).sqrt() / nf.sqrt() } else { f64::NAN };
    let veredito = if n < AUDITORIA_DIF_MIN || !ep.is_finite() {
        "medindo"
    } else if media < -2.0 * ep {
        "ajuda"
    } else if media > 2.0 * ep {
        "atrapalha"
    } else {
        "empate"
    };
    json!({"classificadas": classificadas, "n": n, "min": AUDITORIA_DIF_MIN,
           "brier_com": bc / nf, "brier_sem": bs / nf, "logloss_com": lc / nf, "logloss_sem": ls / nf,
           "diferenca": media, "ep": if ep.is_finite() { json!(ep) } else { json!(null) }, "veredito": veredito})
}

fn auditoria(m: &Modelo) -> Value {
    if m.preq.n < 20 {
        return json!(null);
    }
    let n = m.preq.n as f64;
    json!({"n": m.preq.n, "brier": m.preq.brier / n, "logloss": m.preq.logloss / n,
           "faixas": m.preq.faixas.iter().map(|f| if f[0] > 0.0 { json!([f[0], f[1] / f[0]]) } else { json!([0, null]) }).collect::<Vec<_>>()})
}

/// Cotas do dia pela fase (D-063): (questões de estudo, questões ranqueadas). A meta de estudo
/// é o padrão quando o atleta não escolheu a dele; a 2 dias da prova, nada de ranqueada.
pub fn cotas_do_dia(fase: &str, dias: f64) -> (usize, usize) {
    match fase {
        "base" | "construcao" => (30, 15),
        "reta-final" => (20, 10),
        "vespera" => (0, 0),
        _ if dias < 3.0 => (10, 0),
        _ => (10, 5),
    }
}

/// Abaixo disto o modelo ainda não conhece o atleta: o plano começa por uma prova completa.
/// (Uma prova de 60 questões basta; o rating sai da classificação com 30 ranqueadas.)
pub const MEDIDAS_DIAGNOSTICO: usize = 40;

/// Plano do dia: a comissão técnica decide, o atleta executa.
///
/// Semana da prova (D-048): o plano acompanha os dias que faltam. Com 5 dias ou mais, avisa
/// quando será o ensaio geral; com 3 ou 4 dias, o ensaio geral é HOJE (se ainda não foi feito);
/// com menos de 3 dias, nada de simulado nem de questões ranqueadas: revisão dos erros, treino
/// curto e a logística da prova. Na véspera, descanso.
#[allow(clippy::too_many_arguments)]
fn plano_do_dia(
    hz: &Horizonte,
    revisoes: usize,
    importantes: usize,
    ineditas: i64,
    valor: &[summa_motor::estudo::ValorAssunto],
    feitas_hoje: usize,
    medidas: usize,
    ensaio_feito: bool,
) -> Value {
    let mut tarefas = Vec::new();
    if hz.fase == "vespera" {
        tarefas.push(json!({"tipo": "descanso", "titulo": "Véspera: descanso ativo",
            "porque": "Sono consolida a memória (Walker 2017; Diekelmann & Born 2010). Revisão leve de 20 min no máximo, material da prova separado, dormir cedo."}));
        return json!({"fase": hz.fase, "dias": hz.dias, "oficial": hz.oficial, "feitas_hoje": feitas_hoje, "medidas": medidas, "diagnostico": false, "tarefas": tarefas});
    }
    let semana = hz.fase == "semana-da-prova";
    // reta curta: menos de 3 dias para a prova (a véspera já saiu acima)
    let curta = semana && hz.dias < 3.0;
    // Sem medida, "pontos fracos" e "chance de aprovação" são quase só o edital: o passo de
    // maior valor de informação é uma prova completa, que mede todas as disciplinas de uma vez.
    // A 2 dias da prova, porém, uma prova inteira cansa mais do que informa.
    let diagnostico = medidas < MEDIDAS_DIAGNOSTICO && !curta;
    if diagnostico {
        tarefas.push(json!({"tipo": "diagnostico", "titulo": "Simulado diagnóstico: uma prova anterior completa, no tempo da prova",
            "detalhe": format!("O Summa mediu {medidas} respostas inéditas nos assuntos desta prova; precisa de pelo menos {MEDIDAS_DIAGNOSTICO} para conhecer você nela."),
            "porque": "Sem medida, a chance de aprovação parte do candidato médio e os \"pontos fracos\" são só o peso do edital. Uma prova completa mede todas as disciplinas de uma vez, treina o ritmo e destrava o resto do plano. Se parar no meio, as questões que você não alcançou não contam contra você."}));
    }
    // o ensaio geral do dia: vem antes de tudo, porque pede a prova inteira no horário real
    let ensaio_hoje = semana && !curta && !ensaio_feito && !diagnostico && hz.dias < 5.0;
    if ensaio_hoje {
        tarefas.push(json!({"tipo": "simulado", "titulo": "Ensaio geral HOJE: uma prova completa, no horário e na duração da prova",
            "detalhe": "Comece na hora em que a prova começa, use o tempo exato dela, sem pausa e sem consulta, marcando as respostas como no dia.",
            "porque": "Faltam 3 ou 4 dias: perto o bastante para ensaiar ritmo, horário e estratégia (ordem das disciplinas, quando chutar), longe o bastante para descansar do esforço antes da prova. Depois dele, só revisão e treino leve."}));
    }
    if revisoes > 0 {
        let limite = if curta { 40 } else { 80 };
        let n = revisoes.min(limite);
        tarefas.push(json!({"tipo": "revisao", "titulo": format!("Revisar {n} {}", if n == 1 { "questão vencida" } else { "questões vencidas" }),
            "detalhe": if importantes > 0 { format!("{importantes} erradas com certeza (prioridade máxima)") } else { String::new() },
            "porque": if curta {
                "Nos últimos dias, rever o que você já errou rende mais do que assunto novo: é o erro que mais tende a se repetir na prova. Comece pelas erradas com certeza (as armadilhas em que você caiu convicto)."
            } else {
                "FSRS (o algoritmo de revisão espaçada): rever no momento em que a chance de lembrar cai para 90% dá o maior ganho de memória por minuto."
            }}));
    }
    let (n_fracos, n_avulsas) = cotas_do_dia(hz.fase, hz.dias);
    let simulado: Option<String> = match hz.fase {
        "base" => Some("1 simulado completo por semana".into()),
        "construcao" => Some("1 simulado completo por semana, no horário da prova".into()),
        "reta-final" => Some("2 simulados completos por semana, no horário e duração da prova".into()),
        // o ensaio de hoje já entrou no topo do plano
        _ if curta || ensaio_feito || ensaio_hoje || diagnostico => None,
        _ => {
            let em = (hz.dias - 3.0).floor().max(1.0) as i64;
            Some(format!("Ensaio geral daqui a {em} {}: uma prova completa no horário e na duração da prova, 3 ou 4 dias antes dela. Até lá, treino e revisão.", if em == 1 { "dia" } else { "dias" }))
        }
    };
    // D-049: o treino do dia é o FLUXO: o tutor escolhe cada questão na hora (o painel troca o
    // detalhe pelos 3 primeiros assuntos do tutor)
    if !valor.is_empty() {
        let nomes: Vec<String> = valor.iter().take(3).map(|v| v.nome.clone()).collect();
        tarefas.push(json!({"tipo": "fluxo", "quantidade": n_fracos,
            "titulo": if curta { format!("Fluxo curto: {n_fracos} questões") }
                else { format!("Fluxo: {n_fracos} questões, cada uma escolhida pelo tutor") },
            "detalhe": nomes.join(" · "),
            "porque": if curta {
                "Poucas questões, só para manter o ritmo e a confiança: a esta altura, maratona cansa e assunto novo confunde mais do que ensina."
            } else if diagnostico {
                "Por enquanto a ordem vem do peso de cada assunto na prova (edital e incidência da banca) e do seu tempo, não de fraquezas medidas. Depois do diagnóstico ela passa a mirar onde você mais ganha de verdade."
            } else {
                "O tutor escolhe cada questão na hora: o assunto que mais rende ponto (e chance de aprovação) por minuto AGORA, já descontado o que você praticou há pouco, e as revisões vencidas entram intercaladas. No laboratório de atletas simulados, essa escolha empata com um oráculo que conhece a verdade."
            }}));
    }
    if ineditas > 0 && n_avulsas > 0 {
        tarefas.push(json!({"tipo": "avulsa", "titulo": format!("{n_avulsas} questões ranqueadas"),
            "porque": "Medida limpa do seu nível: questão inédita, escolhida na dificuldade que mais informa."}));
    }
    if let Some(s) = simulado.filter(|_| !diagnostico) {
        let agendado = semana;
        tarefas.push(json!({"tipo": if agendado { "ensaio" } else { "simulado" },
            "titulo": if agendado { "Ensaio geral" } else { "Simulado" }, "detalhe": s,
            "porque": "Prova completa treina ritmo, resistência e estratégia; é o que a previsão mais precisa para ser confiável."}));
    }
    if curta {
        tarefas.push(json!({"tipo": "logistica", "titulo": "Logística da prova",
            "detalhe": "Confira no cartão de confirmação o local e o horário (e o caminho até lá) · separe o documento oficial com foto · caneta esferográfica de tinta preta, de corpo transparente · leia no edital o que pode e o que não pode entrar na sala · acorde no horário em que vai acordar no dia da prova.",
            "porque": "Resolver agora o que pode dar errado tira essas dúvidas da cabeça no dia; acordar no horário da prova deixa você alerta na hora certa. As regras de material mudam de edital para edital: valem as do seu."}));
    }
    json!({"fase": hz.fase, "dias": hz.dias, "oficial": hz.oficial, "feitas_hoje": feitas_hoje, "medidas": medidas, "diagnostico": diagnostico, "tarefas": tarefas})
}

pub fn data_ms(d: &str) -> Option<i64> {
    let nd = chrono::NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok()?;
    // 8h da manhã, horário de Brasília (11h UTC): hora típica de início de prova
    Some(nd.and_hms_opt(11, 0, 0)?.and_utc().timestamp_millis())
}

pub fn fim_do_dia(t: i64) -> i64 {
    use chrono::{Local, TimeZone};
    let dt = Local.timestamp_millis_opt(t).single().unwrap_or_else(Local::now);
    let fim = dt.date_naive().and_hms_opt(23, 59, 59).unwrap();
    Local.from_local_datetime(&fim).single().map(|x| x.timestamp_millis()).unwrap_or(t)
}

#[cfg(test)]
mod testes_plano {
    use super::*;
    use summa_motor::estudo::{horizonte, ValorAssunto};

    fn tipos(p: &Value) -> Vec<String> {
        p["tarefas"].as_array().unwrap().iter().map(|t| t["tipo"].as_str().unwrap().to_string()).collect()
    }

    /// D-048: a semana da prova acompanha os dias que faltam.
    #[test]
    fn semana_da_prova_segue_os_dias_que_faltam() {
        let dia = DIA_MS as i64;
        let agora = 1_800_000_000_000i64;
        let valor = vec![ValorAssunto { a: "a".into(), nome: "Porcentagem".into(), d_aprov: 0.01, d_primeiro: 0.0, d_pontos: 0.5, d_elim: 0.0, dominio: 0.6, esperadas: 3.0, score: 1.0 }];
        let plano = |dias: f64, ensaio_feito: bool| {
            let hz = horizonte(Some(agora + (dias * dia as f64) as i64), agora, agora);
            plano_do_dia(&hz, 12, 2, 300, &valor, 0, 500, ensaio_feito)
        };
        // 6,5 dias: o ensaio é daqui a 3 dias, ainda dá para medir com questões ranqueadas
        let p = plano(6.5, false);
        assert_eq!(p["fase"], "semana-da-prova");
        let t = tipos(&p);
        assert!(t.contains(&"ensaio".to_string()) && t.contains(&"avulsa".to_string()), "{t:?}");
        let ensaio = p["tarefas"].as_array().unwrap().iter().find(|x| x["tipo"] == "ensaio").unwrap();
        assert!(ensaio["detalhe"].as_str().unwrap().contains("daqui a 3 dias"));
        // 3,5 dias: ensaio geral HOJE, no topo
        let t = tipos(&plano(3.5, false));
        assert_eq!(t[0], "simulado", "{t:?}");
        // ensaio já feito: não pede outro
        let t = tipos(&plano(3.5, true));
        assert!(!t.contains(&"simulado".to_string()) && !t.contains(&"ensaio".to_string()), "{t:?}");
        // 2,7 dias: nada de simulado nem de ranqueadas; revisão, treino curto e logística
        let p = plano(2.7, false);
        let t = tipos(&p);
        assert_eq!(t, vec!["revisao", "fluxo", "logistica"], "{t:?}");
        let fr = &p["tarefas"][1];
        assert_eq!(fr["quantidade"], 10);
        // mesmo sem medida, a 2 dias da prova não pede um diagnóstico inteiro
        let hz = horizonte(Some(agora + (2.5 * dia as f64) as i64), agora, agora);
        assert!(!tipos(&plano_do_dia(&hz, 0, 0, 300, &valor, 0, 3, false)).contains(&"diagnostico".to_string()));
        // véspera: só descanso
        assert_eq!(tipos(&plano(0.8, false)), vec!["descanso"]);
        // fora da semana da prova, o plano de sempre
        let t = tipos(&plano(20.0, false));
        assert_eq!(t, vec!["revisao", "fluxo", "avulsa", "simulado"], "{t:?}");
    }
}
