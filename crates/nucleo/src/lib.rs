//! # summa-nucleo
//!
//! Tudo o que fica entre o motor (matemática pura) e as telas: a pasta do atleta, o banco
//! SQLite, a importação de questões, as sessões e as análises. O app (Tauri) e a linha de
//! comando `summa` (usada pela IA do estudante) chamam as MESMAS funções daqui.

pub mod analise;
pub mod api;
pub mod banco;
pub mod esquema;
pub mod importar;
pub mod pasta;
pub mod prompts;
pub mod sessao;

pub use banco::{Banco, Filtro};
pub use importar::Relatorio;
pub use sessao::OpcoesSessao;

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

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
}
