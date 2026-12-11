//! 4. PREVISÃO — Monte Carlo do edital: "se a prova fosse hoje" e "no dia da prova".
//!
//! Sorteia milhares de provas pelo edital (o assunto de cada questão pela composição, a
//! dificuldade de cada item e da prova inteira), sorteia a habilidade dentro da incerteza,
//! aplica a pontuação da banca (inclusive "uma errada anula uma certa", com a estratégia de
//! deixar em branco) e as regras eliminatórias, e compara com a nota de corte, a nota das
//! vagas imediatas e a do 1º lugar (estimadas na spec, com incerteza).
//!
//! Regras do edital que dependem do atleta (D-032, `estrategia.rs`): redação sorteada do nível
//! estimado dele (elimina abaixo do mínimo e soma se classifica); portão intermediário (ex.:
//! Transpetro, só os primeiros nos Específicos têm o total apurado); e, onde a errada desconta,
//! a regra de responder ou deixar em branco tirada da calibração da certeza dele.
//! Cada prova simulada consome sempre o mesmo número de sorteios, aconteça o que acontecer:
//! assim o valor do estudo compara cenários com números aleatórios comuns de verdade.

use crate::estrategia::{self, CalibCe, EstRedacao};
use crate::medida::Modelo;
use crate::num::{clamp, sig, Rng};
use crate::regras::{aplicar_redacao, avaliar_regras, Parcial};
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
    /// Nível de redação do atleta (None = prior da spec).
    pub redacao: Option<EstRedacao>,
    /// Melhora hipotética da redação (fração da nota máxima): valor do estudo.
    pub ajuste_redacao: f64,
    /// Calibração da certeza onde a errada desconta (None = prior).
    pub calib: Option<CalibCe>,
}
impl OpcoesPrevisao {
    pub fn em(t: i64) -> Self {
        OpcoesPrevisao { n: 4000, semente: 7, ajuste: HashMap::new(), ajuste_global: 0.0, sd_extra: 0.0, t, redacao: None, ajuste_redacao: 0.0, calib: None }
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
    /// Barrado no portão intermediário (não eliminado, mas sem classificação).
    pub p_portao: f64,
    pub redacao: Option<ResumoRedacao>,
    /// Meta conservadora (90% de segurança sobre o corte estimado).
    pub meta: estrategia::Meta,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResumoRedacao {
    /// Chance de passar no mínimo da redação.
    pub p_ok: f64,
    /// Nota esperada (pontos) e desvio do nível do atleta.
    pub media: f64,
    pub sd: f64,
    pub minimo: f64,
    pub pontos: f64,
    pub classifica: bool,
    /// Redações corrigidas usadas (0 = só o prior).
    pub n: u32,
    pub medida: bool,
}

struct Vaga {
    di: usize,
    c: f64,
    chuta_sempre: bool,
    /// A errada desconta: responder ou não é decisão (regra da calibração).
    penaliza: bool,
}

pub fn prever(m: &Modelo, cc: &Concurso, o: &OpcoesPrevisao) -> Previsao {
    let comp = &cc.comp;
    let discs: Vec<String> = comp.iter().map(|x| cc.disc[x.d].id.clone()).collect();
    let asss: Vec<String> = comp.iter().flat_map(|x| x.assuntos.iter().map(|(a, _)| a.clone())).collect();
    let a_i: HashMap<&str, usize> = asss.iter().enumerate().map(|(i, a)| (a.as_str(), i)).collect();
    let hab: Vec<_> = asss.iter().map(|a| m.habilidade(cc, a, o.t)).collect();
    let g = hab.first().map_or((m.g.m, m.g.v), |h| h.g);
    // disciplina: média das camadas de disciplina dos assuntos dela (e da carga no geral, D-059)
    let (dm, bdm): (Vec<(f64, f64)>, Vec<f64>) = comp
        .iter()
        .map(|x| {
            let k = x.assuntos.len().max(1) as f64;
            let (s, v, b) = x.assuntos.iter().fold((0.0, 0.0, 0.0), |(s, v, b), (a, _)| {
                let h = &hab[a_i[a.as_str()]];
                (s + h.d.0, v + h.d.1, b + h.bd)
            });
            ((s / k, v / k), b / k)
        })
        .unzip();
    let am: Vec<(f64, f64)> = hab.iter().map(|h| h.a).collect();
    let bam: Vec<f64> = hab.iter().map(|h| h.ba).collect();
    let aj: Vec<f64> = asss.iter().map(|a| o.ajuste.get(a).copied().unwrap_or(0.0)).collect();
    let pt = &cc.spec.pontuacao;
    let cls = &cc.spec.classificacao;
    let mb: Vec<(f64, f64)> = asss.iter().map(|a| cc.banco_de(a)).collect();
    let mut vagas = Vec::new();
    // Composição de cada disciplina (D-047): a incidência é uma estimativa feita com poucas
    // provas, então cada prova simulada sorteia a SUA composição de uma Dirichlet com média na
    // incidência e concentração = provas observadas × questões. Banca pouco conhecida, previsão
    // mais larga. Os sorteios da Dirichlet vêm de um fluxo próprio por prova (semente, índice):
    // a quantidade de números do fluxo principal não muda e o valor do estudo continua
    // comparando cenários com números aleatórios comuns.
    let alfas: Vec<Vec<f64>> = comp.iter().map(|x| x.assuntos.iter().map(|(_, p)| p * x.kappa).collect()).collect();
    let idx: Vec<Vec<usize>> = comp.iter().map(|x| x.assuntos.iter().map(|(a, _)| a_i[a.as_str()]).collect()).collect();
    let mut acums: Vec<Vec<(f64, usize)>> = idx.iter().map(|v| Vec::with_capacity(v.len())).collect();
    let mut sorteio_comp: Vec<f64> = Vec::new();
    for (di, x) in comp.iter().enumerate() {
        let ev_chute = x.c * pt.certa + (1.0 - x.c) * pt.errada;
        let penaliza = pt.errada < 0.0;
        let chuta_sempre = !penaliza && ev_chute > pt.branco + 1e-9;
        for _ in 0..x.n {
            vagas.push(Vaga { di, c: x.c, chuta_sempre, penaliza });
        }
    }
    // regra de responder ou deixar em branco (só onde a errada desconta)
    let calib = o.calib.clone().unwrap_or_else(|| estrategia::calibrar_ce(&[], pt));
    let (pc, pw, responde) = estrategia::tabelas_ce(&calib, pt);
    let nivel = |tab: &[f64; 3], u: f64| -> usize {
        if u < tab[0] {
            0
        } else if u < tab[0] + tab[1] {
            1
        } else {
            2
        }
    };
    // redação: nível do atleta (fração da nota máxima)
    let red = cc.spec.redacao.as_ref().filter(|r| r.pontos > 0.0);
    let est_red = o.redacao.unwrap_or_else(|| estrategia::estimar_redacao(&[], o.t, estrategia::prior_redacao(cc)));
    let (mut red_ok, mut red_soma) = (0usize, 0.0);
    let portao = cls.portao.as_ref();
    let mut barrado = 0usize;
    let mut max_bloco_portao: Option<f64> = None;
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
    for k in 0..n {
        let mut rc = Rng::new(o.semente.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (k as u64).wrapping_add(0xD1E1));
        for (di, alfa) in alfas.iter().enumerate() {
            rc.dirichlet(alfa, &mut sorteio_comp);
            let ac = &mut acums[di];
            ac.clear();
            let mut s = 0.0;
            for (p, &ai) in sorteio_comp.iter().zip(&idx[di]) {
                s += p;
                ac.push((s, ai));
            }
        }
        let zg = r.n();
        let tg = g.0 + o.ajuste_global + (g.1 + o.sd_extra * o.sd_extra).sqrt() * zg;
        // D-059: o desvio sorteado do geral entra em cada camada pela carga dela (a matéria
        // medida pelo foco não herda a incerteza do geral)
        let dev = g.1.sqrt() * zg;
        for i in 0..discs.len() {
            t_d[i] = dm[i].0 + bdm[i] * dev + dm[i].1.sqrt() * r.n();
        }
        for i in 0..asss.len() {
            t_a[i] = am[i].0 + aj[i] + bam[i] * dev + am[i].1.sqrt() * r.n();
        }
        let delta = cc.spec.ajuste_dificuldade + 0.25 * r.n();
        // sorteios da classificação e da redação: sempre os mesmos 6, antes das questões
        let (z_corte, z_prim, z_imed, z_portao, z_red, z_dia) = (r.n(), r.n(), r.n(), r.n(), r.n(), r.n());
        let mut pd: Vec<Parcial> = vec![Parcial::default(); discs.len()];
        for s in &vagas {
            let ai = sortear(&acums[s.di], r.u());
            let b = mb[ai].0 + mb[ai].1 * r.n() + delta;
            let sabe = r.u() < sig(tg + t_d[s.di] + t_a[ai] - b);
            let (u2, u3) = (r.u(), r.u());
            let x = &mut pd[s.di];
            x.n += 1;
            x.max += pt.certa;
            // a resposta que daria se marcasse: sabe, ou acerta no acaso
            let acerta = sabe || u3 < s.c;
            let marca = if s.penaliza {
                // nível de certeza dado o acerto (calibração do atleta) → regra do nível
                responde[if acerta { nivel(&pc, u2) } else { nivel(&pw, u2) }]
            } else {
                sabe || s.chuta_sempre
            };
            if !marca {
                x.pontos += pt.branco;
                x.brancos += 1;
            } else if acerta {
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
        let mut res = avaliar_regras(cc, mapa);
        if let Some(rd) = red {
            let nivel_red = est_red.media + o.ajuste_redacao + est_red.sd * z_red;
            let nota = clamp(nivel_red + estrategia::param::RED_SD_DIA * z_dia, 0.0, 1.0) * rd.pontos;
            red_soma += nota;
            if nota >= rd.minimo - 1e-9 {
                red_ok += 1;
            }
            res = aplicar_redacao(cc, res, Some(nota));
        }
        let max_class = res.max + red.filter(|x| x.classifica).map_or(0.0, |x| x.pontos);
        max_total = max_class;
        notas.push(res.final_);
        soma += res.final_;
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
        if let Some(pg) = portao {
            if let Some(b) = res.blocos.iter().find(|b| b.id == pg.bloco).filter(|b| b.max > 0.0) {
                max_bloco_portao = Some(b.max);
                let corte_pg = (pg.corte + pg.corte_sd.unwrap_or(0.05) * z_portao) * b.max;
                if b.pontos < corte_pg - 1e-9 {
                    barrado += 1;
                    continue;
                }
            }
        }
        let corte = (corte0 + cls.corte_sd.unwrap_or(0.05) * z_corte) * max_class;
        let primeiro = (prim0 + cls.primeiro_sd.unwrap_or(0.03) * z_prim) * max_class;
        let imed = corte.max((f_imed + cls.imediatas_sd.or(cls.corte_sd).unwrap_or(0.05) * z_imed) * max_class);
        let res_pontos = res.final_;
        if res_pontos >= corte {
            aprov += 1;
        }
        if res_pontos >= imed {
            imd += 1;
        }
        if res_pontos >= primeiro {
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
        p_portao: barrado as f64 / nf,
        redacao: red.map(|rd| ResumoRedacao {
            p_ok: red_ok as f64 / nf,
            media: red_soma / nf,
            sd: est_red.sd * rd.pontos,
            minimo: rd.minimo,
            pontos: rd.pontos,
            classifica: rd.classifica,
            n: est_red.n,
            medida: est_red.medida,
        }),
        meta: estrategia::meta(cc, max_total, max_bloco_portao.or_else(|| max_do_bloco(cc, portao.map(|p| p.bloco.as_str())))),
    }
}

/// Pontos máximos de um bloco da spec (para a meta do portão quando ninguém passou pela etapa).
fn max_do_bloco(cc: &Concurso, bloco: Option<&str>) -> Option<f64> {
    let b = cc.spec.blocos.iter().find(|b| Some(b.id.as_str()) == bloco)?;
    let pt = cc.spec.pontuacao.certa;
    Some(cc.disc.iter().filter(|d| b.disciplinas.contains(&d.id)).map(|d| d.n * d.peso * pt).sum())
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

    /// D-047: a composição incerta (poucas provas da banca) alarga a nota provável de quem é
    /// forte num assunto e fraco no outro; a média quase não muda. Mesma semente, mesmo resultado.
    #[test]
    fn incidencia_incerta_alarga_a_nota() {
        let cc = |provas: f64| -> Concurso {
            let s: Spec = serde_json::from_str(&format!(
                r#"{{"id":"t","historico_provas":{provas},"classificacao":{{"corte":0.6}},
                "disciplinas":[{{"id":"d","questoes":20,"assuntos":[{{"id":"a","questoes":10}},{{"id":"b","questoes":10}}]}}]}}"#
            ))
            .unwrap();
            let mut c = Concurso::novo(s);
            c.banco.insert("a".into(), (0.0, 0.0));
            c.banco.insert("b".into(), (0.0, 0.0));
            c
        };
        let m = Modelo::novo();
        let mut o = OpcoesPrevisao::em(0);
        o.n = 6000;
        o.ajuste.insert("a".into(), 4.0);
        o.ajuste.insert("b".into(), -4.0);
        let (pouca, muita) = (prever(&m, &cc(1.0), &o), prever(&m, &cc(1000.0), &o));
        let largura = |p: &Previsao| p.quantis.p90 - p.quantis.p10;
        assert!(largura(&pouca) > largura(&muita) + 1.0, "{} × {}", largura(&pouca), largura(&muita));
        assert!((pouca.esperado - muita.esperado).abs() < 0.4, "{} × {}", pouca.esperado, muita.esperado);
        assert_eq!(prever(&m, &cc(1.0), &o).esperado, pouca.esperado);
        // sem o campo: o padrão
        assert_eq!(cc(crate::spec::HISTORICO_PROVAS_PADRAO).comp[0].kappa, Concurso::novo(serde_json::from_str(
            r#"{"id":"t","disciplinas":[{"id":"d","questoes":20,"assuntos":[{"id":"a","questoes":10}]}]}"#).unwrap()).comp[0].kappa);
    }

    /// Transpetro 2026 (7.1.2 d): total alto não basta se os Específicos ficam abaixo do portão.
    #[test]
    fn portao_barra_quem_vai_mal_no_bloco() {
        let spec = |portao: &str| -> Concurso {
            let s: Spec = serde_json::from_str(&format!(
                r#"{{"id":"t","blocos":[{{"id":"g","disciplinas":["lp"]}},{{"id":"e","disciplinas":["esp"]}}],
                "classificacao":{{"corte":0.55,"corte_sd":0.01{portao}}},
                "disciplinas":[{{"id":"lp","questoes":20,"assuntos":[{{"id":"a","questoes":20}}]}},
                               {{"id":"esp","questoes":40,"assuntos":[{{"id":"b","questoes":40}}]}}]}}"#
            ))
            .unwrap();
            Concurso::novo(s)
        };
        let sem = spec("");
        let com = spec(r#","portao":{"bloco":"e","nome":"Fase 1","corte":0.75,"corte_sd":0.02}"#);
        let m = Modelo::novo();
        let mut o = OpcoesPrevisao::em(0);
        // ótimo em Português, fraco nos Específicos
        o.ajuste.insert("a".into(), 3.0);
        let a = prever(&m, &sem, &o);
        let b = prever(&m, &com, &o);
        assert!(b.p_portao > 0.2, "barrado no portão: {}", b.p_portao);
        assert!(b.p_aprov < a.p_aprov - 0.15, "{} -> {}", a.p_aprov, b.p_aprov);
        let mp = b.meta.portao.as_ref().unwrap();
        assert!((mp.max - 40.0).abs() < 1e-9 && mp.pontos > 30.0 && mp.pontos <= 40.0, "{mp:?}");
    }

    /// BB e Caixa: a redação elimina abaixo de 70. Sem nenhuma redação corrigida o risco é real;
    /// com redações boas corrigidas, cai.
    #[test]
    fn redacao_entra_na_chance() {
        let s: Spec = serde_json::from_str(
            r#"{"id":"t","classificacao":{"corte":0.5,"corte_sd":0.01},"redacao":{"pontos":100,"minimo":70},
            "disciplinas":[{"id":"lp","questoes":30,"assuntos":[{"id":"a","questoes":30}]}]}"#,
        )
        .unwrap();
        let cc = Concurso::novo(s);
        let m = Modelo::novo();
        let mut o = OpcoesPrevisao::em(0);
        o.ajuste.insert("a".into(), 3.0);
        let sem = prever(&m, &cc, &o);
        let r = sem.redacao.as_ref().unwrap();
        assert!(!r.medida && r.p_ok < 0.6, "sem redação medida: {}", r.p_ok);
        assert!(sem.elim_por.contains_key("Redação abaixo do mínimo"));
        let dia = crate::num::DIA_MS as i64;
        o.redacao = Some(estrategia::estimar_redacao(&(0..5).map(|i| (i * dia, 0.86)).collect::<Vec<_>>(), 5 * dia, None));
        let com = prever(&m, &cc, &o);
        assert!(com.redacao.as_ref().unwrap().p_ok > 0.9);
        assert!(com.p_aprov > sem.p_aprov + 0.2, "{} -> {}", sem.p_aprov, com.p_aprov);
        assert_eq!(com.meta.redacao_minimo, Some(70.0));
    }

    /// Cebraspe: quem chuta mal e marca os chutes perde ponto; a regra da calibração (chute em
    /// branco) devolve a nota. Sem desconto (Cesgranrio), nada muda.
    #[test]
    fn regra_do_certo_errado_rende_onde_a_errada_desconta() {
        let s: Spec = serde_json::from_str(
            r#"{"id":"t","formato":{"tipo":"ce","alternativas":2},"pontuacao":{"certa":1,"errada":-1,"branco":0},
            "disciplinas":[{"id":"x","questoes":100,"assuntos":[{"id":"a","questoes":100}]}]}"#,
        )
        .unwrap();
        let cc = Concurso::novo(s);
        let m = Modelo::novo();
        let p = &cc.spec.pontuacao;
        let mut resps = vec![];
        for i in 0..100 {
            resps.push((if i < 35 { 1.0 } else { 0.0 }, 0u8)); // chute: 35%
            resps.push((if i < 62 { 1.0 } else { 0.0 }, 1u8)); // dúvida: 62%
            resps.push((if i < 93 { 1.0 } else { 0.0 }, 2u8)); // certeza: 93%
        }
        let boa = estrategia::calibrar_ce(&resps, p);
        assert!(!boa.niveis[0].responder);
        // "responde tudo": a mesma calibração, mas com os chutes marcados como se compensassem
        let mut tudo = boa.clone();
        tudo.niveis[0].acerto = 0.51;
        let mut o = OpcoesPrevisao::em(0);
        o.n = 6000;
        o.calib = Some(boa);
        let a = prever(&m, &cc, &o);
        o.calib = Some(tudo);
        let b = prever(&m, &cc, &o);
        assert!(a.esperado > b.esperado + 0.5, "regra {} × responder tudo {}", a.esperado, b.esperado);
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
