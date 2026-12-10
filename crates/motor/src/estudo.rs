//! 5. ONDE O ESTUDO RENDE MAIS, SELEÇÃO ADAPTATIVA, DATA DA PROVA E PROJEÇÃO.

use crate::medida::{p_int, Modelo};
use crate::num::{clamp, logit, DIA_MS};
use crate::previsao::{prever, OpcoesPrevisao, Previsao};
use crate::spec::Concurso;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct ValorAssunto {
    pub a: String,
    pub nome: String,
    /// Ganho na chance de aprovação se o assunto subir `passo` logits.
    pub d_aprov: f64,
    pub d_primeiro: f64,
    /// Pontos a mais na nota esperada.
    pub d_pontos: f64,
    /// Queda no risco de eliminação.
    pub d_elim: f64,
    /// Domínio atual (chance de acertar questão média do banco).
    pub dominio: f64,
    /// Questões esperadas na prova.
    pub esperadas: f64,
    pub score: f64,
}

/// Id especial da redação na lista do valor do estudo.
pub const ID_REDACAO: &str = "@redacao";
/// Melhora hipotética da redação no valor do estudo: 5 pontos em 100.
pub const PASSO_REDACAO: f64 = 0.05;

/// Valor do estudo: roda a previsão de novo com cada assunto meio logit melhor, com os
/// mesmos números aleatórios (a diferença não tem ruído de sorteio).
pub fn valor_do_estudo(m: &Modelo, cc: &Concurso, t: i64, n: usize, passo: f64) -> (Previsao, Vec<ValorAssunto>) {
    let mut o = OpcoesPrevisao::em(t);
    o.n = n;
    valor_do_estudo_com(m, cc, &o, passo)
}

/// O mesmo, com o contexto do atleta (redação medida, calibração da certeza). Se o concurso
/// tem redação, ela entra na lista como mais um "assunto" (+5 pontos em 100).
pub fn valor_do_estudo_com(m: &Modelo, cc: &Concurso, o: &OpcoesPrevisao, passo: f64) -> (Previsao, Vec<ValorAssunto>) {
    let o = o.clone();
    let t = o.t;
    let base = prever(m, cc, &o);
    let mut esperadas: HashMap<String, f64> = HashMap::new();
    for v in cc.vagas() {
        *esperadas.entry(v.a.clone()).or_default() += v.esperadas;
    }
    let mut out = Vec::new();
    let mut vistos: Vec<String> = esperadas.keys().cloned().collect();
    vistos.sort();
    for a in vistos {
        let mut oa = o.clone();
        oa.ajuste.insert(a.clone(), passo);
        let p = prever(m, cc, &oa);
        let d_aprov = p.p_aprov - base.p_aprov;
        let d_elim = base.p_elim - p.p_elim;
        let d_pontos = p.esperado - base.esperado;
        // ordem: chance de aprovação; empate (chance travada em 0 ou 1) decide por eliminação e pontos
        let score = d_aprov + 0.5 * d_elim + 0.004 * d_pontos + 0.2 * (p.p1 - base.p1);
        out.push(ValorAssunto {
            nome: cc.nome_assunto(&a),
            dominio: m.dominio(cc, &a, t).p,
            esperadas: esperadas[&a],
            a,
            d_aprov,
            d_primeiro: p.p1 - base.p1,
            d_pontos,
            d_elim,
            score,
        });
    }
    if let Some(rd) = cc.spec.redacao.as_ref().filter(|r| r.pontos > 0.0) {
        let mut oa = o.clone();
        oa.ajuste_redacao = PASSO_REDACAO;
        let p = prever(m, cc, &oa);
        let d_aprov = p.p_aprov - base.p_aprov;
        let d_elim = base.p_elim - p.p_elim;
        let d_pontos = p.esperado - base.esperado;
        out.push(ValorAssunto {
            a: ID_REDACAO.into(),
            nome: format!("Redação (+{} de {})", (PASSO_REDACAO * rd.pontos).round(), rd.pontos.round()),
            dominio: base.redacao.as_ref().map_or(0.0, |r| r.p_ok),
            esperadas: 0.0,
            d_aprov,
            d_primeiro: p.p1 - base.p1,
            d_pontos,
            d_elim,
            score: d_aprov + 0.5 * d_elim + 0.004 * d_pontos + 0.2 * (p.p1 - base.p1),
        });
    }
    out.sort_by(|x, y| y.score.partial_cmp(&x.score).unwrap());
    (base, out)
}

