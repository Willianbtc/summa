//! 3. PONTUAÇÃO DA BANCA E REGRAS DO EDITAL. A correção de uma prova e o Monte Carlo usam
//! a MESMA função: o que a previsão simula é exatamente o que a correção aplica.

use crate::spec::Concurso;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Parcial {
    pub pontos: f64,
    pub max: f64,
    pub acertos: u32,
    pub erros: u32,
    pub brancos: u32,
    pub n: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoBloco {
    pub id: String,
    pub nome: String,
    pub pontos: f64,
    pub max: f64,
    pub minimo: f64,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Nota {
    pub por_disc: BTreeMap<String, Parcial>,
    pub pontos: f64,
    pub max: f64,
    pub blocos: Vec<ResultadoBloco>,
    pub motivos: Vec<String>,
    pub aprovado: bool,
    pub redacao: Option<NotaRedacao>,
    pub pendente: bool,
    /// Nota de classificação (objetiva + redação, se a redação classifica).
    pub final_: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotaRedacao {
    pub nota: Option<f64>,
    pub pontos: f64,
    pub minimo: f64,
    pub classifica: bool,
    pub ok: Option<bool>,
}

/// Item respondido para correção.
#[derive(Debug, Clone)]
pub struct ItemCorrigido {
    pub d: String,
    /// 1 certo, 0 errado, None branco.
    pub y: Option<f64>,
    pub anulada: bool,
}

pub fn fmt_num(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 {
        format!("{}", x.round() as i64)
    } else {
        format!("{:.2}", x).trim_end_matches('0').replace('.', ",")
    }
}

/// Pontos de um item pela regra da banca (None = anulada desconsiderada).
pub fn pontuacao_item(cc: &Concurso, y: Option<f64>, anulada: bool) -> Option<f64> {
    let p = &cc.spec.pontuacao;
    if anulada {
        return if cc.spec.anuladas.as_deref() == Some("desconsiderar") { None } else { Some(p.certa) };
    }
    Some(match y {
        None => p.branco,
        Some(v) if v >= 0.5 => p.certa,
        Some(_) => p.errada,
    })
}

fn limite(minimo: Option<f64>, fracao: Option<f64>, max: f64) -> f64 {
    if let Some(m) = minimo {
        m
    } else if let Some(f) = fracao {
        (f * max * 100.0).round() / 100.0
    } else {
        0.0
    }
}

/// Aplica blocos e eliminatórias da spec.
pub fn avaliar_regras(cc: &Concurso, por_disc: BTreeMap<String, Parcial>) -> Nota {
    let peso = |id: &str| cc.disc.iter().find(|d| d.id == id).map_or(1.0, |d| d.peso);
    let nome = |id: &str| cc.disc.iter().find(|d| d.id == id).map_or(id.to_string(), |d| d.nome.clone());
    let (mut pontos, mut max) = (0.0, 0.0);
    for (id, x) in &por_disc {
        let w = peso(id);
        pontos += x.pontos * w;
        max += x.max * w;
    }
    let soma = |ids: &[String]| {
        ids.iter().fold((0.0, 0.0), |(p, m), id| match por_disc.get(id) {
            Some(x) => (p + x.pontos * peso(id), m + x.max * peso(id)),
            None => (p, m),
        })
    };
    let mut motivos = Vec::new();
    let blocos: Vec<ResultadoBloco> = cc
        .spec
        .blocos
        .iter()
        .map(|b| {
            let (p, m) = soma(&b.disciplinas);
            let minimo = limite(b.minimo, b.fracao, m);
            ResultadoBloco { id: b.id.clone(), nome: b.nome.clone(), pontos: p, max: m, minimo, ok: m == 0.0 || p >= minimo - 1e-9 }
        })
        .collect();
    for b in &blocos {
        if !b.ok {
            motivos.push(format!("{} abaixo do mínimo ({} de {})", b.nome, fmt_num(b.pontos), fmt_num(b.minimo)));
        }
    }
    for r in &cc.spec.eliminatorias {
        match r.tipo.as_str() {
            "zero" => {
                for id in &r.disciplinas {
                    if let Some(x) = por_disc.get(id) {
                        if x.max > 0.0 && x.pontos <= 0.0 {
                            motivos.push(format!("Zerou {}", nome(id)));
                        }
                    }
                }
            }
            "minimo_total" => {
                let m = limite(r.minimo, r.fracao, max);
                if pontos < m - 1e-9 {
                    motivos.push(format!("Total abaixo do mínimo ({} de {})", fmt_num(pontos), fmt_num(m)));
                }
            }
            "minimo_disciplina" => {
                if let Some(id) = &r.disciplina {
                    if let Some(x) = por_disc.get(id) {
                        if x.max > 0.0 {
                            let m = limite(r.minimo, r.fracao, x.max);
                            if x.pontos < m - 1e-9 {
                                motivos.push(format!("{} abaixo do mínimo ({} de {})", nome(id), fmt_num(x.pontos), fmt_num(m)));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let aprovado = motivos.is_empty();
    Nota { por_disc, pontos, max, blocos, motivos, aprovado, redacao: None, pendente: false, final_: pontos }
}

/// Redação: nota trazida pela correção (0 a `pontos`, ou None = pendente). Abaixo do mínimo
/// elimina; se `classifica`, entra no total da classificação.
pub fn aplicar_redacao(cc: &Concurso, mut nota: Nota, nota_red: Option<f64>) -> Nota {
    let Some(r) = &cc.spec.redacao else { return nota };
    let ok = nota_red.map(|x| x >= r.minimo - 1e-9);
    if ok == Some(false) {
        nota.motivos.push(format!("Redação abaixo do mínimo ({} de {})", fmt_num(nota_red.unwrap_or(0.0)), fmt_num(r.minimo)));
    }
    nota.aprovado = nota.motivos.is_empty();
    nota.pendente = ok.is_none();
    nota.final_ = if r.classifica { nota.pontos + nota_red.unwrap_or(0.0) } else { nota.pontos };
    nota.redacao = Some(NotaRedacao { nota: nota_red, pontos: r.pontos, minimo: r.minimo, classifica: r.classifica, ok });
    nota
}

/// Corrige uma lista de itens respondidos.
pub fn pontuar(cc: &Concurso, itens: &[ItemCorrigido]) -> Nota {
    let mut por_disc: BTreeMap<String, Parcial> = BTreeMap::new();
    let certa = cc.spec.pontuacao.certa;
    for it in itens {
        let Some(p) = pontuacao_item(cc, it.y, it.anulada) else { continue };
        let x = por_disc.entry(it.d.clone()).or_default();
        x.n += 1;
        x.max += certa;
        x.pontos += p;
        if it.anulada || it.y.map_or(false, |v| v >= 0.5) {
            x.acertos += 1;
        } else if it.y.is_none() {
            x.brancos += 1;
        } else {
            x.erros += 1;
        }
    }
    avaliar_regras(cc, por_disc)
}

/// D-042: só uma prova com pelo menos esta fração das questões do edital recebe o veredito do
/// edital (habilitado/eliminado) e vale como "simulado completo". Treino de aula e mini simulado
/// de 3 questões não são prova: os mínimos por bloco foram feitos para a prova inteira.
pub const FRACAO_PROVA_COMPLETA: f64 = 0.8;

/// Questões objetivas previstas no edital (soma das disciplinas).
pub fn questoes_do_edital(cc: &Concurso) -> f64 {
    cc.spec.disciplinas.iter().map(|d| d.questoes.max(0.0)).sum()
}

/// A prova corrigida com `n` questões tem tamanho de prova do edital?
pub fn prova_completa(cc: &Concurso, n: u32) -> bool {
    let total = questoes_do_edital(cc);
    total <= 0.0 || n as f64 + 1e-9 >= FRACAO_PROVA_COMPLETA * total
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::spec::Spec;

    fn cesgranrio() -> Concurso {
        let s: Spec = serde_json::from_str(
            r#"{"id":"t","pontuacao":{"certa":1,"errada":0,"branco":0},
            "blocos":[{"id":"g","nome":"Gerais","disciplinas":["lp","mat"],"minimo":10}],
            "eliminatorias":[{"tipo":"zero","disciplinas":["lp","mat"]}],
            "disciplinas":[{"id":"lp","nome":"Português","questoes":10,"assuntos":[{"id":"a","questoes":10}]},
                           {"id":"mat","nome":"Matemática","questoes":10,"assuntos":[{"id":"b","questoes":10}]}]}"#,
        )
        .unwrap();
        Concurso::novo(s)
    }

    #[test]
    fn zerar_elimina() {
        let cc = cesgranrio();
        let mut itens = vec![];
        for _ in 0..10 {
            itens.push(ItemCorrigido { d: "lp".into(), y: Some(1.0), anulada: false });
            itens.push(ItemCorrigido { d: "mat".into(), y: Some(0.0), anulada: false });
        }
        let n = pontuar(&cc, &itens);
        assert_eq!(n.pontos, 10.0);
        assert!(!n.aprovado);
        assert!(n.motivos.iter().any(|m| m.contains("Zerou Matemática")));
    }

    #[test]
    fn cebraspe_errada_anula_certa() {
        let s: Spec = serde_json::from_str(
            r#"{"id":"c","formato":{"tipo":"ce","alternativas":2},"pontuacao":{"certa":1,"errada":-1,"branco":0},
            "eliminatorias":[{"tipo":"minimo_total","minimo":5}],
            "disciplinas":[{"id":"x","questoes":10,"assuntos":[{"id":"a","questoes":10}]}]}"#,
        )
        .unwrap();
        let cc = Concurso::novo(s);
        let itens: Vec<_> = (0..10)
            .map(|i| ItemCorrigido { d: "x".into(), y: if i < 6 { Some(1.0) } else if i < 9 { Some(0.0) } else { None }, anulada: false })
            .collect();
        let n = pontuar(&cc, &itens);
        assert_eq!(n.pontos, 3.0);
        assert!(!n.aprovado);
    }

    #[test]
    fn anulada_vale_ponto() {
        let cc = cesgranrio();
        let n = pontuar(&cc, &[ItemCorrigido { d: "lp".into(), y: Some(0.0), anulada: true }]);
        assert_eq!(n.pontos, 1.0);
    }

    #[test]
    fn treino_curto_nao_e_prova_do_edital() {
        // D-042: edital de 20 questões; 3 questões é treino, 16 (80%) já é prova
        let cc = cesgranrio();
        assert_eq!(questoes_do_edital(&cc), 20.0);
        assert!(!prova_completa(&cc, 3));
        assert!(!prova_completa(&cc, 15));
        assert!(prova_completa(&cc, 16));
        assert!(prova_completa(&cc, 20));
    }
}
