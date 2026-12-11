//! # summa-nucleo
//!
//! Tudo o que fica entre o motor (matemática pura) e as telas: a pasta do atleta, o banco
//! SQLite, a importação de questões, as sessões e as análises. O app (Tauri) e a linha de
//! comando `summa` (usada pela IA do estudante) chamam as MESMAS funções daqui.

pub mod analise;
pub mod api;
pub mod aulas;
pub mod banco;
pub mod dificuldade;
pub mod esquema;
pub mod estatisticas;
pub mod fluxo;
pub mod foco;
pub mod importar;
pub mod pasta;
pub mod pendencias;
pub mod prompts;
pub mod semente;
pub mod sessao;

/// Que programa gerou um número: versão do Summa, do modelo matemático e do esquema do banco.
/// Vai no relatório da IA (um relatório sem versão escondeu um `summa.exe` velho por um dia).
pub fn versao() -> serde_json::Value {
    serde_json::json!({
        "programa": env!("CARGO_PKG_VERSION"),
        "modelo": summa_motor::VERSAO_MODELO,
        "esquema": esquema::versao_conhecida(),
    })
}

pub use aulas::FiltroAulas;
pub use banco::{Banco, Filtro};
pub use importar::Relatorio;
pub use sessao::OpcoesSessao;

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;
    use std::collections::HashSet;

    fn banco_com_concurso() -> Banco {
        let mut b = Banco::em_memoria().unwrap();
        b.importar_valor(
            &json!({"id": "tc", "nome": "Teste", "banca": "X", "duracao_min": 60,
                "pontuacao": {"certa": 1, "errada": 0, "branco": 0},
                "blocos": [{"id": "g", "nome": "Gerais", "disciplinas": ["lp"], "fracao": 0.5}],
                "classificacao": {"corte": 0.6, "primeiro": 0.9},
                "disciplinas": [{"id": "lp", "nome": "Português", "questoes": 4,
                    "assuntos": [{"id": "lp-a", "nome": "Crase", "questoes": 2}, {"id": "lp-b", "nome": "Regência", "questoes": 2}]}]}),
            "spec",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        let qs: Vec<_> = (0..12)
            .map(|i| {
                json!({"id": format!("tc-q{i:02}"), "numero": i + 1, "disciplina": "lp", "assunto": if i % 2 == 0 { "lp-a" } else { "lp-b" },
                    "enunciado": format!("Questão {i}"), "alternativas": {"A": "a", "B": "b", "C": "c", "D": "d", "E": "e"},
                    "correta": "C", "comentario": "porque C", "fonte": "oficial", "banca": "X", "ano": 2024})
            })
            .collect();
        let r = b
            .importar_valor(&json!({"id": "tc-prova", "concurso": "tc", "tipo": "prova", "titulo": "Prova 1", "duracao_min": 60, "questoes": qs}), "x", &Default::default(), &Default::default())
            .unwrap();
        assert_eq!(r.questoes_novas, 12);
        assert_eq!(r.provas, 1);
        b
    }

    #[test]
    fn fluxo_completo_simulado_rating_painel() {
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("Atleta", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some("tc-prova".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        // simulado não revela gabarito antes do fim
        assert!(s["itens"][0]["correta"].is_null());
        for (i, it) in s["itens"].as_array().unwrap().iter().enumerate() {
            let q = it["id"].as_str().unwrap();
            let r = if i < 9 { "C" } else { "A" };
            let fb = b.responder(sid, q, Some(r), Some(2), Some(60_000)).unwrap();
            assert!(fb.get("correta").is_none());
        }
        let fim = b.finalizar(sid, None).unwrap();
        assert_eq!(fim["estado"], "finalizada");
        assert_eq!(fim["nota"]["pontos"], 9.0);
        assert!(fim["itens"][0]["correta"].as_str() == Some("C"));
        assert!(fim["rating_depois"].as_f64().unwrap() > 0.0);
        let p = b.painel(u, "tc").unwrap();
        assert!(p["previsao_hoje"]["p_aprov"].as_f64().is_some());
        assert_eq!(p["numeros"]["respondidas"], 12);
    }

    #[test]
    fn dificuldade_da_ia_entra_no_calculo_e_sobrevive_a_reimportacao() {
        // D-046: pacote `dificuldades` → b pelo nível, vb do protocolo, média entre IAs
        use summa_motor::medida::param;
        let mut b = banco_com_concurso();
        let pac = |autor: &str, itens: serde_json::Value| json!({"summa": 1, "tipo": "dificuldades", "protocolo": "ancoras-1", "autor": autor, "itens": itens});
        let r = b
            .importar_valor(
                &pac("ia-a", json!([{"questao": "tc-q00", "nivel": 1, "porque": "um passo"}, {"questao": "tc-q01", "nivel": 5},
                    {"questao": "tc-q02", "nivel": 7}, {"questao": "tc-q02", "nivel": 2.5}, {"questao": "nao-existe", "nivel": 3}])),
                "d",
                &Default::default(),
                &Default::default(),
            )
            .unwrap();
        assert_eq!(r.dificuldades, 2);
        assert_eq!(r.erros.len(), 3, "{:?}", r.erros);
        // sem protocolo ou com protocolo desconhecido: recusa o arquivo inteiro
        let sem = json!({"summa": 1, "tipo": "dificuldades", "autor": "x", "itens": []});
        assert!(b.importar_valor(&sem, "d", &Default::default(), &Default::default()).is_err());
        let outro = json!({"summa": 1, "tipo": "dificuldades", "protocolo": "outro", "autor": "x", "itens": []});
        assert!(b.importar_valor(&outro, "d", &Default::default(), &Default::default()).is_err());

        let itens = b.itens().unwrap();
        assert!((itens["tc-q00"].b + 1.2).abs() < 1e-9);
        assert!((itens["tc-q01"].b - 1.2).abs() < 1e-9);
        assert_eq!(itens["tc-q00"].vb, param::VB_PROTOCOLO);
        assert_eq!(itens["tc-q00"].sem_ia, Some((0.0, param::VB)), "guarda o b de antes para a auditoria");
        assert!(itens["tc-q03"].nivel_ia.is_none() && itens["tc-q03"].sem_ia.is_none());

        // reimportar a questão (corrigir o gabarito, por exemplo) não apaga a classificação
        let q = json!({"id": "tc-q00", "disciplina": "lp", "assunto": "lp-a", "enunciado": "Questão 0 corrigida",
            "alternativas": {"A": "a", "B": "b", "C": "c", "D": "d", "E": "e"}, "correta": "B", "fonte": "oficial", "banca": "X"});
        b.importar_valor(&json!({"summa": 1, "tipo": "pacote", "concurso": "tc", "questoes": [q]}), "x", &Default::default(), &Default::default()).unwrap();
        assert!((b.itens().unwrap()["tc-q00"].b + 1.2).abs() < 1e-9);

        // outra IA classifica a mesma questão: média dos níveis; a mesma IA de novo: substitui
        b.importar_valor(&pac("ia-b", json!([{"questao": "tc-q00", "nivel": 3}])), "d", &Default::default(), &Default::default()).unwrap();
        assert!((b.itens().unwrap()["tc-q00"].b + 0.6).abs() < 1e-9);
        b.importar_valor(&pac("ia-b", json!([{"questao": "tc-q00", "nivel": 1}])), "d", &Default::default(), &Default::default()).unwrap();
        assert!((b.itens().unwrap()["tc-q00"].b + 1.2).abs() < 1e-9);
        let n: i64 = b.c.query_row("SELECT COUNT(*) FROM dificuldades", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 3);

        // cobertura e prompt: o prompt traz a régua, o formato e só as que faltam
        let cob = b.cobertura_dificuldade("tc").unwrap();
        assert_eq!(cob["classificadas"], 2);
        assert_eq!(cob["questoes"], 12);
        let pr = b.prompt_dificuldade("tc", &dificuldade::FiltroDificuldade { limite: 50, ..Default::default() }).unwrap();
        assert!(pr.contains("\"tipo\": \"dificuldades\"") && pr.contains("ancoras-1") && pr.contains("GABARITO"));
        assert!(!pr.contains("### [1] tc-q00 ") && pr.contains("tc-q03"), "já classificada vai para a régua, não para o lote");
        assert!(pr.contains("RÉGUA DO NÓ"));
    }

    #[test]
    fn auditoria_diz_se_a_dificuldade_da_ia_ajuda() {
        // Um atleta de habilidade fixa responde 600 questões cujas dificuldades verdadeiras vão
        // de −1,2 a +1,2. Classificação certa: o Brier com ela é menor ("ajuda"). Classificação
        // invertida: maior ("atrapalha"). Sem classificação: nada a auditar.
        use crate::analise::{auditoria_dificuldade, Resp};
        use crate::banco::ItemInfo;
        use summa_motor::medida::{b_do_nivel, param};
        let mut rng = summa_motor::num::Rng::new(46);
        let monta = |sinal: f64, rng: &mut summa_motor::num::Rng| {
            let mut itens = std::collections::HashMap::new();
            let mut resps = Vec::new();
            for i in 0..600 {
                let nivel = (i % 5 + 1) as f64;
                let b_v = b_do_nivel(nivel);
                let id = format!("q{i}");
                itens.insert(id.clone(), ItemInfo {
                    id: id.clone(), concurso: Some("tc".into()), disciplina: Some("lp".into()), assunto: Some("lp-a".into()),
                    taxon: Some(format!("lp.n{}", i % 4)), tipo: "me".into(), c: 0.2, b: sinal * b_v, vb: param::VB_PROTOCOLO,
                    anulada: false, correta: Some("A".into()), banca: None, nivel_ia: Some(nivel), sem_ia: Some((0.0, param::VB)),
                });
                let p = 0.2 + 0.8 * summa_motor::num::sig(0.3 - b_v);
                let y = if rng.u() < p { 1.0 } else { 0.0 };
                resps.push(Resp { id: i as i64, sessao: Some(1), questao: id, resposta: Some("A".into()), y: Some(y), certeza: Some(2),
                    causa: None, ms: Some(60_000), t: 1_000 + i as i64 * 60_000, ordem: Some(i as i64), ranqueada: true, primeira: true, modo: Some("avulsa".into()) });
            }
            (itens, resps)
        };
        let (itens, resps) = monta(1.0, &mut rng);
        let a = auditoria_dificuldade(&resps, &itens);
        assert_eq!(a["n"], 600);
        assert_eq!(a["veredito"], "ajuda", "{a}");
        assert!(a["brier_com"].as_f64().unwrap() < a["brier_sem"].as_f64().unwrap());
        let (itens, resps) = monta(-1.0, &mut rng);
        assert_eq!(auditoria_dificuldade(&resps, &itens)["veredito"], "atrapalha");
        // poucas respostas: medindo
        let (itens, resps) = monta(1.0, &mut rng);
        assert_eq!(auditoria_dificuldade(&resps[..20], &itens)["veredito"], "medindo");
        let sem: std::collections::HashMap<String, ItemInfo> =
            itens.into_iter().map(|(k, mut v)| { v.nivel_ia = None; v.sem_ia = None; (k, v) }).collect();
        assert!(auditoria_dificuldade(&resps, &sem).is_null());
    }

    #[test]
    fn treino_da_aula_fica_fora_do_rating() {
        // D-042: questão de treino de aula respondida depois de a aula estar na pasta não conta
        // no rating, a avulsa não a sorteia, e a questão de IA tem dificuldade mais incerta.
        let dir = std::env::temp_dir().join(format!("summa-teste-d042-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("aulas")).unwrap();
        let mut b = banco_com_concurso();
        b.pasta = dir.clone();
        let q = |id: &str| json!({"id": id, "disciplina": "lp", "assunto": "lp-a", "enunciado": id, "origem": "ia",
            "alternativas": {"A": "a", "B": "b", "C": "c", "D": "d", "E": "e"}, "correta": "C", "comentario": "porque C"});
        b.importar_valor(
            &json!({"summa": 1, "tipo": "pacote", "id": "ia", "concurso": "tc", "questoes": [q("tc-ia1"), q("tc-ia2"), q("tc-ia3")],
                "provas": [{"id": "p1", "concurso": "tc", "questoes": ["tc-ia1"]}, {"id": "p2", "concurso": "tc", "questoes": ["tc-ia2", "tc-q01"]}]}),
            "x",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        let itens = b.itens().unwrap();
        assert_eq!(itens["tc-ia1"].vb, summa_motor::medida::param::VB_IA);
        assert_eq!(itens["tc-q00"].vb, summa_motor::medida::param::VB);
        let u = b.criar_usuario("A", None).unwrap();
        let simulado = |b: &mut Banco, prova: &str| {
            let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some(prova.into()), concurso: Some("tc".into()), ..Default::default() }).unwrap();
            let sid = s["id"].as_i64().unwrap();
            for it in s["itens"].as_array().unwrap() {
                b.responder(sid, it["id"].as_str().unwrap(), Some("C"), Some(2), Some(30_000)).unwrap();
            }
            b.finalizar(sid, None).unwrap();
        };
        let contou = |b: &Banco, questao: &str| -> bool {
            b.c.query_row("SELECT ranqueada FROM respostas WHERE usuario = ?1 AND questao = ?2", rusqlite::params![u, questao], |r| r.get::<_, i64>(0)).unwrap() != 0
        };
        // respondida ANTES de existir a aula: conta
        simulado(&mut b, "p1");
        assert!(contou(&b, "tc-ia1"));
        std::thread::sleep(std::time::Duration::from_millis(30));
        // aula antiga (sem `pratica`): treino = as de origem ia listadas; a questão explicada (oficial) não é treino
        std::fs::write(
            dir.join("aulas/a.html"),
            r#"<script type="application/json" id="summa-aula">{"questoes":["tc-q00","tc-ia1","tc-ia2"]}</script>"#,
        )
        .unwrap();
        // aula nova: o treino vem do campo `pratica`, mesmo que seja oficial
        std::fs::write(dir.join("aulas/b.html"), r#"<script type="application/json" id="summa-aula">{"questoes":["tc-q02"],"pratica":["tc-q02"]}</script>"#).unwrap();
        let de_aula = b.questoes_de_aula().unwrap();
        let mut ks: Vec<&String> = de_aula.keys().collect();
        ks.sort();
        assert_eq!(ks, vec!["tc-ia1", "tc-ia2", "tc-q02"]);
        // respondida DEPOIS: não conta; a oficial da mesma partida conta
        simulado(&mut b, "p2");
        assert!(!contou(&b, "tc-ia2"));
        assert!(contou(&b, "tc-q01"));
        // a avulsa (ranqueada) nunca sorteia treino de aula
        let mut ja = HashSet::new();
        while let Some(id) = b.proxima_avulsa(u, "tc", &ja).unwrap() {
            assert!(!de_aula.contains_key(&id), "a avulsa sorteou {id}");
            ja.insert(id);
        }
        assert!(ja.contains("tc-ia3"));
        // refazer as marcas (migração v7) respeita o instante: a de antes da aula continua contando
        b.refazer_marcas_de_todos().unwrap();
        assert!(contou(&b, "tc-ia1"));
        assert!(!contou(&b, "tc-ia2"));
        // progresso do treino na aula, fora do rating
        let aulas = b.aulas(&crate::aulas::FiltroAulas { usuario: Some(u), ..Default::default() }).unwrap();
        let a = aulas.iter().find(|a| a["arquivo"] == "a.html").unwrap();
        assert_eq!(a["treino"], json!({"total": 2, "respondidas": 2, "certas": 2}));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn treino_curto_nao_tem_veredito_do_edital() {
        // D-042: o treino da aula (3 questões de um edital de 4, menos de 80%) acertou tudo e
        // aparecia "Eliminado" pelo mínimo do bloco. Prova curta não tem veredito do edital.
        let mut b = banco_com_concurso();
        b.importar_valor(
            &json!({"summa": 1, "tipo": "pacote", "id": "aula", "concurso": "tc", "questoes": [],
                "provas": [{"id": "tc-treino-aula", "concurso": "tc", "titulo": "Treino da aula", "duracao_min": 15, "questoes": ["tc-q00", "tc-q01", "tc-q02"]}]}),
            "x",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        let u = b.criar_usuario("A", None).unwrap();
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some("tc-treino-aula".into()), concurso: Some("tc".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        for it in s["itens"].as_array().unwrap() {
            b.responder(sid, it["id"].as_str().unwrap(), Some("C"), Some(2), Some(30_000)).unwrap();
        }
        let fim = b.finalizar(sid, None).unwrap();
        assert_eq!(fim["nota"]["pontos"], 3.0);
        assert_eq!(fim["nota"]["parcial"], true);
        assert_eq!(fim["nota"]["questoes_edital"], 4.0);
        assert_eq!(fim["nota"]["motivos"].as_array().unwrap().len(), 0);
        assert_eq!(fim["nota"]["blocos"].as_array().unwrap().len(), 0);
        assert_eq!(b.sessoes_recentes(u, 5).unwrap()[0]["nota"]["parcial"], true);
        let provas = b.listar_provas(Some("tc"), Some(u)).unwrap();
        let p = provas.iter().find(|p| p["id"] == "tc-treino-aula").unwrap();
        assert_eq!(p["feita"]["nota"]["parcial"], true);
        // não vale como "simulado completo" para a exigência de Mestre
        assert!(!b.ativo_em_simulado(u, "tc").unwrap());
        // a prova inteira continua com o veredito do edital
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some("tc-prova".into()), concurso: Some("tc".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        for it in s["itens"].as_array().unwrap() {
            b.responder(sid, it["id"].as_str().unwrap(), Some("A"), Some(0), Some(30_000)).unwrap();
        }
        let fim = b.finalizar(sid, None).unwrap();
        assert_eq!(fim["nota"]["parcial"], false);
        assert_eq!(fim["nota"]["aprovado"], false);
        assert!(!fim["nota"]["motivos"].as_array().unwrap().is_empty());
        assert!(b.ativo_em_simulado(u, "tc").unwrap());
    }

    #[test]
    fn repetida_nao_conta_no_rating() {
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("A", None).unwrap();
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "avulsa".into(), concurso: Some("tc".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        let q = s["itens"][0]["id"].as_str().unwrap().to_string();
        let fb = b.responder(sid, &q, Some("C"), Some(2), Some(30_000)).unwrap();
        assert_eq!(fb["contou_no_rating"], true);
        assert!(fb["rating"]["delta"].as_f64().unwrap() > 0.0);
        // a mesma questão num treino não conta
        let t = b
            .iniciar_sessao(u, &OpcoesSessao { modo: "treino".into(), concurso: Some("tc".into()), quantidade: Some(50), ..Default::default() })
            .unwrap();
        let tid = t["id"].as_i64().unwrap();
        let fb2 = b.responder(tid, &q, Some("A"), Some(0), None).unwrap();
        assert_eq!(fb2["contou_no_rating"], false);
        assert_eq!(fb2["correta"], "C");
    }

    /// D-059: ranqueada por matéria, aqui num assunto: o algoritmo escolhe cada questão só dentro do
    /// foco, conta no rating (geral e da disciplina) e não mexe no nível geral do modelo.
    #[test]
    fn ranqueada_por_materia() {
        use crate::sessao::Foco;
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("A", None).unwrap();
        let foco = |a: &str| Some(Foco { disciplina: None, assunto: Some(a.into()) });
        assert!(b.iniciar_sessao(u, &OpcoesSessao { modo: "materia".into(), concurso: Some("tc".into()), ..Default::default() }).is_err(), "sem foco");
        assert!(b.iniciar_sessao(u, &OpcoesSessao { modo: "materia".into(), concurso: Some("tc".into()), foco: foco("nao-tem"), ..Default::default() }).is_err());
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "materia".into(), concurso: Some("tc".into()), foco: foco("lp-a"), ..Default::default() }).unwrap();
        assert_eq!(s["ranqueada"], true);
        let sid = s["id"].as_i64().unwrap();
        let mut vistas = Vec::new();
        let mut q = s["itens"][0]["id"].as_str().unwrap().to_string();
        for k in 0..6 {
            let n: usize = q[4..].parse().unwrap();
            assert_eq!(n % 2, 0, "{q} não é de Crase");
            assert!(!vistas.contains(&q));
            vistas.push(q.clone());
            let fb = b.responder(sid, &q, Some("C"), Some(2), Some(30_000)).unwrap();
            assert_eq!(fb["contou_no_rating"], true);
            assert_eq!(fb["rating"]["disciplina"]["nome"], "Português");
            assert!(fb["rating"]["disciplina"]["delta"].as_f64().unwrap() > 0.0, "{fb}");
            if k < 5 {
                let s2 = b.avancar_avulsa(sid).unwrap();
                q = s2["itens"].as_array().unwrap().last().unwrap()["id"].as_str().unwrap().to_string();
            }
        }
        // as 6 de Crase acabaram; o foco não serve Regência no lugar
        assert!(b.avancar_avulsa(sid).is_err());
        // entram no modelo ranqueado como evidência escolhida: o geral não se mexe
        let resps = b.respostas_usuario(u).unwrap();
        assert!(resps.iter().all(|r| r.modo.as_deref() == Some("materia") && r.ranqueada));
        let mr = crate::analise::modelo_ranqueado(&resps, &b.itens().unwrap(), None);
        assert_eq!(mr.n, 6);
        assert_eq!(mr.g.m, 0.0);
        // a prova deste teste é só Português: o geral e o da disciplina andam juntos
        let geral = b.rating(u, "tc", None).unwrap();
        let disc = b.rating_disciplina(u, "tc", 0).unwrap();
        assert!(geral.theta > 0.0 && disc.theta > 0.0);
        assert!(geral.r <= disc.r + 1.0, "{} x {}", geral.r, disc.r);
    }

    #[test]
    fn prompt_de_estudo_segue_o_que_aconteceu() {
        use crate::prompts::ModoIa;
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("A", None).unwrap();
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "avulsa".into(), concurso: Some("tc".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        let ultima = |s: &serde_json::Value| s["itens"].as_array().unwrap().last().unwrap()["id"].as_str().unwrap().to_string();
        let instrucoes = |p: &str| p.split("--- QUESTÃO").next().unwrap().split_whitespace().count();

        // errou com certeza e devagar: pergunta o raciocínio antes de explicar, com os dados
        let q1 = ultima(&s);
        b.responder(sid, &q1, Some("A"), Some(2), Some(400_000)).unwrap();
        let p = b.prompt_estudo_modo(&q1, Some(u), ModoIa::Chat).unwrap();
        assert!(p.contains("Marquei A, errada (a certa é C), com certeza, em 6:40 (o passo da prova é"), "{p}");
        assert!(p.contains("pergunte como eu pensei") && p.contains("Uma variação") && p.contains("Treinar, uma por vez"));
        assert!(p.contains("ainda não medido") && p.contains("Gabarito: C") && p.contains("Comentário do banco: porque C"));
        assert!(!p.contains("melhor professor") && !p.contains("MAIOR NOTA"), "sem enfeite");
        assert!(instrucoes(&p) < 330, "prompt curto: {} palavras", instrucoes(&p));
        // no Claude Code, assunto não medido: oferece a aula em HTML, sem criar sozinho
        let pc = b.prompt_estudo_modo(&q1, Some(u), ModoIa::Code).unwrap();
        assert!(pc.contains("ofereça uma aula em HTML") && pc.contains("só crie se eu disser sim") && !pc.contains("$$"));

        // antes de responder: dicas em escada, nada de gabarito; com ajuda, não conta no rating
        let q2 = ultima(&b.avancar_avulsa(sid).unwrap());
        let p = b.prompt_estudo_modo(&q2, Some(u), ModoIa::Chat).unwrap();
        assert!(p.contains("NÃO respondi") && p.contains("em escada"));
        assert!(!p.contains("Gabarito") && !p.contains("a certa") && !p.contains("O QUE ACONTECEU"));
        b.marcar_ajuda(sid, &q2).unwrap();
        let fb = b.responder(sid, &q2, Some("C"), Some(2), Some(30_000)).unwrap();
        assert_eq!(fb["contou_no_rating"], false);
        assert_eq!(fb["com_ajuda"], true);
        let r = b.respostas_usuario(u).unwrap().into_iter().find(|r| r.questao == q2).unwrap();
        assert_eq!(r.modo.as_deref(), Some("ajuda"), "entra no modelo como evidência escolhida, não no geral");

        // acertou com certeza: poucas linhas, sem aula, sem lição de casa
        let q3 = ultima(&b.avancar_avulsa(sid).unwrap());
        let fb = b.responder(sid, &q3, Some("C"), Some(2), Some(20_000)).unwrap();
        assert_eq!(fb["contou_no_rating"], true, "a ajuda vale só para a questão marcada");
        let p = b.prompt_estudo_modo(&q3, Some(u), ModoIa::Chat).unwrap();
        assert!(p.contains("Marquei C, a certa, com certeza") && p.contains("até umas 10 linhas"));
        assert!(p.contains("não explique o básico") && !p.contains("comece do básico") && !p.contains("Um passo por vez"), "{p}");
        assert!(!p.contains("pergunte como eu pensei") && !p.contains("Treinar, uma por vez") && !p.contains("demorei"));

        // acertou com dúvida: confirma o raciocínio
        let q4 = ultima(&b.avancar_avulsa(sid).unwrap());
        b.responder(sid, &q4, Some("C"), Some(1), Some(20_000)).unwrap();
        let p = b.prompt_estudo_modo(&q4, Some(u), ModoIa::Chat).unwrap();
        assert!(p.contains("com dúvida") && p.contains("acertei por sorte"));

        // acertou no chute: tratado como erro (não sabia)
        let q5 = ultima(&b.avancar_avulsa(sid).unwrap());
        b.responder(sid, &q5, Some("C"), Some(0), Some(20_000)).unwrap();
        let p = b.prompt_estudo_modo(&q5, Some(u), ModoIa::Chat).unwrap();
        assert!(p.contains("no chute") && p.contains("pergunte como eu pensei"));

        // sem usuário: nada é revelado
        let p = b.prompt_estudo_modo(&q1, None, ModoIa::Chat).unwrap();
        assert!(p.contains("NÃO respondi") && !p.contains("Gabarito"));
    }

    #[test]
    fn sessao_de_aula_so_leva_as_questoes_pedidas() {
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("A", None).unwrap();
        // na ordem da aula; ids que não estão no banco e repetições ficam de fora
        let s = b
            .iniciar_sessao(u, &OpcoesSessao { modo: "aula".into(), ids: Some(vec!["tc-q05".into(), "nao-existe".into(), "tc-q02".into(), "tc-q05".into()]), ..Default::default() })
            .unwrap();
        assert_eq!(s["modo"], "aula");
        assert_eq!(s["ranqueada"], false);
        let ids: Vec<&str> = s["itens"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["tc-q05", "tc-q02"]);
        // lista sem nenhuma questão válida não abre sessão
        assert!(b.iniciar_sessao(u, &OpcoesSessao { modo: "aula".into(), ids: Some(vec!["nao-existe".into()]), ..Default::default() }).is_err());
    }

    #[test]
    fn algoritmo_vale_em_qualquer_filtro() {
        // D-026: treino filtrado, pontos fracos filtrados, caderno e banco seguem a ordem de estudo
        let mut b = banco_com_concurso();
        b.importar_valor(
            &json!({"summa": 1, "tipo": "pacote", "id": "ia", "concurso": "tc", "questoes": (0..6).map(|i| json!({
                "id": format!("tc-ia{i}"), "tipo": "me", "disciplina": "lp", "assunto": "lp-a", "enunciado": format!("IA {i}"),
                "alternativas": {"A": "a", "B": "b", "C": "c", "D": "d", "E": "e"}, "correta": "C", "origem": "ia"})).collect::<Vec<_>>()}),
            "ia",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let mut f = Filtro::default();
        f.origem = Some("oficial".into());
        // pontos fracos só com oficiais
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "fracos".into(), concurso: Some("tc".into()), quantidade: Some(8), filtro: Some(f.clone()), ..Default::default() }).unwrap();
        let ids: Vec<&str> = s["itens"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), 8);
        assert!(ids.iter().all(|i| i.starts_with("tc-q")), "{ids:?}");
        // espalha pelos assuntos (retorno decrescente), não 8 do mesmo
        let a = ids.iter().filter(|i| i[4..].parse::<u32>().unwrap() % 2 == 0).count();
        assert!((2..=6).contains(&a), "{ids:?}");
        // treino filtrado: só IA, sem repetir
        let mut fi = Filtro::default();
        fi.origem = Some("ia".into());
        let t = b.iniciar_sessao(u, &OpcoesSessao { modo: "treino".into(), concurso: Some("tc".into()), quantidade: Some(20), filtro: Some(fi), ..Default::default() }).unwrap();
        let ti: Vec<&str> = t["itens"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
        assert_eq!(ti.len(), 6);
        assert!(ti.iter().all(|i| i.starts_with("tc-ia")));
        // banco em ordem de prioridade, com o número da posição e paginação estável
        let mut fb = f.clone();
        fb.usuario = Some(u);
        fb.concurso = Some("tc".into());
        fb.ordem = Some("prioridade".into());
        fb.limite = Some(5);
        let p1 = b.buscar(&fb).unwrap();
        assert_eq!(p1["total"], 12);
        assert_eq!(p1["itens"][0]["prioridade"], 1);
        fb.offset = Some(5);
        let p2 = b.buscar(&fb).unwrap();
        assert_eq!(p2["itens"][0]["prioridade"], 6);
        let todos: HashSet<String> = p1["itens"].as_array().unwrap().iter().chain(p2["itens"].as_array().unwrap()).map(|v| v["id"].as_str().unwrap().to_string()).collect();
        assert_eq!(todos.len(), 10);
    }

    #[test]
    fn descartar_partida_tira_de_todas_as_contas() {
        // D-027: simulado largado no meio não pode virar "errei tudo"
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let r0 = b.rating(u, "tc", None).unwrap().r;
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some("tc-prova".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        b.responder(sid, "tc-q00", Some("C"), Some(2), Some(60_000)).unwrap();
        b.responder(sid, "tc-q11", Some("C"), Some(2), Some(60_000)).unwrap();
        b.finalizar(sid, None).unwrap(); // 10 em branco omitidas (entre a 1ª e a última tocada)
        let r1 = b.rating(u, "tc", None).unwrap().r;
        assert!(r1 < r0, "as brancas derrubam o rating: {r0} -> {r1}");
        assert_eq!(b.respostas_usuario(u).unwrap().len(), 12);

        b.descartar_sessao(sid).unwrap();
        assert_eq!(b.respostas_usuario(u).unwrap().len(), 0);
        assert!((b.rating(u, "tc", None).unwrap().r - r0).abs() < 1e-9);
        // em branco volta a ser inédita; respondida de verdade continua vista (rating justo)
        let mut f = Filtro::default();
        f.usuario = Some(u);
        f.concurso = Some("tc".into());
        f.estado = Some("nao-resolvidas".into());
        assert_eq!(b.buscar(&f).unwrap()["total"], 10);
        let a = b.iniciar_sessao(u, &OpcoesSessao { modo: "avulsa".into(), concurso: Some("tc".into()), ..Default::default() }).unwrap();
        let q = a["itens"][0]["id"].as_str().unwrap().to_string();
        assert!(q != "tc-q00" && q != "tc-q11");
        let fb = b.responder(a["id"].as_i64().unwrap(), &q, Some("C"), Some(2), Some(30_000)).unwrap();
        assert_eq!(fb["contou_no_rating"], true, "questão em branco de partida descartada é inédita de novo");
        let hist = b.sessoes_recentes(u, 10).unwrap();
        assert!(hist.iter().any(|h| h["id"] == sid && !h["descartada"].is_null()));

        // restaurar devolve tudo; a resposta nova deixa de ser a 1ª (havia branco antes)
        b.restaurar_sessao(sid).unwrap();
        assert_eq!(b.respostas_usuario(u).unwrap().len(), 13);
        let primeira: i64 = b.c.query_row("SELECT primeira FROM respostas WHERE usuario = ?1 AND questao = ?2 AND sessao = ?3", rusqlite::params![u, q, a["id"].as_i64().unwrap()], |r| r.get(0)).unwrap();
        assert_eq!(primeira, 0);

        // recomeçar do zero
        let n = b.descartar_historico(u).unwrap();
        assert_eq!(n["descartadas"], 2);
        assert_eq!(b.respostas_usuario(u).unwrap().len(), 0);
        assert!((b.rating(u, "tc", None).unwrap().r - r0).abs() < 1e-9);
    }

    #[test]
    fn partida_a_serio_aparece_antes_de_descartar_e_volta_em_lote() {
        // D-055: o atleta vê o que está jogando fora, e o trabalho sério descartado tem volta
        use crate::sessao::partida_seria;
        assert!(partida_seria(&[20_000, 30_000, 16_000]));
        assert!(!partida_seria(&[60_000, 60_000]), "2 respostas: pouco para dizer");
        assert!(!partida_seria(&[3_000, 4_000, 90_000]), "mediana de 4 s: clique sem ler");

        let mut b = banco_com_concurso();
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let mut ids = Vec::new();
        for (n, ms) in [(4usize, 40_000i64), (3, 2_000)] {
            let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "treino".into(), concurso: Some("tc".into()), quantidade: Some(n), ..Default::default() }).unwrap();
            let sid = s["id"].as_i64().unwrap();
            for (k, it) in s["itens"].as_array().unwrap().iter().enumerate() {
                let marca = if k == 0 { "B" } else { "C" };
                b.responder(sid, it["id"].as_str().unwrap(), Some(marca), Some(2), Some(ms)).unwrap();
            }
            b.finalizar(sid, None).unwrap();
            ids.push(sid);
        }
        let p = b.peso_das_partidas(&b.ativas_do_usuario(u).unwrap()).unwrap();
        assert_eq!(p["partidas"], 2);
        assert_eq!(p["respondidas"], 7);
        assert_eq!(p["serias"]["ids"], json!([ids[0]]), "só a partida lenta é a sério");
        assert_eq!(p["serias"]["respondidas"], 4);
        assert!((p["serias"]["minutos"].as_f64().unwrap() - 160_000.0 / 60_000.0).abs() < 1e-9);

        b.descartar_historico(u).unwrap();
        assert_eq!(b.respostas_usuario(u).unwrap().len(), 0);
        let d = b.peso_das_partidas(&b.descartadas_do_usuario(u).unwrap()).unwrap();
        assert_eq!(d["serias"]["respondidas"], 4);
        // o painel avisa do trabalho sério fora das contas
        assert_eq!(b.painel(u, "tc").unwrap()["guardado"]["respondidas"], 4);
        let r = b.restaurar_sessoes(d["serias"]["ids"].as_array().unwrap().iter().filter_map(|x| x.as_i64()).collect::<Vec<_>>().as_slice()).unwrap();
        assert_eq!(r["restauradas"], 1);
        let resps = b.respostas_usuario(u).unwrap();
        assert_eq!(resps.len(), 4);
        assert!(resps.iter().all(|r| r.primeira), "voltam como 1ª resposta: medem de novo");
        assert!(b.painel(u, "tc").unwrap()["guardado"].is_null(), "nada sério fora das contas");
    }

    #[test]
    fn devolver_excluir_e_apagar_usuario() {
        // D-034: "já vista" só com o gabarito à mostra, e o atleta tem volta
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let r0 = b.rating(u, "tc", None).unwrap().r;
        let ineditas = |b: &Banco| {
            let mut f = Filtro::default();
            f.usuario = Some(u);
            f.concurso = Some("tc".into());
            f.estado = Some("nao-resolvidas".into());
            b.buscar(&f).unwrap()["total"].as_i64().unwrap()
        };
        assert_eq!(ineditas(&b), 12);

        // (1) simulado descartado antes de entregar: o gabarito nunca apareceu, nada queima
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some("tc-prova".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        b.responder(sid, "tc-q00", Some("A"), None, Some(5_000)).unwrap();
        b.responder(sid, "tc-q01", Some("C"), None, Some(5_000)).unwrap();
        b.descartar_sessao(sid).unwrap();
        assert_eq!(ineditas(&b), 12);
        assert!(b.sessao(sid).unwrap()["itens"][0]["correta"].is_null(), "simulado não entregue não mostra gabarito");

        // (2) ranqueada: respondeu, viu o gabarito, devolveu ("não li")
        let a = b.iniciar_sessao(u, &OpcoesSessao { modo: "avulsa".into(), concurso: Some("tc".into()), ..Default::default() }).unwrap();
        let aid = a["id"].as_i64().unwrap();
        let q = a["itens"][0]["id"].as_str().unwrap().to_string();
        let fb = b.responder(aid, &q, Some("C"), Some(2), Some(30_000)).unwrap();
        assert_eq!(fb["contou_no_rating"], true);
        let rid = fb["resposta"].as_i64().unwrap();
        assert!(b.devolver(&[rid], false).is_err(), "partida aberta: encerre antes de devolver");
        b.finalizar(aid, None).unwrap();
        let r1 = b.rating(u, "tc", None).unwrap().r;
        assert!(r1 > r0);
        assert_eq!(ineditas(&b), 11);
        assert_eq!(b.devolver(&[rid], false).unwrap()["alteradas"], 1);
        assert_eq!(ineditas(&b), 12, "devolvida volta a ser inédita");
        assert_eq!(b.respostas_usuario(u).unwrap().len(), 0, "e sai de todas as contas");
        assert!((b.rating(u, "tc", None).unwrap().r - r0).abs() < 1e-9);
        let v = b.sessao(aid).unwrap();
        assert!(v["itens"][0]["correta"].is_null() && v["itens"][0]["resposta"]["y"].is_null(), "devolvida esconde o gabarito");
        assert!(!v["itens"][0]["resposta"]["devolvida"].is_null());
        assert_eq!(b.sessoes_recentes(u, 10).unwrap().iter().find(|h| h["id"] == aid).unwrap()["devolvidas"], 1);
        // desfazer traz tudo de volta
        b.devolver(&[rid], true).unwrap();
        assert_eq!(ineditas(&b), 11);
        assert!((b.rating(u, "tc", None).unwrap().r - r1).abs() < 1e-9);

        // (3) excluir para sempre uma partida descartada: some tudo, fica só a marca "já vista"
        assert!(b.excluir_sessao(aid, false).is_err(), "só partida descartada");
        b.descartar_sessao(aid).unwrap();
        assert_eq!(ineditas(&b), 11, "respondeu vendo o gabarito: continua vista");
        assert_eq!(b.vistas_das_partidas(&[aid]).unwrap(), 1);
        let x = b.excluir_sessao(aid, false).unwrap();
        assert_eq!(x["ficaram_vistas"], 1);
        assert!(b.sessao(aid).is_err());
        let n: i64 = b.c.query_row("SELECT COUNT(*) FROM respostas WHERE sessao = ?1", [aid], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
        assert_eq!(ineditas(&b), 11, "a marca guardada mantém o rating justo");
        // responder de novo a questão marcada não conta como 1ª
        let s2 = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some("tc-prova".into()), ..Default::default() }).unwrap();
        let sid2 = s2["id"].as_i64().unwrap();
        b.responder(sid2, &q, Some("C"), None, Some(40_000)).unwrap();
        b.finalizar(sid2, None).unwrap();
        let primeira: i64 = b.c.query_row("SELECT primeira FROM respostas WHERE sessao = ?1 AND questao = ?2", rusqlite::params![sid2, q], |r| r.get(0)).unwrap();
        assert_eq!(primeira, 0);
        // excluir dizendo "não li nenhuma": não guarda marca nova
        b.descartar_sessao(sid2).unwrap();
        let x = b.excluir_sessao(sid2, true).unwrap();
        assert_eq!(x["ficaram_vistas"], 0);
        assert_eq!(ineditas(&b), 11);
        // excluir todas as descartadas (sobrou o simulado do passo 1)
        assert_eq!(b.excluir_descartadas(u, false).unwrap()["excluidas"], 1);
        assert!(b.sessoes_recentes(u, 10).unwrap().is_empty());
        // refazer as marcas de todos (migração) não muda nada
        b.refazer_marcas_de_todos().unwrap();
        assert_eq!(ineditas(&b), 11);

        // (4) apagar usuário: tudo dele some, o outro fica intacto
        let o = b.criar_usuario("B", None).unwrap();
        b.definir_concurso_ativo(o, "tc").unwrap();
        let ao = b.iniciar_sessao(o, &OpcoesSessao { modo: "avulsa".into(), concurso: Some("tc".into()), ..Default::default() }).unwrap();
        b.responder(ao["id"].as_i64().unwrap(), ao["itens"][0]["id"].as_str().unwrap(), Some("C"), Some(2), Some(30_000)).unwrap();
        b.criar_caderno(u, "meu", &[q.clone()], None).unwrap();
        b.reportar(u, &q, "gabarito", None, false).unwrap();
        let r = b.apagar_usuario(u).unwrap();
        assert_eq!(r["nome"], "A");
        assert!(b.usuario(u).is_err());
        for t in ["respostas", "sessoes", "historico_rating", "cadernos", "vistas_guardadas"] {
            let n: i64 = b.c.query_row(&format!("SELECT COUNT(*) FROM {t} WHERE usuario = ?1"), [u], |r| r.get(0)).unwrap();
            assert_eq!(n, 0, "{t}");
        }
        let n: i64 = b.c.query_row("SELECT COUNT(*) FROM reportes WHERE usuario = 0", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1, "o reporte fica, sem dono (fala da questão, não do usuário)");
        assert_eq!(b.respostas_usuario(o).unwrap().len(), 1);
    }

    #[test]
    fn leitura_minima_pelo_tamanho_da_questao() {
        use crate::banco::leitura_minima_ms;
        assert_eq!(leitura_minima_ms("Certo?", None), 1500, "piso");
        let longo = "palavra ".repeat(300);
        assert_eq!(leitura_minima_ms(&longo, None), 8000, "teto");
        // 45 palavras no enunciado + 5 alternativas de 3 = 60 palavras = 4 s
        let alts = json!({"A": "um dois três", "B": "um dois três", "C": "um dois três", "D": "um dois três", "E": "um dois três"});
        assert_eq!(leitura_minima_ms(&"x ".repeat(45), Some(&alts)), 4000);
    }

    #[test]
    fn armadilhas_dos_distratores() {
        let mut b = banco_com_concurso();
        let pacote = |dist: serde_json::Value| {
            json!({"summa": 1, "tipo": "pacote", "id": "arm", "concurso": "tc", "questoes": [{
                "id": "tc-arm1", "tipo": "me", "disciplina": "lp", "assunto": "lp-a", "enunciado": "Crase?",
                "alternativas": {"A": "a", "B": "b", "C": "c", "D": "d", "E": "e"}, "correta": "C", "origem": "ia",
                "distratores": dist}]})
        };
        // distrator na alternativa correta é recusado
        let r = b.importar_valor(&pacote(json!({"C": "x"})), "arm", &Default::default(), &Default::default()).unwrap();
        assert_eq!(r.questoes_novas, 0, "{:?}", r.erros);
        b.importar_valor(&pacote(json!({"A": "crase antes de masculino", "B": {"rotulo": "regência de ir a", "explica": "..."}})), "arm", &Default::default(), &Default::default()).unwrap();
        // antes de responder, o equívoco não aparece (revelaria o gabarito)
        let q = b.questao_tela("tc-arm1", false).unwrap();
        assert!(q["extra"].get("distratores").is_none());
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let mut f = Filtro::default();
        f.origem = Some("ia".into());
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "treino".into(), concurso: Some("tc".into()), quantidade: Some(5), filtro: Some(f), ..Default::default() }).unwrap();
        let fb = b.responder(s["id"].as_i64().unwrap(), "tc-arm1", Some("B"), Some(2), Some(30_000)).unwrap();
        assert_eq!(fb["armadilha"], "regência de ir a");
        let painel = b.painel(u, "tc").unwrap();
        assert_eq!(painel["armadilhas"][0]["armadilha"], "regência de ir a");
        assert_eq!(painel["armadilhas"][0]["com_certeza"], 1);
        assert_eq!(painel["plano"]["diagnostico"], true, "com 1 resposta medida o plano começa pelo diagnóstico");
        assert_eq!(painel["plano"]["tarefas"][0]["tipo"], "diagnostico");
    }

    #[test]
    fn regras_do_edital_que_dependem_do_atleta() {
        // D-032: redação que elimina entra na chance e no plano; certo/errado ganha a regra
        let mut b = banco_com_concurso();
        b.importar_valor(
            &json!({"id": "red", "nome": "Com redação", "pontuacao": {"certa": 1, "errada": 0, "branco": 0},
                "classificacao": {"corte": 0.5, "corte_sd": 0.02}, "redacao": {"pontos": 100, "minimo": 70},
                "disciplinas": [{"id": "lp", "nome": "Português", "questoes": 4, "assuntos": [{"id": "lp-a", "nome": "Crase", "questoes": 4}]}]}),
            "spec", &Default::default(), &Default::default(),
        )
        .unwrap();
        let u = b.criar_usuario("A", None).unwrap();
        let p = b.painel(u, "red").unwrap();
        let r = &p["previsao_hoje"]["redacao"];
        assert_eq!(r["medida"], false);
        assert!(p["plano"]["tarefas"].as_array().unwrap().iter().any(|t| t["tipo"] == "redacao"), "sem redação medida, o plano pede uma");
        assert!(p["valor_estudo"].as_array().unwrap().iter().any(|v| v["a"] == "@redacao"));
        assert_eq!(p["previsao_hoje"]["meta"]["redacao_minimo"], 70.0);
        // a IA corrige uma redação escrita no papel (bloco com "tipo": "redacao")
        b.importar_correcao(&json!({"usuario": u, "questao": "redacao-livre-2", "nota": 86, "max": 100, "tipo": "redacao"})).unwrap();
        let p2 = b.painel(u, "red").unwrap();
        assert_eq!(p2["previsao_hoje"]["redacao"]["medida"], true);
        assert!(p2["previsao_hoje"]["redacao"]["p_ok"].as_f64().unwrap() > r["p_ok"].as_f64().unwrap());
        assert!(!p2["plano"]["tarefas"].as_array().unwrap().iter().any(|t| t["tipo"] == "redacao"));
        // concurso sem desconto não tem estratégia de branco; com desconto, tem
        assert!(p2["estrategia_ce"].is_null());
        b.importar_valor(
            &json!({"id": "ce", "nome": "Cebraspe", "formato": {"tipo": "ce", "alternativas": 2}, "pontuacao": {"certa": 1, "errada": -1, "branco": 0},
                "disciplinas": [{"id": "lp", "questoes": 10, "assuntos": [{"id": "lp-a", "questoes": 10}]}]}),
            "spec", &Default::default(), &Default::default(),
        )
        .unwrap();
        let p3 = b.painel(u, "ce").unwrap();
        assert_eq!(p3["estrategia_ce"]["equilibrio"], 0.5);
        assert_eq!(p3["estrategia_ce"]["medida"], false);
    }

    #[test]
    fn nao_alcancadas_nao_medem_nada() {
        // D-028: questão que a pessoa nem chegou a ver (tempo acabou, parou) não é "não sabia"
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let r0 = b.rating(u, "tc", None).unwrap().r;
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some("tc-prova".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        b.responder(sid, "tc-q00", Some("C"), Some(2), Some(60_000)).unwrap();
        b.responder(sid, "tc-q01", Some("C"), Some(2), Some(60_000)).unwrap();
        let fim = b.finalizar(sid, None).unwrap();
        // a nota é a da prova real: as 10 contam como em branco
        assert_eq!(fim["nota"]["pontos"], 2.0);
        assert_eq!(fim["nota"]["por_disc"]["lp"]["brancos"], 10);
        // mas o modelo só vê o que foi feito: 2 certas sobem o rating
        assert_eq!(b.respostas_usuario(u).unwrap().len(), 2);
        assert!(b.rating(u, "tc", None).unwrap().r > r0);
        // e as 10 voltam a ser inéditas
        let mut f = Filtro::default();
        f.usuario = Some(u);
        f.concurso = Some("tc".into());
        f.estado = Some("nao-resolvidas".into());
        assert_eq!(b.buscar(&f).unwrap()["total"], 10);

        // "deixar em branco" de propósito no meio da prova estende o que foi alcançado
        let s2 = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some("tc-prova".into()), ..Default::default() }).unwrap();
        let sid2 = s2["id"].as_i64().unwrap();
        b.responder(sid2, "tc-q02", Some("A"), Some(1), Some(40_000)).unwrap();
        b.responder(sid2, "tc-q05", None, None, Some(20_000)).unwrap();
        b.finalizar(sid2, None).unwrap();
        let da_partida: Vec<_> = b.respostas_usuario(u).unwrap().into_iter().filter(|r| r.sessao == Some(sid2)).collect();
        // q00..q05 alcançadas (q00, q01 já vistas, mas entram como repetidas), q06..q11 não
        let qs: HashSet<&str> = da_partida.iter().map(|r| r.questao.as_str()).collect();
        for q in ["tc-q00", "tc-q01", "tc-q02", "tc-q03", "tc-q04", "tc-q05"] {
            assert!(qs.contains(q), "{q} foi alcançada: {qs:?}");
        }
        assert!(!qs.contains("tc-q06") && !qs.contains("tc-q11"));
        // depois da migração, refazer as marcas de todos não muda nada que já estava certo
        let antes = b.rating(u, "tc", None).unwrap().r;
        b.refazer_marcas_de_todos().unwrap();
        assert!((b.rating(u, "tc", None).unwrap().r - antes).abs() < 1e-9);
    }

    #[test]
    fn correcao_colada_atualiza_resposta() {
        let mut b = banco_com_concurso();
        b.importar_valor(
            &json!({"summa": 1, "tipo": "pacote", "id": "disc", "concurso": "tc", "questoes": [
                {"id": "tc-d1", "tipo": "disc", "disciplina": "lp", "assunto": "lp-a", "enunciado": "Disserte.", "max": 10, "rubrica": "Conteúdo 6; Forma 4"}]}),
            "d",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        let u = b.criar_usuario("A", None).unwrap();
        let mut f = Filtro::default();
        f.tipo = Some("disc".into());
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "treino".into(), concurso: Some("tc".into()), filtro: Some(f), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        let fb = b.responder(sid, "tc-d1", Some("Minha resposta."), None, None).unwrap();
        let rid = fb["resposta"].as_i64().unwrap();
        let prompt = b.prompt_correcao(rid).unwrap();
        assert!(prompt.contains("<<<SUMMA") && prompt.contains("Conteúdo 6"));
        let colado = format!("Correção...\n<<<SUMMA\n{{\"summa_correcao\":1,\"resposta\":{rid},\"nota\":7,\"max\":10}}\nSUMMA>>>");
        let v = prompts::extrair_bloco(&colado).unwrap();
        b.importar_valor(&v, "c", &Default::default(), &Default::default()).unwrap();
        let y: f64 = b.c.query_row("SELECT y FROM respostas WHERE id = ?1", [rid], |r| r.get(0)).unwrap();
        assert!((y - 0.7).abs() < 1e-9);
    }

    #[test]
    fn reporte_suspende_e_reimportar_volta() {
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("A", None).unwrap();
        b.reportar(u, "tc-q00", "gabarito", Some("a certa é B"), true).unwrap();
        assert!(b.itens().unwrap()["tc-q00"].anulada, "suspensa sai do modelo");
        assert_eq!(b.listar_reportes(true).unwrap().len(), 1);
        b.importar_valor(
            &json!({"summa": 1, "id": "fix", "concurso": "tc", "questoes": [{"id": "tc-q00", "disciplina": "lp", "assunto": "lp-a",
                "enunciado": "Questão 0 corrigida", "alternativas": {"A": "a", "B": "b"}, "correta": "B", "comentario": "corrigida"}]}),
            "fix",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        assert!(!b.itens().unwrap()["tc-q00"].anulada, "reimportada volta ao jogo");
        assert_eq!(b.listar_reportes(true).unwrap().len(), 0, "reporte resolvido");
    }

    #[test]
    fn biblioteca_de_aulas_filtros_e_vinculos() {
        let dir = std::env::temp_dir().join(format!("summa-teste-aulas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("aulas")).unwrap();
        let mut b = banco_com_concurso();
        b.pasta = dir.clone();
        b.importar_valor(
            &json!([{"summa": 1, "tipo": "taxonomia", "nos": [{"id": "lp", "pai": null, "nome": "Português", "nivel": 0},
                {"id": "lp.crase", "pai": "lp", "nome": "Crase", "nivel": 1}]},
                {"summa": 1, "id": "tx", "concurso": "tc", "questoes": [{"id": "tc-tx1", "disciplina": "lp", "assunto": "lp-a", "taxon": "lp.crase",
                "enunciado": "Crase?", "alternativas": {"A": "a", "B": "b"}, "correta": "A", "comentario": "porque A"}]}]),
            "tx",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        let u = b.criar_usuario("A", None).unwrap();
        // aula com vínculo só pelo id da questão: concurso, assunto e taxon vêm do banco
        std::fs::write(
            dir.join("aulas/2026-11-29-crase.html"),
            r#"<html><head><title>T</title><script type="application/json" id="summa-aula">
            {"versao":1,"questoes":["tc-tx1"],"titulo":"Crase sem medo","estado":"em-andamento","continuacao":"falta a parte de pronomes"}</script></head></html>"#,
        )
        .unwrap();
        // aula antiga, sem metadados
        std::fs::write(dir.join("aulas/antiga.html"), "<html><head><title>Aula antiga</title></head></html>").unwrap();
        // bloco quebrado: aparece com o erro
        std::fs::write(dir.join("aulas/quebrada.htm"), r#"<script type="application/json" id="summa-aula">{"questoes": [</script>"#).unwrap();
        std::fs::write(dir.join("aulas/nota.txt"), "não é aula").unwrap();

        let todas = b.aulas(&FiltroAulas::default()).unwrap();
        assert_eq!(todas.len(), 3);
        let crase = todas.iter().find(|a| a["arquivo"] == "2026-11-29-crase.html").unwrap();
        assert_eq!(crase["titulo"], "Crase sem medo");
        assert_eq!(crase["concursos"][0]["id"], "tc");
        assert_eq!(crase["taxons"][0]["id"], "lp.crase");
        assert_eq!(crase["questoes"][0]["assunto_nome"], "Crase");
        let antiga = todas.iter().find(|a| a["arquivo"] == "antiga.html").unwrap();
        assert_eq!(antiga["vinculada"], false);
        assert_eq!(antiga["titulo"], "Aula antiga");
        assert!(todas.iter().find(|a| a["arquivo"] == "quebrada.htm").unwrap()["erro"].as_str().unwrap().contains("inválido"));

        let f = |g: FiltroAulas| b.aulas(&g).unwrap().iter().map(|a| a["arquivo"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let crase_so = vec!["2026-11-29-crase.html".to_string()];
        assert_eq!(f(FiltroAulas { concurso: Some("tc".into()), ..Default::default() }), crase_so);
        assert_eq!(f(FiltroAulas { taxon: Some("lp".into()), ..Default::default() }), crase_so, "nó pai acha o filho");
        assert!(f(FiltroAulas { taxon: Some("lp.cr".into()), ..Default::default() }).is_empty(), "prefixo sem ponto não conta");
        assert_eq!(f(FiltroAulas { assunto: Some("lp-a".into()), ..Default::default() }), crase_so);
        assert_eq!(f(FiltroAulas { texto: Some("PRONOMES".into()), ..Default::default() }), crase_so);
        assert_eq!(f(FiltroAulas { estado: Some("em-andamento".into()), ..Default::default() }), crase_so);
        assert_eq!(f(FiltroAulas { estado: Some("sem-vinculo".into()), ..Default::default() }).len(), 2);
        assert!(f(FiltroAulas { concurso: Some("outro".into()), ..Default::default() }).is_empty());

        // questão ainda não respondida: a aula avisa (ela contém o gabarito)
        let da_q = b.aulas_da_questao("tc-tx1", Some(u)).unwrap();
        assert_eq!(da_q.len(), 1);
        assert_eq!(da_q[0]["nao_respondidas"][0], "tc-tx1");
        assert!(b.aulas_da_questao("tc-q00", Some(u)).unwrap().is_empty());

        // a IA é avisada de que já existe aula, e o gabarito continua escondido
        let p = b.prompt_estudo("tc-tx1", Some(u)).unwrap();
        assert!(p.contains("JÁ TEM AULA") && p.contains("aulas/2026-11-29-crase.html") && p.contains("falta a parte de pronomes"));
        assert!(!p.contains("Gabarito: A"));
        let p0 = b.prompt_estudo("tc-q00", Some(u)).unwrap();
        assert!(p0.contains("NÃO respondi") && !p0.contains("summa-aula"), "antes de responder: dicas, nunca aula com gabarito");
        let pc = b.prompt_continuar_aula("2026-11-29-crase.html", Some(u)).unwrap();
        assert!(pc.contains("aulas/2026-11-29-crase.html") && pc.contains("NÃO respondi tc-tx1"));
        assert!(b.prompt_continuar_aula("../summa.db", None).is_err(), "só aulas do índice");

        // aula alterada é relida; aula apagada sai do índice
        std::fs::write(
            dir.join("aulas/2026-11-29-crase.html"),
            r#"<script type="application/json" id="summa-aula">{"questoes":["tc-tx1"],"estado":"concluida","titulo":"Crase completa"}</script>"#,
        )
        .unwrap();
        std::fs::remove_file(dir.join("aulas/antiga.html")).unwrap();
        let depois = b.aulas(&FiltroAulas::default()).unwrap();
        assert_eq!(depois.len(), 2);
        assert_eq!(b.aula("2026-11-29-crase.html", None).unwrap()["estado"], "concluida");
        let n: i64 = b.c.query_row("SELECT COUNT(*) FROM aulas", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn valida_questao_ruim() {
        let mut b = Banco::em_memoria().unwrap();
        let r = b
            .importar_valor(
                &json!({"summa": 1, "id": "p", "questoes": [{"id": "x1", "enunciado": "E?", "alternativas": {"A": "1", "B": "2"}, "correta": "Z"}]}),
                "p",
                &Default::default(),
                &Default::default(),
            )
            .unwrap();
        assert_eq!(r.questoes_novas, 0);
        assert_eq!(r.erros.len(), 1);
    }

    #[test]
    fn pacote_do_orbita_com_taxonomia_e_imagens() {
        let dir = std::env::temp_dir().join(format!("summa-teste-midias-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = Banco::em_memoria().unwrap();
        b.pasta = dir.clone();
        let png = api::base64(&[137, 80, 78, 71, 13, 10, 26, 10]);
        let r = b
            .importar_valor(
                &json!([
                    {"summa": 1, "tipo": "taxonomia", "nos": [{"id": "lp", "pai": null, "nome": "Português", "nivel": 0}, {"id": "lp.crase", "pai": "lp", "nome": "Crase", "nivel": 1}]},
                    {"summa": 1, "tipo": "midias", "arquivos": {
                        "midia/orbita/x/a.png": png,
                        "midia/../fora.png": png,
                        "C:/fora.png": png,
                        "midia/orbita/x/script.exe": png
                    }},
                    {"summa": 1, "tipo": "pacote", "id": "p", "questoes": [{"id": "q1", "enunciado": "[[img:midia/orbita/x/a.png]]\nE?", "alternativas": {"A": "1", "B": "2"}, "correta": "A", "taxon": "lp.crase", "origem": "oficial"}]}
                ]),
                "lista",
                &Default::default(),
                &Default::default(),
            )
            .unwrap();
        assert_eq!(r.taxon, 2);
        assert_eq!(r.midias, 1, "só a imagem dentro de midia/ entra");
        assert_eq!(r.erros.len(), 3, "caminhos perigosos recusados");
        assert_eq!(r.questoes_novas, 1);
        assert_eq!(std::fs::read(dir.join("midia/orbita/x/a.png")).unwrap()[..4], [137, 80, 78, 71]);
        assert!(!dir.join("fora.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Dois concursos da mesma banca (escrita de jeitos diferentes) com questões nos mesmos nós
    /// da taxonomia, mais um de outra banca. Para o pool (D-043) e a revisão com irmã (D-044).
    fn banco_mesma_banca() -> Banco {
        let mut b = Banco::em_memoria().unwrap();
        for (id, banca) in [("ta", "Cesgranrio"), ("tb", "Fundação CESGRANRIO"), ("tc", "Cebraspe")] {
            b.importar_valor(
                &json!({"id": id, "nome": id, "banca": banca, "duracao_min": 240,
                    "disciplinas": [{"id": if id == "ta" { "lp" } else { "port" }, "nome": "Português", "questoes": 60,
                        "assuntos": if id == "ta" {
                            json!([{"id": "lp-crase", "nome": "Crase", "questoes": 30}, {"id": "lp-reg", "nome": "Regência", "questoes": 30}])
                        } else {
                            let p = &id[1..2];
                            json!([{"id": format!("{p}-crase"), "nome": "Crase", "questoes": 30}, {"id": format!("{p}-pont"), "nome": "Pontuação", "questoes": 30}])
                        }}]}),
                "spec",
                &Default::default(),
                &Default::default(),
            )
            .unwrap();
        }
        let q = |id: &str, conc: &str, assunto: &str, taxon: &str, origem: &str, banca: &str, tipo: &str| {
            let mut v = json!({"id": id, "concurso": conc, "disciplina": if conc == "ta" { "lp" } else { "port" }, "assunto": assunto, "taxon": taxon, "tipo": tipo,
                "enunciado": format!("Questão {id}"), "correta": "C", "origem": origem, "banca": banca, "comentario": "porque C"});
            if tipo == "me" {
                v["alternativas"] = json!({"A": "a", "B": "b", "C": "c", "D": "d", "E": "e"});
            }
            v
        };
        let mut qs = Vec::new();
        for i in 0..4 {
            qs.push(q(&format!("ta-c{i}"), "ta", "lp-crase", "lp.sintaxe.crase", "oficial", "Cesgranrio", "me"));
            qs.push(q(&format!("ta-r{i}"), "ta", "lp-reg", "lp.sintaxe.regencia", "oficial", "Cesgranrio", "me"));
        }
        // de fora: mesma banca (oficial e de professor), outra banca, outro formato, nó fora do edital
        qs.push(q("tb-c1", "tb", "b-crase", "lp.sintaxe.crase", "oficial", "CESGRANRIO", "me"));
        qs.push(q("tb-c2", "tb", "b-crase", "lp.sintaxe.crase", "professor", "Estratégia Concursos", "me"));
        qs.push(q("tb-fcc", "tb", "b-crase", "lp.sintaxe.crase", "oficial", "FCC", "me"));
        qs.push(q("tb-ce", "tb", "b-crase", "lp.sintaxe.crase", "oficial", "Cesgranrio", "ce"));
        qs.push(q("tb-pont", "tb", "b-pont", "lp.sintaxe.pontuacao", "oficial", "Cesgranrio", "me"));
        qs.push(q("tc-c1", "tc", "c-crase", "lp.sintaxe.crase", "oficial", "Cebraspe", "me"));
        let r = b.importar_valor(&json!({"summa": 1, "tipo": "pacote", "id": "mb", "questoes": qs}), "mb", &Default::default(), &Default::default()).unwrap();
        assert_eq!(r.questoes_novas, 14, "{:?}", r.erros);
        b
    }

    #[test]
    fn pool_por_no_junta_a_mesma_banca() {
        // D-043: questão de outro concurso da MESMA banca, do mesmo formato e de um nó do edital
        // serve ao concurso; outra banca, outro formato e nó fora do edital, não.
        assert_eq!(banco::normalizar_banca("Fundação CESGRANRIO"), "cesgranrio");
        assert_eq!(banco::normalizar_banca("Cesgranrio (estilo)"), "cesgranrio");
        assert_eq!(banco::normalizar_banca("Cespe/UnB"), "cebraspe");
        let mut b = banco_mesma_banca();
        let pool = b.pool("ta").unwrap();
        let mut de_fora: Vec<&str> = pool.mapa.iter().filter(|(_, (_, p))| !p).map(|(k, _)| k.as_str()).collect();
        de_fora.sort();
        assert_eq!(de_fora, vec!["tb-c1", "tb-c2"], "só a oficial da mesma banca e a de professor escrita para ela");
        assert_eq!(pool.assunto("tb-c1"), Some("lp-crase"), "o nó leva ao assunto do edital");
        assert_eq!(pool.mapa.len(), 10);
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "ta").unwrap();
        let p = b.painel(u, "ta").unwrap();
        assert_eq!(p["numeros"]["disponiveis_ineditas"], 10);
        assert_eq!(p["numeros"]["disponiveis_mesma_banca"], 2);
        // a ranqueada chega às questões da mesma banca quando as do concurso acabam
        let todas_ta: HashSet<String> = (0..4).flat_map(|i| [format!("ta-c{i}"), format!("ta-r{i}")]).collect();
        let pega = b.proxima_avulsa(u, "ta", &todas_ta).unwrap().unwrap();
        assert!(pega == "tb-c1" || pega == "tb-c2", "{pega}");
        // e contam no rating como as do concurso
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "avulsa".into(), concurso: Some("ta".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        b.c.execute("UPDATE sessao_itens SET questao = 'tb-c1' WHERE sessao = ?1", [sid]).unwrap();
        let fb = b.responder(sid, "tb-c1", Some("C"), Some(2), Some(40_000)).unwrap();
        assert_eq!(fb["contou_no_rating"], true);
        // na tela, ela aparece na disciplina e no assunto deste edital, dizendo de onde veio
        let tela = b.sessao(sid).unwrap();
        assert_eq!(tela["itens"][0]["disciplina"], "lp");
        assert_eq!(tela["itens"][0]["assunto"], "lp-crase");
        assert_eq!(tela["itens"][0]["de_outro_concurso"], "tb");
        // e no simulado sob medida conta na disciplina deste edital
        let sm = b.iniciar_sessao(u, &OpcoesSessao { modo: "sob-medida".into(), concurso: Some("ta".into()), quantidade: Some(3), ..Default::default() }).unwrap();
        let smid = sm["id"].as_i64().unwrap();
        b.c.execute("UPDATE sessao_itens SET questao = 'tb-c2' WHERE sessao = ?1 AND ordem = 1", [smid]).unwrap();
        b.responder(smid, "tb-c2", Some("C"), None, Some(60_000)).unwrap();
        let fim = b.finalizar(smid, None).unwrap();
        assert!(fim["nota"]["por_disc"].get("lp").is_some() && fim["nota"]["por_disc"].get("port").is_none(), "{}", fim["nota"]);
        // o atleta pode desligar: só as do concurso
        api::despachar(&mut api::Estado { banco: Some(b) }, "definir_pool_banca", &json!({"usuario": u, "ligado": false})).map(|_| ()).unwrap_or(());
    }

    #[test]
    fn reserva_de_outra_banca_no_mesmo_assunto() {
        // D-057: outra banca ou outro formato no mesmo nó do edital fica de reserva: não entra
        // na ranqueada, mas o Fluxo a usa quando as do concurso e da banca acabam no assunto
        let mut b = banco_mesma_banca();
        let pool = b.pool("ta").unwrap();
        let mut reserva: Vec<&str> = pool.reserva.keys().map(|k| k.as_str()).collect();
        reserva.sort();
        assert_eq!(reserva, vec!["tb-ce", "tb-fcc", "tc-c1"], "outra banca, outro formato; o nó fora do edital não");
        assert_eq!(pool.reserva("tc-c1", true), Some("lp-crase"));
        assert_eq!(pool.reserva("tc-c1", false), None, "pool desligado: só o concurso");
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "ta").unwrap();
        let p = b.painel(u, "ta").unwrap();
        assert_eq!(p["numeros"]["disponiveis_ineditas"], 10, "a reserva não entra no total");
        assert_eq!(p["numeros"]["disponiveis_reserva"], 3);
        // a ranqueada não chega à reserva
        let do_pool: HashSet<String> = pool.mapa.keys().cloned().collect();
        assert_eq!(b.proxima_avulsa(u, "ta", &do_pool).unwrap(), None);
        // o Fluxo, sim, com o porquê
        let cc = b.concurso("ta").unwrap();
        let na_sessao: Vec<String> = do_pool.iter().cloned().collect();
        let e = b.escolher_fluxo(u, &cc, &std::collections::HashMap::new(), &na_sessao, &HashSet::new(), 10).unwrap();
        assert!(["tb-ce", "tb-fcc", "tc-c1"].contains(&e.id.as_str()), "{}", e.id);
        assert!(e.porque.contains("outra banca"), "{}", e.porque);
        // na tela, ela aparece no assunto deste edital, marcada como de outra banca
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "fluxo".into(), concurso: Some("ta".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        b.c.execute("UPDATE sessao_itens SET questao = 'tc-c1' WHERE sessao = ?1", [sid]).unwrap();
        let tela = b.sessao(sid).unwrap();
        assert_eq!(tela["itens"][0]["assunto"], "lp-crase");
        assert_eq!(tela["itens"][0]["de_outra_banca"], true);
    }

    #[test]
    fn comparar_concursos_com_a_mesma_medida() {
        // D-056: todos os concursos com a medida do atleta; o que cai nos mesmos nós aparece
        let b = banco_mesma_banca();
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "ta").unwrap();
        let c = b.comparar_concursos(u).unwrap();
        assert_eq!(c["ativo"], "ta");
        assert_eq!(c["medidas"], 0);
        let por: std::collections::HashMap<String, serde_json::Value> = c["concursos"].as_array().unwrap().iter().map(|x| (x["id"].as_str().unwrap().to_string(), x.clone())).collect();
        assert_eq!(por.len(), 3);
        assert_eq!(por["ta"]["ativo"], true);
        assert!(por["ta"]["sobreposicao"].is_null(), "o ativo não se compara consigo");
        assert!(por["ta"]["previsao"].is_null(), "sem medida não há chance (D-030)");
        let s_tb = por["tb"]["sobreposicao"].as_f64().unwrap();
        assert!((s_tb - 0.5).abs() < 0.05, "crase em comum, metade da prova: {s_tb}");
        // D-058: cada um diz para quais outros o mesmo estudo serve, o mais parecido primeiro
        let par = por["ta"]["parecidos"].as_array().unwrap();
        assert_eq!(par.len(), 2);
        assert!(par[0]["sobreposicao"].as_f64() >= par[1]["sobreposicao"].as_f64());
        assert!(par.iter().any(|x| x["id"] == "tb" && (x["sobreposicao"].as_f64().unwrap() - s_tb).abs() < 1e-9), "simétrica");
        // a sobreposição é de conteúdo, não de banca: a crase do Cebraspe é o mesmo nó
        assert!((por["tc"]["sobreposicao"].as_f64().unwrap() - 0.5).abs() < 0.05);
        assert_eq!(por["ta"]["ineditas"], b.painel(u, "ta").unwrap()["numeros"]["disponiveis_ineditas"]);
        let d = por["tb"]["dominio"].as_f64().unwrap();
        assert!(d > 0.2 && d < 0.9, "{d}");
    }

    #[test]
    fn chance_de_cada_concurso_conta_so_as_respostas_dele() {
        // D-062: 30 respostas de Português e Informática para o concurso "xa" medem o "xa"
        // inteiro; no "xb" só o Português conta, e a Seguridade (80% da prova) segue sem medida
        let mut b = Banco::em_memoria().unwrap();
        for (id, discs) in [
            ("xa", json!([{"id": "port", "nome": "Português", "questoes": 20, "assuntos": [{"id": "crase", "nome": "Crase", "questoes": 20}]},
                          {"id": "info", "nome": "Informática", "questoes": 20, "assuntos": [{"id": "redes", "nome": "Redes", "questoes": 20}]}])),
            ("xb", json!([{"id": "port", "nome": "Português", "questoes": 10, "assuntos": [{"id": "crase", "nome": "Crase", "questoes": 10}]},
                          {"id": "seg", "nome": "Seguridade Social", "questoes": 40, "assuntos": [{"id": "benef", "nome": "Benefícios", "questoes": 40}]}])),
        ] {
            b.importar_valor(&json!({"id": id, "nome": id, "banca": "X", "duracao_min": 240, "disciplinas": discs}), "spec", &Default::default(), &Default::default()).unwrap();
        }
        let q = |id: String, conc: &str, disc: &str, assunto: &str, taxon: &str| {
            json!({"id": id, "concurso": conc, "disciplina": disc, "assunto": assunto, "taxon": taxon, "tipo": "me", "enunciado": "Q",
                   "alternativas": {"A": "a", "B": "b", "C": "c", "D": "d", "E": "e"}, "correta": "C", "origem": "oficial"})
        };
        let mut qs = Vec::new();
        for i in 0..15 {
            qs.push(q(format!("xa-c{i}"), "xa", "port", "crase", "lp.sintaxe.crase"));
            qs.push(q(format!("xa-r{i}"), "xa", "info", "redes", "info.redes.internet"));
        }
        qs.push(q("xb-c".into(), "xb", "port", "crase", "lp.sintaxe.crase"));
        for i in 0..10 {
            qs.push(q(format!("xb-s{i}"), "xb", "seg", "benef", "seg.beneficios.auxilio"));
        }
        // classificada de passagem num nó de Informática: 1 de 11 no assunto, não representa a Seguridade
        qs.push(q("xb-passagem".into(), "xb", "seg", "benef", "info.redes.internet"));
        b.importar_valor(&json!({"summa": 1, "tipo": "pacote", "id": "x", "questoes": qs}), "x", &Default::default(), &Default::default()).unwrap();
        let itens = b.itens().unwrap();
        let resps: Vec<analise::Resp> = itens
            .keys()
            .filter(|id| id.starts_with("xa-"))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .enumerate()
            .map(|(k, id)| analise::Resp { id: k as i64, sessao: None, questao: id.clone(), resposta: Some("C".into()), y: Some(1.0), certeza: None, causa: None,
                ms: None, t: 1_000 + k as i64, ordem: None, ranqueada: false, primeira: true, modo: Some("fluxo".into()) })
            .collect();
        assert_eq!(resps.len(), 30);

        let a = analise::medida_do_concurso(&b.concurso("xa").unwrap(), &resps, &itens);
        assert_eq!(a.medidas, 30);
        assert!(a.sem_medida.is_empty());
        assert!(a.mostrar && a.firme);

        let x = analise::medida_do_concurso(&b.concurso("xb").unwrap(), &resps, &itens);
        assert_eq!(x.medidas, 15, "só a crase cai no edital do xb");
        assert_eq!(x.por_disciplina, vec![15, 0]);
        assert_eq!(x.sem_medida.len(), 1);
        assert_eq!(x.sem_medida[0].0, "Seguridade Social");
        assert!((x.fracao_sem_medida - 0.8).abs() < 1e-9, "{}", x.fracao_sem_medida);
        assert!(x.mostrar, "15 respostas no edital: o número aparece");
        assert!(!x.firme, "mas é provisório: 80% da prova nunca foi medida");

        // a questão do próprio concurso conta sempre na disciplina dela, mesmo num nó de passagem
        let mut com_xb = resps.clone();
        com_xb.push(analise::Resp { id: 99, questao: "xb-passagem".into(), t: 5_000, ..resps[0].clone() });
        let x2 = analise::medida_do_concurso(&b.concurso("xb").unwrap(), &com_xb, &itens);
        assert_eq!(x2.medidas, 16);
        assert_eq!(x2.por_disciplina, vec![15, 1]);
        assert!(x2.sem_medida.is_empty());

        // a mesma conta chega à tela "Qual concurso?" e ao painel
        let u = b.criar_usuario("A", None).unwrap();
        let c = b.comparar_concursos(u).unwrap();
        let por: std::collections::HashMap<String, serde_json::Value> = c["concursos"].as_array().unwrap().iter().map(|x| (x["id"].as_str().unwrap().to_string(), x.clone())).collect();
        assert_eq!(por["xb"]["medidas"], 0);
        assert!(por["xb"]["previsao"].is_null());
        assert_eq!(por["xb"]["sem_medida"][0]["nome"], "Seguridade Social");
        let p = b.painel(u, "xb").unwrap();
        assert_eq!(p["numeros"]["previsao_firme"], false);
        assert_eq!(p["numeros"]["previsao_mostrar"], false);
        assert_eq!(p["disciplinas"][1]["medidas"], 0);
    }

    #[test]
    fn desligar_o_pool_volta_ao_concurso() {
        let b = banco_mesma_banca();
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "ta").unwrap();
        let mut e = api::Estado { banco: Some(b) };
        api::despachar(&mut e, "definir_pool_banca", &json!({"usuario": u, "ligado": false})).unwrap();
        let b = e.banco.as_ref().unwrap();
        assert!(!b.usa_pool_banca(u));
        let todas_ta: HashSet<String> = (0..4).flat_map(|i| [format!("ta-c{i}"), format!("ta-r{i}")]).collect();
        assert_eq!(b.proxima_avulsa(u, "ta", &todas_ta).unwrap(), None);
        assert_eq!(b.painel(u, "ta").unwrap()["numeros"]["disponiveis_ineditas"], 8);
    }

    #[test]
    fn revisao_serve_questao_irma_e_conta_para_a_original() {
        // D-044: o FSRS decide quando; a questão servida é uma inédita do mesmo nó, e a resposta
        // a ela é uma revisão do cartão da original. Erro (pendência, D-063) volta na própria questão.
        let mut b = banco_mesma_banca();
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "ta").unwrap();
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "treino".into(), concurso: Some("ta".into()), quantidade: Some(30),
            filtro: Some(Filtro { taxon: Some("lp.sintaxe".into()), ..Default::default() }), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        // ta-c0 acertada com dúvida (não é pendência); ta-r0 errada com certeza
        b.c.execute("UPDATE sessao_itens SET questao = CASE ordem WHEN 1 THEN 'ta-c0' WHEN 2 THEN 'ta-r0' ELSE questao END WHERE sessao = ?1", [sid]).unwrap();
        b.responder(sid, "ta-c0", Some("C"), Some(1), Some(30_000)).unwrap();
        b.responder(sid, "ta-r0", Some("A"), Some(2), Some(30_000)).unwrap();
        b.finalizar(sid, None).unwrap();
        // vinte dias depois: as duas venceram
        let dia = 86_400_000i64;
        b.c.execute("UPDATE respostas SET t = t - 20 * ?1", [dia]).unwrap();
        let r = b.iniciar_sessao(u, &OpcoesSessao { modo: "revisao".into(), concurso: Some("ta".into()), ..Default::default() }).unwrap();
        let ids: Vec<&str> = r["itens"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), 2, "{ids:?}");
        assert!(ids.contains(&"ta-r0"), "erro com certeza volta na própria questão: {ids:?}");
        let irma = *ids.iter().find(|x| **x != "ta-r0").unwrap();
        assert!(irma.starts_with("ta-c") || irma.starts_with("tb-c"), "irmã do mesmo nó: {irma}");
        assert_ne!(irma, "ta-c0");
        let item = r["itens"].as_array().unwrap().iter().find(|x| x["id"] == irma).unwrap();
        assert_eq!(item["revisa"], "ta-c0");
        // responder a irmã revisa o cartão da original: ta-c0 sai da fila de hoje e a irmã não
        // vira um cartão próprio
        let rid = r["id"].as_i64().unwrap();
        b.responder(rid, irma, Some("C"), Some(2), Some(30_000)).unwrap();
        b.responder(rid, "ta-r0", Some("C"), Some(2), Some(30_000)).unwrap();
        b.finalizar(rid, None).unwrap();
        let ag = b.agenda_revisao(u, None).unwrap();
        let qs: HashSet<&str> = ag.iter().map(|x| x.q.as_str()).collect();
        assert!(qs.contains("ta-c0") && !qs.contains(irma), "{qs:?}");
        let c0 = ag.iter().find(|x| x.q == "ta-c0").unwrap();
        assert_eq!(c0.n, 2, "a resposta à irmã entrou no cartão da original");
        assert!(c0.vence > crate::importar::agora() + dia / 2, "acertou: o cartão foi para a frente");
        // sem irmã, a original
        let r2 = b.iniciar_sessao(u, &OpcoesSessao { modo: "revisao".into(), concurso: Some("ta".into()), irma: Some(false), ..Default::default() });
        assert!(r2.is_err(), "nada vencido agora");
    }

    #[test]
    fn ritmo_contra_o_orcamento_da_prova() {
        // D-045: mediana do tempo por questão por disciplina contra o orçamento da prova
        let mut b = banco_mesma_banca();
        let u = b.criar_usuario("A", None).unwrap();
        b.definir_concurso_ativo(u, "ta").unwrap();
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "treino".into(), concurso: Some("ta".into()), quantidade: Some(30),
            filtro: Some(Filtro { taxon: Some("lp.sintaxe".into()), ..Default::default() }), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        for (k, it) in s["itens"].as_array().unwrap().iter().enumerate() {
            // 5 min por questão, e uma em que se distraiu (30 min não entra)
            let ms = if k == 0 { 29 * 60_000 } else { 300_000 };
            b.responder(sid, it["id"].as_str().unwrap(), Some("C"), Some(2), Some(ms)).unwrap();
        }
        let p = b.painel(u, "ta").unwrap();
        let rt = &p["ritmo"];
        assert!((rt["orcamento_s"].as_f64().unwrap() - 230.0).abs() < 1e-9, "{rt}");
        assert_eq!(rt["disciplinas"][0]["situacao"], "lento", "{rt}");
        assert!((rt["disciplinas"][0]["mediana_s"].as_f64().unwrap() - 300.0).abs() < 1e-9);
        assert!((rt["prova_no_seu_ritmo_min"].as_f64().unwrap() - 300.0).abs() < 1e-9, "60 questões × 5 min");
        // o simulado leva o orçamento para a tela; onde a errada não desconta, marcar tudo no fim
        b.importar_valor(&json!({"id": "ta-prova", "concurso": "ta", "tipo": "prova", "titulo": "P", "duracao_min": 240,
            "questoes": [{"id": "ta-c1", "disciplina": "lp", "assunto": "lp-crase", "enunciado": "Questão ta-c1",
                "alternativas": {"A": "a", "B": "b", "C": "c", "D": "d", "E": "e"}, "correta": "C", "origem": "oficial", "banca": "Cesgranrio", "taxon": "lp.sintaxe.crase", "comentario": "porque C"}]}),
            "x", &Default::default(), &Default::default()).unwrap();
        let sim = b.iniciar_sessao(u, &OpcoesSessao { modo: "simulado".into(), prova: Some("ta-prova".into()), concurso: Some("ta".into()), ..Default::default() }).unwrap();
        assert_eq!(sim["ritmo"]["marcar_tudo"], true);
        assert!((sim["ritmo"]["reserva_ms"].as_f64().unwrap() - 600_000.0).abs() < 1e-6);
        // o prompt grava o relatório em saida/: numa pasta temporária, não no código
        b.pasta = std::env::temp_dir().join(format!("summa-teste-ritmo-{}", std::process::id()));
        let prompt = b.prompt_treinador(u, "ta", prompts::ModoIa::Chat).unwrap();
        let _ = std::fs::remove_dir_all(&b.pasta);
        assert!(prompt.contains("Meu ritmo") && prompt.contains("LENTO"), "{prompt}");
    }

    #[test]
    fn fluxo_escolhe_com_porque_intercala_revisao_e_nao_repete() {
        // D-049
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("Atleta", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        // passado: duas questões de crase, uma errada COM certeza, há 40 dias (vencem hoje)
        let s0 = b.iniciar_sessao(u, &OpcoesSessao { modo: "aula".into(), ids: Some(vec!["tc-q00".into(), "tc-q02".into()]), ..Default::default() }).unwrap();
        let s0 = s0["id"].as_i64().unwrap();
        b.responder(s0, "tc-q00", Some("A"), Some(2), Some(40_000)).unwrap();
        b.responder(s0, "tc-q02", Some("C"), Some(1), Some(40_000)).unwrap();
        b.finalizar(s0, None).unwrap();
        b.c.execute("UPDATE respostas SET t = t - 40 * 86400000", []).unwrap();
        b.c.execute("UPDATE sessoes SET inicio = inicio - 40 * 86400000", []).unwrap();

        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "fluxo".into(), quantidade: Some(10), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        assert_eq!(s["ranqueada"], false);
        assert_eq!(s["extra"]["meta"], 10);
        // erro com certeza vencido: o fluxo começa por ele, na própria questão (D-044: a ideia
        // errada fixada é confrontada nela mesma)
        let q1 = &s["itens"][0];
        assert_eq!(q1["revisao"], true, "{q1}");
        // D-063: e, como todo erro, é pendência: o porquê diz isso
        assert!(q1["porque"].as_str().unwrap().starts_with("Pendência"), "{}", q1["porque"]);
        assert_eq!(q1["id"], "tc-q00");
        assert!(q1["correta"].is_null(), "gabarito só depois de responder");

        let mut vistas = HashSet::new();
        let mut tipos = Vec::new();
        let mut atual = s;
        for k in 0..6 {
            let it = atual["itens"].as_array().unwrap().last().unwrap().clone();
            let q = it["id"].as_str().unwrap().to_string();
            assert!(vistas.insert(q.clone()), "repetiu {q}");
            assert!(it["porque"].as_str().map_or(false, |p| !p.is_empty()), "{it}");
            tipos.push(it["revisao"].as_bool().unwrap());
            let fb = b.responder(sid, &q, Some("C"), Some(2), Some(30_000)).unwrap();
            assert!(fb["correta"].as_str().is_some(), "feedback na hora");
            if k < 5 {
                atual = b.avancar_avulsa(sid).unwrap();
            }
        }
        // a revisão entra intercalada (uma a cada duas), nunca duas seguidas
        assert!(tipos.windows(2).all(|w| !(w[0] && w[1])), "{tipos:?}");
        // a vencida comum volta como questão irmã inédita do mesmo assunto
        let fim = b.sessao(sid).unwrap();
        let irma = fim["itens"].as_array().unwrap().iter().find(|x| x["revisa"] == "tc-q02").expect("irmã de tc-q02");
        assert_eq!(irma["assunto"], "lp-a");
        assert_ne!(irma["id"], "tc-q02");
        // a resposta à irmã conta como revisão do cartão da original: ela sai da fila de hoje
        let fila = summa_motor::fsrs::fila(&b.agenda_revisao(u, None).unwrap(), analise::fim_do_dia(importar::agora()));
        assert!(!fila.iter().any(|x| x.q == "tc-q00" || x.q == "tc-q02"), "{:?}", fila.iter().map(|x| &x.q).collect::<Vec<_>>());
        let fim = b.finalizar(sid, None).unwrap();
        assert_eq!(fim["estado"], "finalizada");
        // outra sessão encerrada não avança
        assert!(b.avancar_avulsa(sid).is_err());
    }

    #[test]
    fn pendencia_de_erro_e_chute_volta_na_propria_questao_ate_acertar_com_certeza() {
        // D-063
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("Atleta", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let s0 = b.iniciar_sessao(u, &OpcoesSessao { modo: "aula".into(), ids: Some(vec!["tc-q04".into(), "tc-q06".into(), "tc-q08".into()]), ..Default::default() }).unwrap();
        let s0 = s0["id"].as_i64().unwrap();
        // errou com dúvida, acertou no chute, acertou com certeza
        let f1 = b.responder(s0, "tc-q04", Some("A"), Some(1), Some(40_000)).unwrap();
        let f2 = b.responder(s0, "tc-q06", Some("C"), Some(0), Some(40_000)).unwrap();
        let f3 = b.responder(s0, "tc-q08", Some("C"), Some(2), Some(40_000)).unwrap();
        assert_eq!(f1["pendencia"]["efeito"], "abriu");
        assert_eq!(f1["pendencia"]["motivo"], "erro");
        assert_eq!(f2["pendencia"]["efeito"], "abriu");
        assert_eq!(f2["pendencia"]["motivo"], "chute");
        assert!(f3.get("pendencia").is_none(), "{f3}");
        b.finalizar(s0, None).unwrap();
        let pend = b.pendencias(u).unwrap();
        assert_eq!(pend.len(), 2);
        let lista = b.lista_pendencias(u, Some("tc")).unwrap();
        assert_eq!(lista["total"], 2);
        assert_eq!(lista["por_motivo"]["chute"], 1);
        // 40 dias depois: as duas vencem e voltam como ELAS MESMAS (a outra, como irmã)
        b.c.execute("UPDATE respostas SET t = t - 40 * 86400000", []).unwrap();
        b.c.execute("UPDATE sessoes SET inicio = inicio - 40 * 86400000", []).unwrap();
        let lista = b.lista_pendencias(u, Some("tc")).unwrap();
        assert_eq!(lista["hoje"], 2, "{lista}");
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "revisao".into(), concurso: Some("tc".into()), ..Default::default() }).unwrap();
        let sid = s["id"].as_i64().unwrap();
        let ids: Vec<&str> = s["itens"].as_array().unwrap().iter().filter_map(|x| x["id"].as_str()).collect();
        assert_eq!(&ids[..2], &["tc-q04", "tc-q06"], "pendências primeiro, na própria questão: {ids:?}");
        assert!(!ids.contains(&"tc-q08"), "a que não é pendência volta como irmã: {ids:?}");
        // acertou com certeza num outro dia: quitou; com dúvida: continua
        let g1 = b.responder(sid, "tc-q04", Some("C"), Some(2), Some(30_000)).unwrap();
        let g2 = b.responder(sid, "tc-q06", Some("C"), Some(1), Some(30_000)).unwrap();
        assert_eq!(g1["pendencia"]["efeito"], "quitou");
        assert_eq!(g2["pendencia"]["efeito"], "continua");
        b.finalizar(sid, None).unwrap();
        let pend = b.pendencias(u).unwrap();
        assert_eq!(pend.keys().collect::<Vec<_>>(), vec!["tc-q06"]);
        // no mesmo dia da falha, nem o acerto com certeza quita (pode ser memória do gabarito)
        let a = b.iniciar_sessao(u, &OpcoesSessao { modo: "aula".into(), ids: Some(vec!["tc-q10".into()]), ..Default::default() }).unwrap();
        b.responder(a["id"].as_i64().unwrap(), "tc-q10", Some("B"), Some(2), Some(30_000)).unwrap();
        b.finalizar(a["id"].as_i64().unwrap(), None).unwrap();
        let a = b.iniciar_sessao(u, &OpcoesSessao { modo: "aula".into(), ids: Some(vec!["tc-q10".into()]), ..Default::default() }).unwrap();
        let h = b.responder(a["id"].as_i64().unwrap(), "tc-q10", Some("C"), Some(2), Some(30_000)).unwrap();
        assert_eq!(h["pendencia"]["efeito"], "continua", "{h}");
        assert!(b.pendencias(u).unwrap().contains_key("tc-q10"));
        // dica da IA antes de responder não quita; pedida DEPOIS da resposta não muda nada
        let a = b.iniciar_sessao(u, &OpcoesSessao { modo: "aula".into(), ids: Some(vec!["tc-q06".into(), "tc-q08".into()]), ..Default::default() }).unwrap();
        let aid = a["id"].as_i64().unwrap();
        b.marcar_ajuda(aid, "tc-q06").unwrap();
        let k = b.responder(aid, "tc-q06", Some("C"), Some(2), Some(30_000)).unwrap();
        assert_eq!(k["pendencia"]["motivo"], "ajuda", "{k}");
        b.responder(aid, "tc-q08", Some("C"), Some(2), Some(30_000)).unwrap();
        b.marcar_ajuda(aid, "tc-q08").unwrap();
        assert!(!b.pendencias(u).unwrap().contains_key("tc-q08"));
    }

    #[test]
    fn fluxo_em_blocos_termina_sozinho_e_diz_o_proximo_passo() {
        // D-063
        let mut b = banco_com_concurso();
        let u = b.criar_usuario("Atleta", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let mut cfg = b.usuario(u).unwrap().config;
        cfg["meta_dia"] = json!(4);
        b.salvar_config(u, &cfg).unwrap();
        let p = b.proximo_passo(u, "tc").unwrap();
        assert_eq!(p["acao"], "fluxo", "{p}");
        assert_eq!(p["dia"]["meta"], 4);
        assert_eq!(p["dia"]["escolhida"], true);
        let n = fluxo::tamanho_bloco(4, p["dia"]["min_q"].as_f64().unwrap());
        assert_eq!(p["bloco"], n);
        // o Fluxo sem quantidade: o treinador decide o bloco; joga blocos até a meta
        let mut feitas = 0;
        let mut blocos = 0;
        while b.proximo_passo(u, "tc").unwrap()["acao"] == "fluxo" {
            let n = b.proximo_passo(u, "tc").unwrap()["bloco"].as_u64().unwrap() as usize;
            let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "fluxo".into(), concurso: Some("tc".into()), ..Default::default() }).unwrap();
            let sid = s["id"].as_i64().unwrap();
            assert_eq!(s["extra"]["meta"], n);
            assert_eq!(s["extra"]["bloco"]["extra"], false);
            let mut atual = s;
            for k in 0..n {
                let q = atual["itens"].as_array().unwrap().last().unwrap()["id"].as_str().unwrap().to_string();
                let fb = b.responder(sid, &q, Some("C"), Some(2), Some(30_000)).unwrap();
                assert_eq!(fb["bloco"]["fim"], k + 1 == n, "{fb}");
                assert_eq!(fb["bloco"]["feitas"], k + 1);
                if k + 1 < n {
                    atual = b.avancar_avulsa(sid).unwrap();
                }
            }
            b.finalizar(sid, None).unwrap();
            feitas += n;
            blocos += 1;
            assert!(blocos <= 4, "a meta tem fim");
        }
        assert_eq!(feitas, 4);
        let p = b.proximo_passo(u, "tc").unwrap();
        assert_eq!(p["dia"]["feitas"], 4);
        // meta feita, nada vence hoje, diagnóstico ainda não feito: dia feito, com extra opcional
        assert_eq!(p["acao"], "fim", "{p}");
        assert!(p["extra"].as_u64().unwrap() >= 5);
        let painel = b.painel(u, "tc").unwrap();
        assert_eq!(painel["proximo"]["acao"], "fim");
        let tf = painel["plano"]["tarefas"].as_array().unwrap().iter().find(|t| t["tipo"] == "fluxo").unwrap().clone();
        assert_eq!(tf["feito"], true, "{tf}");
        assert_eq!(tf["progresso"], 4);
        // depois da meta, o Fluxo é um bloco extra curto
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "fluxo".into(), concurso: Some("tc".into()), ..Default::default() }).unwrap();
        assert_eq!(s["extra"]["bloco"]["extra"], true);
        b.finalizar(s["id"].as_i64().unwrap(), None).unwrap();
        // quantidade explícita (a IA do atleta pediu) continua valendo
        let s = b.iniciar_sessao(u, &OpcoesSessao { modo: "fluxo".into(), concurso: Some("tc".into()), quantidade: Some(3), ..Default::default() });
        if let Ok(s) = s {
            assert_eq!(s["extra"]["meta"], 3);
        }
    }

    #[test]
    fn tutor_e_painel_trazem_o_proximo_passo() {
        let b = banco_com_concurso();
        let u = b.criar_usuario("Atleta", None).unwrap();
        b.definir_concurso_ativo(u, "tc").unwrap();
        let t = b.tutor(u, "tc", 5).unwrap();
        let ix = t["indices"].as_array().unwrap();
        assert_eq!(ix.len(), 2);
        assert!(ix[0]["porque"].as_str().unwrap().contains("por hora"), "{}", ix[0]["porque"]);
        assert!(ix[0]["nota"].as_f64().unwrap() >= ix[1]["nota"].as_f64().unwrap());
        let p = b.painel(u, "tc").unwrap();
        assert_eq!(p["tutor"]["indices"].as_array().unwrap().len(), 2);
        let tipos: Vec<&str> = p["plano"]["tarefas"].as_array().unwrap().iter().filter_map(|x| x["tipo"].as_str()).collect();
        assert!(tipos.contains(&"fluxo"), "{tipos:?}");
    }
    #[test]
    fn resumo_foco_soma_hoje_e_os_7_dias() {
        let b = Banco::em_memoria().unwrap();
        let u = b.criar_usuario("A", None).unwrap();
        b.registrar_foco(u, "pomodoro", 25.0).unwrap();
        b.registrar_foco(u, "respiracao", 5.0).unwrap();
        let r = b.resumo_foco(u, None, crate::importar::agora()).unwrap();
        assert_eq!(r["hoje"]["pomodoro"].as_f64().map(|x| x.round()), Some(25.0));
        assert_eq!(r["hoje"]["respiracao"].as_f64().map(|x| x.round()), Some(5.0));
        assert_eq!(r["blocos"].as_u64(), Some(1));
        let dias: Vec<f64> = r["dias"].as_array().unwrap().iter().map(|x| x["min"].as_f64().unwrap()).collect();
        assert_eq!(dias.len(), 7);
        // respiração não é estudo; o pomodoro pode atravessar a meia-noite (teste rodando às 0h10)
        assert!((dias[5] + dias[6] - 25.0).abs() < 0.1, "{dias:?}");
        // daqui a 8 dias, nada disso aparece
        let r = b.resumo_foco(u, None, crate::importar::agora() + 8 * 86_400_000).unwrap();
        assert_eq!(r["dias"].as_array().unwrap().iter().map(|x| x["min"].as_f64().unwrap()).sum::<f64>(), 0.0);
    }

    /// D-053: pausa com motivo, distração, +5 min e fim; o tempo parado não conta como foco.
    #[test]
    fn bloco_de_foco_com_pausa_honesta() {
        let b = Banco::em_memoria().unwrap();
        let u = b.criar_usuario("A", None).unwrap();
        let n = crate::foco::NovoBloco { tipo: "pomodoro".into(), planejado_min: Some(25.0), intencao: Some("  porcentagem  ".into()), ..Default::default() };
        let x = b.foco_comecar(u, n).unwrap();
        let id = x["id"].as_i64().unwrap();
        assert_eq!(x["estado"], "aberto");
        assert_eq!(x["intencao"], "porcentagem");
        assert_eq!(x["arvore"]["especie"], "ipe-amarelo");
        assert_eq!(x["planejado_ms"].as_i64(), Some(25 * 60_000));
        let x = b.foco_pausar(id, "casa").unwrap();
        assert_eq!(x["pausado"], true);
        // pausar de novo não abre outra pausa: só corrige o motivo
        b.foco_pausar(id, "rua").unwrap();
        let x = b.foco_retomar(id).unwrap();
        assert_eq!(x["pausado"], false);
        assert_eq!(x["pausas"].as_array().unwrap().len(), 1);
        assert_eq!(x["pausas"][0]["motivo"], "rua");
        b.foco_distracao(id).unwrap();
        let x = b.foco_estender(id, 5.0).unwrap();
        assert_eq!(x["planejado_ms"].as_i64(), Some(30 * 60_000));
        assert_eq!(x["distracoes"].as_i64(), Some(1));
        assert_eq!(b.foco_aberto(u).unwrap()["aberto"]["id"].as_i64(), Some(id));
        let x = b.foco_terminar(id, "abandonado", Some(9), Some("o vizinho")).unwrap();
        assert_eq!(x["estado"], "abandonado");
        assert_eq!(x["nota"].as_i64(), Some(5), "nota fica entre 1 e 5");
        assert_eq!(x["arvore"]["seca"], true);
        assert_eq!(x["extra"]["anotacao"], "o vizinho");
        assert!(b.foco_pausar(id, "casa").is_err(), "bloco terminado não pausa");
        assert!(b.foco_aberto(u).unwrap()["aberto"].is_null());
        assert!(b.foco_comecar(u, crate::foco::NovoBloco { tipo: "cochilo".into(), ..Default::default() }).is_err());
    }

    /// O app fechou com o bloco aberto: o bloco termina no último pulso, não quando o app volta.
    #[test]
    fn bloco_aberto_sem_pulso_fecha_no_ultimo_sinal() {
        let b = Banco::em_memoria().unwrap();
        let u = b.criar_usuario("A", None).unwrap();
        let x = b.foco_comecar(u, crate::foco::NovoBloco { tipo: "livre".into(), ..Default::default() }).unwrap();
        let id = x["id"].as_i64().unwrap();
        let t = crate::importar::agora();
        b.c.execute("UPDATE foco_blocos SET inicio = ?1, visto = ?2 WHERE id = ?3", rusqlite::params![t - 3_600_000, t - 3_000_000, id]).unwrap();
        let r = b.foco_aberto(u).unwrap();
        assert!(r["aberto"].is_null());
        assert_eq!(r["fechado"]["estado"], "interrompido");
        assert_eq!(r["fechado"]["fim"].as_i64(), Some(t - 3_000_000));
        assert_eq!(r["fechado"]["foco_ms"].as_i64(), Some(600_000), "10 min até o último pulso");
        assert_eq!(r["fechado"]["extra"]["fechado_sozinho"], true);
        // começar um bloco novo fecha o que estivesse aberto
        let a = b.foco_comecar(u, crate::foco::NovoBloco { tipo: "pomodoro".into(), planejado_min: Some(25.0), ..Default::default() }).unwrap();
        let c = b.foco_comecar(u, crate::foco::NovoBloco { tipo: "pomodoro".into(), planejado_min: Some(25.0), ..Default::default() }).unwrap();
        assert_eq!(b.foco_bloco(a["id"].as_i64().unwrap()).unwrap().estado, "interrompido");
        assert_eq!(b.foco_aberto(u).unwrap()["aberto"]["id"], c["id"]);
    }

    /// D-054: o mesmo minuto num bloco de foco e numa questão conta uma vez; pausa não conta.
    #[test]
    fn relatorio_do_dia_conta_cada_minuto_uma_vez() {
        use crate::estatisticas::meia_noite;
        let b = Banco::em_memoria().unwrap();
        let u = b.criar_usuario("A", None).unwrap();
        let dia = chrono::NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let h10 = meia_noite(dia) + 10 * 3_600_000;
        let m = 60_000i64;
        // bloco das 10:00 às 10:30 com pausa (casa) das 10:20 às 10:25 e nota 4
        let pausas = format!(r#"[{{"ini":{},"fim":{},"motivo":"casa"}}]"#, h10 + 20 * m, h10 + 25 * m);
        b.c.execute(
            "INSERT INTO foco_blocos (usuario, tipo, inicio, fim, visto, planejado_ms, foco_ms, estado, nota, distracoes, pausas, extra)
             VALUES (?1, 'pomodoro', ?2, ?3, ?3, ?4, ?4, 'concluido', 4, 2, ?5, '{\"especie\":\"araucaria\"}')",
            rusqlite::params![u, h10, h10 + 30 * m, 25 * m, pausas],
        ).unwrap();
        // questões às 10:10 e 10:12 (1 min cada, dentro do bloco) e às 11:00 (2 min, fora)
        for (t, ms) in [(h10 + 10 * m, m), (h10 + 12 * m, m), (h10 + 60 * m, 2 * m)] {
            b.c.execute("INSERT INTO respostas (usuario, questao, resposta, y, ms, t, primeira) VALUES (?1, 'q1', 'A', 1, ?2, ?3, 1)",
                rusqlite::params![u, ms, t]).unwrap();
        }
        let r = b.relatorio_periodo(u, None, "dia", 0, Some("2026-03-10")).unwrap();
        let min = r["estudo"]["min"].as_f64().unwrap();
        assert!((min - 27.0).abs() < 1e-6, "25 de foco + 2 fora do bloco: {min}");
        assert!((r["estudo"]["foco_min"].as_f64().unwrap() - 25.0).abs() < 1e-6);
        assert!((r["horas"][10].as_f64().unwrap() - 27.0).abs() < 1e-6);
        assert_eq!(r["foco"]["pausas"]["n"].as_u64(), Some(1));
        assert_eq!(r["foco"]["pausas"]["motivos"][0]["motivo"], "casa");
        assert!((r["foco"]["pausas"]["motivos"][0]["min"].as_f64().unwrap() - 5.0).abs() < 1e-6);
        assert!((r["foco"]["maior_trecho_min"].as_f64().unwrap() - 20.0).abs() < 1e-6);
        assert_eq!(r["foco"]["nota_media"].as_f64(), Some(4.0));
        assert_eq!(r["questoes"]["n"].as_u64(), Some(3));
        assert_eq!(r["questoes"]["no_foco"].as_u64(), Some(2));
        assert_eq!(r["bosque"][0]["especie"], "araucaria");
        assert_eq!(r["rotina"]["inicio_tipico"], "10:00");
        assert_eq!(r["rotina"]["fim_tipico"], "11:00");
        assert_eq!(r["linha"]["blocos"].as_array().unwrap().len(), 1);
        assert!(r["destaques"].as_array().unwrap().iter().any(|x| x.as_str().unwrap().contains("27 min")), "{}", r["destaques"]);
        // a semana inclui o dia; o dia anterior não tem nada
        let s = b.relatorio_periodo(u, None, "semana", 0, Some("2026-03-12")).unwrap();
        assert!((s["estudo"]["min"].as_f64().unwrap() - 27.0).abs() < 1e-6);
        assert_eq!(s["serie"]["pontos"].as_array().unwrap().len(), 7);
        let a = b.relatorio_periodo(u, None, "dia", 0, Some("2026-03-09")).unwrap();
        assert_eq!(a["estudo"]["min"].as_f64(), Some(0.0));
        // ano: série por mês e calendário de 365 dias
        let y = b.relatorio_periodo(u, None, "ano", 0, Some("2026-07-01")).unwrap();
        assert_eq!(y["serie"]["pontos"].as_array().unwrap().len(), 12);
        assert_eq!(y["calendario"].as_array().unwrap().len(), 365);
        // descobertas com pouco dado: tudo "medindo", nada inventado
        let d = b.descobertas(u, None).unwrap();
        assert!(d["partes_do_dia"].as_array().unwrap().iter().all(|x| x["veredito"] == "medindo"));
        // bosque
        assert_eq!(b.bosque(u, None, None, None).unwrap()["vivas"].as_u64(), Some(1));
    }
}