/// Ganho marginal analítico (rápido): questões a mais na prova por logit de melhora em cada
/// assunto. É a derivada da nota esperada; não vê eliminação.
pub fn ganho_marginal(m: &Modelo, cc: &Concurso, t: i64) -> HashMap<String, f64> {
    let mut out: HashMap<String, f64> = HashMap::new();
    for v in cc.vagas() {
        let h = m.habilidade(cc, &v.a, t);
        let (mu, sd) = cc.banco_de(&v.a);
        let d = (p_int(h.m + 0.25, h.v, mu, sd * sd, v.c) - p_int(h.m - 0.25, h.v, mu, sd * sd, v.c)) / 0.5;
        *out.entry(v.a.clone()).or_default() += v.w * d;
    }
    out
}

/// Dificuldade-alvo do item para acertar com probabilidade `p_alvo` (zona de dificuldade
/// desejável: 0,75 no treino, 0,85 na revisão; Wilson et al. 2019, "regra dos 85%").
pub fn dificuldade_alvo(m: &Modelo, disc: &str, no: &str, c: f64, p_alvo: f64, t: i64) -> f64 {
    let h = m.habilidade_no(disc, no, t);
    let s = clamp((p_alvo - c) / (1.0 - c), 0.05, 0.95);
    h.m - logit(s)
}

/// Data da prova usada pelo planejamento.
#[derive(Debug, Clone, Serialize)]
pub struct Horizonte {
    /// Instante da prova (ms).
    pub prova: i64,
    /// true = data oficial; false = data fictícia conservadora.
    pub oficial: bool,
    pub dias: f64,
    /// "base" (> 90 dias), "construcao" (31–90), "reta-final" (8–30), "semana-da-prova" (2–7), "vespera" (≤ 1).
    pub fase: &'static str,
    /// A data oficial já passou (a prova foi feita): o plano segue com a data fictícia, mas a
    /// tela avisa e oferece o próximo concurso (D-056). Instante da prova que passou (ms).
    pub passou: Option<i64>,
}

/// Sem data oficial, o Summa trabalha com uma data fictícia CONSERVADORA: 90 dias depois de
/// o concurso entrar no plano, e nunca menos de 45 dias à frente de hoje. Conservadora
/// porque supor pouco tempo obriga a revisar e simular cedo; supor muito tempo deixa o
/// atleta despreparado se o edital sair de repente (o comum: 2 a 3 meses entre edital e prova).
pub fn horizonte(data_oficial: Option<i64>, inicio_plano: i64, agora: i64) -> Horizonte {
    let dia = DIA_MS as i64;
    let passou = data_oficial.filter(|p| *p <= agora - dia);
    let (prova, oficial) = match data_oficial {
        Some(p) if p > agora - dia => (p, true),
        _ => ((inicio_plano + 90 * dia).max(agora + 45 * dia), false),
    };
    let dias = (prova - agora) as f64 / DIA_MS;
    let fase = if dias <= 1.0 {
        "vespera"
    } else if dias <= 7.0 {
        "semana-da-prova"
    } else if dias <= 30.0 {
        "reta-final"
    } else if dias <= 90.0 {
        "construcao"
    } else {
        "base"
    };
    Horizonte { prova, oficial, dias, fase, passou }
}

