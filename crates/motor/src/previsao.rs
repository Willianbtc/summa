//! 4. PREVISÃO — Monte Carlo do edital: "se a prova fosse hoje" e "no dia da prova".
//!
//! Sorteia milhares de provas pelo edital (o assunto de cada questão pela composição, a
//! dificuldade de cada item e da prova inteira), sorteia a habilidade dentro da incerteza,
//! aplica a pontuação da banca (inclusive "uma errada anula uma certa", com a estratégia de
//! deixar em branco) e as regras eliminatórias, e compara com a nota de corte, a nota das
//! vagas imediatas e a do 1º lugar (estimadas na spec, com incerteza).

use crate::medida::Modelo;
use crate::num::{sig, Rng};
use crate::regras::{avaliar_regras, Parcial};
use crate::spec::Concurso;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone)]
pub struct OpcoesPrevisao {
    pub n: usize,
    pub semente: u64,
    /// Melhora hipotética por assunto da spec (logits): usada no valor do estudo.
    pub ajuste: HashMap<String, f64>,
    /// Melhora hipotética geral (logits) e desvio extra: usada na projeção para o dia da prova.
    pub ajuste_global: f64,
    pub sd_extra: f64,
    pub t: i64,
    /// No certo/errado, chance de deixar em branco quando não sabe.
    pub beta: f64,
}
impl OpcoesPrevisao {
    pub fn em(t: i64) -> Self {
        OpcoesPrevisao { n: 4000, semente: 7, ajuste: HashMap::new(), ajuste_global: 0.0, sd_extra: 0.0, t, beta: 0.6 }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Quantis {
    pub p10: f64,
    pub p25: f64,
    pub p50: f64,
    pub p75: f64,
    pub p90: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Histograma {
    pub lo: f64,
    pub span: f64,
    pub bins: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Previsao {
    pub n: usize,
    pub max: f64,
    pub esperado: f64,
    /// Passa a nota de corte (cadastro de reserva).
    pub p_aprov: f64,
    /// Passa a nota das vagas imediatas.
    pub p_imed: f64,
    /// Eliminado por regra do edital.
    pub p_elim: f64,
    /// Nota acima da do 1º lugar estimado.
    pub p1: f64,
    /// Nota máxima (gabaritar).
    pub p_max: f64,
    pub quantis: Quantis,
    pub hist: Histograma,
    pub elim_por: BTreeMap<String, f64>,
    pub por_disc: BTreeMap<String, f64>,
    pub corte: f64,
    pub primeiro: f64,
    pub imediatas: f64,
}

struct Vaga {
    acum: Vec<(f64, usize)>,
    di: usize,
    c: f64,
    chuta_sempre: bool,
    indiferente: bool,
}

pub fn prever(m: &Modelo, cc: &Concurso, o: &OpcoesPrevisao) -> Previsao {
    let comp = &cc.comp;
    let discs: Vec<String> = comp.iter().map(|x| cc.disc[x.d].id.clone()).collect();
    let asss: Vec<String> = comp.iter().flat_map(|x| x.assuntos.iter().map(|(a, _)| a.clone())).collect();
    let a_i: HashMap<&str, usize> = asss.iter().enumerate().map(|(i, a)| (a.as_str(), i)).collect();
    let hab: Vec<_> = asss.iter().map(|a| m.habilidade(cc, a, o.t)).collect();
    let g = hab.first().map_or((m.g.m, m.g.v), |h| h.g);
    // disciplina: média das camadas de disciplina dos assuntos dela
    let dm: Vec<(f64, f64)> = comp
        .iter()
        .map(|x| {
            let k = x.assuntos.len().max(1) as f64;
            let (s, v) = x.assuntos.iter().fold((0.0, 0.0), |(s, v), (a, _)| {
                let h = &hab[a_i[a.as_str()]];
                (s + h.d.0, v + h.d.1)
            });
            (s / k, v / k)
        })
        .collect();
    let am: Vec<(f64, f64)> = hab.iter().map(|h| h.a).collect();
    let aj: Vec<f64> = asss.iter().map(|a| o.ajuste.get(a).copied().unwrap_or(0.0)).collect();
    let pt = &cc.spec.pontuacao;
    let cls = &cc.spec.classificacao;
    let mb: Vec<(f64, f64)> = asss.iter().map(|a| cc.banco_de(a)).collect();
    let mut vagas = Vec::new();
    for (di, x) in comp.iter().enumerate() {
        let mut acum = Vec::new();
        let mut s = 0.0;
        for (a, p) in &x.assuntos {
            s += p;
            acum.push((s, a_i[a.as_str()]));
        }
        let ev_chute = x.c * pt.certa + (1.0 - x.c) * pt.errada;
        let chuta_sempre = ev_chute > pt.branco + 1e-9;
        let indiferente = (ev_chute - pt.branco).abs() <= 1e-9;
        for _ in 0..x.n {
            vagas.push(Vaga { acum: acum.clone(), di, c: x.c, chuta_sempre, indiferente });
        }
    }
    let sortear = |acum: &[(f64, usize)], u: f64| -> usize {
        for &(lim, ai) in acum {
            if u <= lim {
                return ai;
            }
        }
        acum.last().map_or(0, |x| x.1)
    };
    let n = o.n.max(1);
    let mut r = Rng::new(o.semente);
    let mut t_d = vec![0.0; discs.len()];
    let mut t_a = vec![0.0; asss.len()];
    let (mut aprov, mut elim, mut prim, mut imd, mut gab) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut soma = 0.0;
    let mut notas = Vec::with_capacity(n);
    let mut elim_por: BTreeMap<String, f64> = BTreeMap::new();
    let mut por_disc_soma = vec![0.0; discs.len()];
    let mut max_total = 0.0;
    let corte0 = cls.corte.unwrap_or(0.5);
    let prim0 = cls.primeiro.unwrap_or(0.9);
    let f_imed = cls.imediatas.unwrap_or(corte0 + 0.6 * (prim0 - corte0));
    for _ in 0..n {
        let tg = g.0 + o.ajuste_global + (g.1 + o.sd_extra * o.sd_extra).sqrt() * r.n();
        for i in 0..discs.len() {
            t_d[i] = dm[i].0 + dm[i].1.sqrt() * r.n();
        }
        for i in 0..asss.len() {
            t_a[i] = am[i].0 + aj[i] + am[i].1.sqrt() * r.n();
        }
        let delta = cc.spec.ajuste_dificuldade + 0.25 * r.n();
        let mut pd: Vec<Parcial> = vec![Parcial::default(); discs.len()];
        for s in &vagas {
            let ai = sortear(&s.acum, r.u());
            let b = mb[ai].0 + mb[ai].1 * r.n() + delta;
            let sabe = r.u() < sig(tg + t_d[s.di] + t_a[ai] - b);
            let (u2, u3) = (r.u(), r.u());
            let x = &mut pd[s.di];
            x.n += 1;
            x.max += pt.certa;
            if sabe {
                x.pontos += pt.certa;
                x.acertos += 1;
                continue;
            }
            let chuta = s.chuta_sempre || (s.indiferente && u2 > o.beta);
            if !chuta {
                x.pontos += pt.branco;
                x.brancos += 1;
                continue;
            }
            if u3 < s.c {
                x.pontos += pt.certa;
                x.acertos += 1;
            } else {
                x.pontos += pt.errada;
                x.erros += 1;
            }
        }
        for (i, x) in pd.iter().enumerate() {
            por_disc_soma[i] += x.pontos;
        }
        let mapa: BTreeMap<String, Parcial> = discs.iter().cloned().zip(pd.into_iter()).collect();
        let res = avaliar_regras(cc, mapa);
        max_total = res.max;
        notas.push(res.pontos);
        soma += res.pontos;
        if res.pontos >= res.max - 1e-9 && res.max > 0.0 {
            gab += 1;
        }
        if !res.aprovado {
            elim += 1;
            for mtv in &res.motivos {
                let chave = mtv.split(" (").next().unwrap_or(mtv).to_string();
                *elim_por.entry(chave).or_default() += 1.0;
            }
            continue;
        }
        let corte = (corte0 + cls.corte_sd.unwrap_or(0.05) * r.n()) * res.max;
        let primeiro = (prim0 + cls.primeiro_sd.unwrap_or(0.03) * r.n()) * res.max;
        let imed = corte.max((f_imed + cls.imediatas_sd.or(cls.corte_sd).unwrap_or(0.05) * r.n()) * res.max);
        if res.pontos >= corte {
            aprov += 1;
        }
        if res.pontos >= imed {
            imd += 1;
        }
        if res.pontos >= primeiro {
            prim += 1;
        }
    }
    notas.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| notas[((p * (n - 1) as f64).round() as usize).min(n - 1)];
    let faixas = 24;
    let mut bins = vec![0u32; faixas];
    let lo = 0.0f64.min(notas[0]);
    let span = (max_total - lo).max(1.0);
    for x in &notas {
        let k = (((x - lo) / span) * faixas as f64).floor().max(0.0) as usize;
        bins[k.min(faixas - 1)] += 1;
    }
    let nf = n as f64;
    Previsao {
        n,
        max: max_total,
        esperado: soma / nf,
        p_aprov: aprov as f64 / nf,
        p_imed: imd as f64 / nf,
        p_elim: elim as f64 / nf,
        p1: prim as f64 / nf,
        p_max: gab as f64 / nf,
        quantis: Quantis { p10: q(0.1), p25: q(0.25), p50: q(0.5), p75: q(0.75), p90: q(0.9) },
        hist: Histograma { lo, span, bins },
        elim_por: elim_por.into_iter().map(|(k, v)| (k, v / nf)).collect(),
        por_disc: discs.iter().cloned().zip(por_disc_soma.iter().map(|s| s / nf)).collect(),
        corte: corte0 * max_total,
        primeiro: prim0 * max_total,
        imediatas: f_imed * max_total,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::spec::Spec;

    /// Com habilidade conhecida e sem incerteza de prova, a média do Monte Carlo deve bater
    /// com a conta exata da nota esperada.
    #[test]
    fn monte_carlo_bate_com_conta_exata() {
        let s: Spec = serde_json::from_str(
            r#"{"id":"t","disciplinas":[{"id":"lp","questoes":50,"assuntos":[{"id":"a","questoes":50}]}],
            "classificacao":{"corte":0.6,"primeiro":0.9}}"#,
        )
        .unwrap();
        let mut cc = Concurso::novo(s);
        cc.banco.insert("a".into(), (0.0, 0.0));
        let m = Modelo::novo();
        let mut o = OpcoesPrevisao::em(0);
        o.n = 20_000;
        let p = prever(&m, &cc, &o);
        // conta exata integrando θ ~ N(0, V0+VD+VA) e δ_prova ~ N(0, 0.25²)
        let mut rr = Rng::new(3);
        let mut e = 0.0;
        let k = 200_000;
        let v = crate::medida::param::V0 + crate::medida::param::VD + crate::medida::param::VA;
        for _ in 0..k {
            let th = v.sqrt() * rr.n() - 0.25 * rr.n();
            let s = sig(th);
            e += s + (1.0 - s) * 0.2;
        }
        let exato = 50.0 * e / k as f64;
        assert!((p.esperado - exato).abs() < 0.35, "MC {} x exato {}", p.esperado, exato);
        assert!(p.p_aprov >= p.p_imed && p.p_imed >= p.p1);
    }

    #[test]
    fn melhorar_um_assunto_aumenta_a_nota() {
        let s: Spec = serde_json::from_str(
            r#"{"id":"t","disciplinas":[{"id":"lp","questoes":20,"assuntos":[{"id":"a","questoes":10},{"id":"b","questoes":10}]}]}"#,
        )
        .unwrap();
        let cc = Concurso::novo(s);
        let m = Modelo::novo();
        let base = prever(&m, &cc, &OpcoesPrevisao::em(0));
        let mut o = OpcoesPrevisao::em(0);
        o.ajuste.insert("a".into(), 1.0);
        let melhor = prever(&m, &cc, &o);
        assert!(melhor.esperado > base.esperado + 0.5);
    }
}