/// Projeção para o dia da prova: ritmo de melhora medido (θ por dia, regressão ponderada
/// com encolhimento para zero) aplicado aos dias restantes, com retorno decrescente e
/// incerteza que cresce com a distância. Rótulo obrigatório na tela: "projeção".
#[derive(Debug, Clone, Serialize)]
pub struct Projecao {
    /// Logits por dia (após encolhimento).
    pub ritmo: f64,
    pub ganho: f64,
    pub sd_extra: f64,
    pub pontos: usize,
}

/// `serie` = (instante ms, θ da prova) de fotos semanais.
pub fn projetar(serie: &[(i64, f64)], dias_restantes: f64) -> Projecao {
    let n = serie.len();
    if n < 3 || dias_restantes <= 0.0 {
        return Projecao { ritmo: 0.0, ganho: 0.0, sd_extra: (dias_restantes.max(0.0) / 365.0).sqrt() * 0.3, pontos: n };
    }
    let t0 = serie[0].0;
    let xs: Vec<f64> = serie.iter().map(|(t, _)| (*t - t0) as f64 / DIA_MS).collect();
    let ys: Vec<f64> = serie.iter().map(|(_, y)| *y).collect();
    let xm = xs.iter().sum::<f64>() / n as f64;
    let ym = ys.iter().sum::<f64>() / n as f64;
    let (mut sxx, mut sxy) = (0.0, 0.0);
    for i in 0..n {
        sxx += (xs[i] - xm).powi(2);
        sxy += (xs[i] - xm) * (ys[i] - ym);
    }
    if sxx <= 0.0 {
        return Projecao { ritmo: 0.0, ganho: 0.0, sd_extra: 0.3, pontos: n };
    }
    let b = sxy / sxx;
    let res: f64 = (0..n).map(|i| (ys[i] - ym - b * (xs[i] - xm)).powi(2)).sum::<f64>() / (n as f64 - 2.0).max(1.0);
    let ep2 = res / sxx;
    // encolhimento bayesiano: prior ritmo ~ N(0, 0,01²) logit/dia
    let prior = 0.01f64.powi(2);
    let ritmo = b * prior / (prior + ep2);
    // retorno decrescente: metade do ganho linear depois de ~120 dias
    let efetivo = 120.0 * (1.0 - (-dias_restantes / 120.0).exp());
    let ganho = clamp(ritmo * efetivo, -1.0, 1.5);
    let sd_extra = ((ep2 * prior / (prior + ep2)).sqrt() * efetivo).hypot((dias_restantes / 365.0).sqrt() * 0.3);
    Projecao { ritmo, ganho, sd_extra, pontos: n }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn data_ficticia_e_conservadora() {
        let dia = DIA_MS as i64;
        let h = horizonte(None, 0, 0);
        assert!(!h.oficial);
        assert_eq!(h.prova, 90 * dia);
        let h2 = horizonte(None, 0, 80 * dia);
        assert_eq!(h2.prova, 125 * dia, "nunca menos de 45 dias à frente");
        let h3 = horizonte(Some(7 * dia), 0, 0);
        assert!(h3.oficial && h3.fase == "semana-da-prova" && h3.passou.is_none());
        // prova feita: volta à data fictícia e avisa que passou
        let h4 = horizonte(Some(10 * dia), 0, 12 * dia);
        assert!(!h4.oficial && h4.passou == Some(10 * dia) && h4.prova >= 12 * dia + 45 * dia);
        // no próprio dia ainda vale a data oficial
        let h5 = horizonte(Some(10 * dia), 0, 10 * dia + dia / 2);
        assert!(h5.oficial && h5.passou.is_none());
    }

    #[test]
    fn projecao_encolhe_e_limita() {
        let dia = DIA_MS as i64;
        let serie: Vec<(i64, f64)> = (0..10).map(|i| (i * 7 * dia, 0.05 * i as f64)).collect();
        let p = projetar(&serie, 60.0);
        assert!(p.ritmo > 0.0 && p.ritmo <= 0.05 / 7.0 + 1e-9);
        assert!(p.ganho > 0.0 && p.ganho <= 1.5);
        let vazia = projetar(&[], 60.0);
        assert_eq!(vazia.ganho, 0.0);
    }
}
