//! Esquema do banco SQLite (`summa.db` na pasta do atleta).
//!
//! Regras que não se quebram:
//! 1. Migração **só por acréscimo** (tabela ou coluna nova; nunca apagar ou renomear).
//! 2. Id de questão nunca muda depois de importado (é a chave das respostas).
//! 3. Questão não se apaga: marca-se `anulada`, `desatualizada` ou `suspensa`.

use anyhow::Result;
use rusqlite::Connection;

/// Cada item é uma migração; o índice + 1 é a versão (`PRAGMA user_version`).
const MIGRACOES: &[&str] = &[
    // v1 — base
    r#"
    CREATE TABLE meta (chave TEXT PRIMARY KEY, valor TEXT);

    CREATE TABLE usuarios (
        id INTEGER PRIMARY KEY,
        nome TEXT NOT NULL,
        cor TEXT,
        criado INTEGER NOT NULL,
        concurso_ativo TEXT,
        config TEXT NOT NULL DEFAULT '{}'
    );

    CREATE TABLE concursos (
        id TEXT PRIMARY KEY,
        spec TEXT NOT NULL,
        nome TEXT,
        banca TEXT,
        data_prova TEXT,
        atualizado INTEGER
    );

    CREATE TABLE taxon (
        id TEXT PRIMARY KEY,
        pai TEXT,
        nome TEXT NOT NULL,
        nivel INTEGER NOT NULL
    );

    CREATE TABLE textos (
        id TEXT PRIMARY KEY,
        titulo TEXT,
        conteudo TEXT NOT NULL,
        fonte TEXT
    );

    CREATE TABLE questoes (
        id TEXT PRIMARY KEY,
        concurso TEXT,
        disciplina TEXT,
        assunto TEXT,
        taxon TEXT,
        tipo TEXT NOT NULL DEFAULT 'me',
        enunciado TEXT NOT NULL,
        alternativas TEXT,
        correta TEXT,
        comentario TEXT,
        base TEXT,
        texto_id TEXT,
        origem TEXT,
        autor TEXT,
        banca TEXT,
        ano INTEGER,
        orgao TEXT,
        cargo TEXT,
        prova TEXT,
        dificuldade TEXT,
        b0 REAL,
        b REAL,
        b_n INTEGER NOT NULL DEFAULT 0,
        anulada INTEGER NOT NULL DEFAULT 0,
        desatualizada TEXT,
        suspensa INTEGER NOT NULL DEFAULT 0,
        hash TEXT,
        dup_de TEXT,
        pacote TEXT,
        extra TEXT,
        criado INTEGER NOT NULL
    );
    CREATE INDEX questoes_concurso ON questoes(concurso, disciplina, assunto);
    CREATE INDEX questoes_taxon ON questoes(taxon);
    CREATE INDEX questoes_hash ON questoes(hash);

    CREATE TABLE provas (
        id TEXT PRIMARY KEY,
        concurso TEXT,
        titulo TEXT,
        descricao TEXT,
        tipo TEXT NOT NULL DEFAULT 'prova',
        duracao_min REAL,
        ordem INTEGER,
        pacote TEXT,
        extra TEXT
    );
    CREATE TABLE prova_itens (
        prova TEXT NOT NULL,
        numero INTEGER NOT NULL,
        questao TEXT NOT NULL,
        PRIMARY KEY (prova, numero)
    );

    CREATE TABLE sessoes (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        modo TEXT NOT NULL,
        concurso TEXT,
        prova TEXT,
        ranqueada INTEGER NOT NULL DEFAULT 0,
        inicio INTEGER NOT NULL,
        fim INTEGER,
        duracao_min REAL,
        estado TEXT NOT NULL DEFAULT 'aberta',
        nota TEXT,
        rating_antes REAL,
        rating_depois REAL,
        desempenho REAL,
        redacao_nota REAL,
        extra TEXT
    );
    CREATE INDEX sessoes_usuario ON sessoes(usuario, inicio);
    CREATE TABLE sessao_itens (
        sessao INTEGER NOT NULL,
        ordem INTEGER NOT NULL,
        questao TEXT NOT NULL,
        PRIMARY KEY (sessao, ordem)
    );

    CREATE TABLE respostas (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        sessao INTEGER,
        questao TEXT NOT NULL,
        resposta TEXT,
        y REAL,
        certeza INTEGER,
        causa TEXT,
        ms INTEGER,
        t INTEGER NOT NULL,
        ordem INTEGER,
        ranqueada INTEGER NOT NULL DEFAULT 0,
        primeira INTEGER NOT NULL DEFAULT 0,
        modo TEXT
    );
    CREATE INDEX respostas_usuario ON respostas(usuario, t);
    CREATE INDEX respostas_questao ON respostas(usuario, questao);
    CREATE INDEX respostas_sessao ON respostas(sessao);

    CREATE TABLE correcoes (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        resposta INTEGER,
        questao TEXT,
        nota REAL,
        max REAL,
        dados TEXT NOT NULL,
        t INTEGER NOT NULL
    );

    CREATE TABLE historico_rating (
        usuario INTEGER NOT NULL,
        concurso TEXT NOT NULL,
        t INTEGER NOT NULL,
        rating REAL NOT NULL,
        theta REAL,
        sd REAL,
        sessao INTEGER
    );
    CREATE INDEX historico_rating_u ON historico_rating(usuario, concurso, t);

    CREATE TABLE cadernos (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        nome TEXT NOT NULL,
        filtro TEXT,
        criado INTEGER NOT NULL
    );
    CREATE TABLE caderno_itens (
        caderno INTEGER NOT NULL,
        questao TEXT NOT NULL,
        ordem INTEGER,
        PRIMARY KEY (caderno, questao)
    );

    CREATE TABLE marcacoes (
        usuario INTEGER NOT NULL,
        questao TEXT NOT NULL,
        tipo TEXT NOT NULL,
        texto TEXT,
        t INTEGER NOT NULL,
        PRIMARY KEY (usuario, questao, tipo)
    );

    CREATE TABLE foco (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        tipo TEXT NOT NULL,
        inicio INTEGER NOT NULL,
        minutos REAL NOT NULL
    );

    CREATE TABLE importacoes (
        id INTEGER PRIMARY KEY,
        arquivo TEXT,
        hash TEXT,
        t INTEGER NOT NULL,
        resumo TEXT
    );
    "#,
    // v2 — reportes de questão (gabarito errado, desatualizada, enunciado, classificação)
    r#"
    CREATE TABLE reportes (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        questao TEXT NOT NULL,
        motivo TEXT NOT NULL,
        texto TEXT,
        suspendeu INTEGER NOT NULL DEFAULT 0,
        estado TEXT NOT NULL DEFAULT 'aberto',
        t INTEGER NOT NULL
    );
    CREATE INDEX reportes_estado ON reportes(estado, t);
    "#,
    // v3 — índice das aulas (`aulas/*.html`). É só um cache dos metadados que a própria aula
    // traz (bloco `<script id="summa-aula">`); a fonte da verdade é o arquivo. Relido quando
    // o tamanho ou a data de modificação mudam.
    r#"
    CREATE TABLE aulas (
        arquivo TEXT PRIMARY KEY,
        mtime INTEGER NOT NULL,
        tamanho INTEGER NOT NULL,
        titulo TEXT,
        meta TEXT,
        erro TEXT,
        indexado INTEGER NOT NULL
    );
    "#,
    // v4 — partidas descartadas (D-027): o atleta tira do histórico o que não fez a sério
    // (simulado aberto e largado, sessão aberta sem querer). Nada se apaga: a partida fica
    // marcada e sai de todas as contas; dá para restaurar.
    // `respostas_validas` = o que entra nos modelos, revisão e estatísticas.
    // `respostas_vistas` = o que torna a questão "já vista" (rating justo): resposta de verdade
    // numa partida descartada continua vista; em branco de partida descartada, não.
    r#"
    ALTER TABLE sessoes ADD COLUMN descartada INTEGER;
    CREATE VIEW respostas_validas AS
        SELECT r.* FROM respostas r
        WHERE r.sessao IS NULL OR NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = r.sessao AND s.descartada IS NOT NULL);
    CREATE VIEW respostas_vistas AS
        SELECT r.* FROM respostas r
        WHERE r.resposta IS NOT NULL OR r.sessao IS NULL
           OR NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = r.sessao AND s.descartada IS NOT NULL);
    "#,
    // v5 — questões NÃO ALCANÇADAS (D-028). Na psicometria, questão omitida (a pessoa viu e
    // pulou) é diferente de questão não alcançada (o tempo acabou ou a pessoa parou antes de
    // chegar nela): a não alcançada não diz nada sobre o que a pessoa sabe e é tratada como
    // não aplicada (Lord 1980; Ludlow & O'Leary 1999). No simulado, as que ficaram sem resposta
    // DEPOIS da última questão tocada viram "não alcançadas": contam na nota da partida (em
    // branco, como na prova real), mas não entram nos modelos, na revisão nem no "já vista"
    // (voltam a ser inéditas). As omitidas no meio continuam contando como "não sabia".
    r#"
    DROP VIEW respostas_validas;
    DROP VIEW respostas_vistas;
    CREATE VIEW respostas_nao_alcancadas AS
        SELECT r.id FROM respostas r
        WHERE r.sessao IS NOT NULL AND r.resposta IS NULL AND r.y IS NULL AND COALESCE(r.ms, 0) = 0
          AND r.modo IN ('simulado', 'sob-medida')
          AND COALESCE(r.ordem, 0) > COALESCE((SELECT MAX(r2.ordem) FROM respostas r2 WHERE r2.sessao = r.sessao
                AND (r2.resposta IS NOT NULL OR r2.y IS NOT NULL OR COALESCE(r2.ms, 0) > 0)), -1);
    CREATE VIEW respostas_validas AS
        SELECT r.* FROM respostas r
        WHERE (r.sessao IS NULL OR NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = r.sessao AND s.descartada IS NOT NULL))
          AND r.id NOT IN (SELECT id FROM respostas_nao_alcancadas);
    CREATE VIEW respostas_vistas AS
        SELECT r.* FROM respostas r
        WHERE (r.resposta IS NOT NULL OR r.sessao IS NULL
               OR NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = r.sessao AND s.descartada IS NOT NULL))
          AND r.id NOT IN (SELECT id FROM respostas_nao_alcancadas);
    "#,
    // v6 — "já vista" = viu o gabarito, e o atleta tem volta (D-034).
    // (1) Resposta DEVOLVIDA (`respostas.devolvida`): o atleta diz "não li esta questão"; a
    //     resposta sai de todas as contas, a questão volta a ser inédita e o gabarito dela deixa
    //     de aparecer. Reversível (devolvida = NULL).
    // (2) Simulado descartado ANTES de entregar nunca mostrou o gabarito: o que foi marcado nele
    //     não queima a questão.
    // (3) `vistas_guardadas`: partida descartada excluída para sempre deixa só a marca "esta
    //     questão já foi vista" (sem resposta, sem nota), para o rating continuar justo.
    // `questoes_vistas` (usuario, questao) é a ÚNICA pergunta "já viu?" do programa.
    r#"
    ALTER TABLE respostas ADD COLUMN devolvida INTEGER;
    CREATE TABLE vistas_guardadas (
        usuario INTEGER NOT NULL,
        questao TEXT NOT NULL,
        t INTEGER NOT NULL,
        PRIMARY KEY (usuario, questao)
    );
    DROP VIEW respostas_validas;
    DROP VIEW respostas_vistas;
    CREATE VIEW respostas_validas AS
        SELECT r.* FROM respostas r
        WHERE r.devolvida IS NULL
          AND NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = r.sessao AND s.descartada IS NOT NULL)
          AND r.id NOT IN (SELECT id FROM respostas_nao_alcancadas);
    CREATE VIEW respostas_vistas AS
        SELECT r.* FROM respostas r
        WHERE r.devolvida IS NULL
          AND r.id NOT IN (SELECT id FROM respostas_nao_alcancadas)
          AND NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = r.sessao AND s.descartada IS NOT NULL
                AND (r.resposta IS NULL OR (s.modo IN ('simulado', 'sob-medida') AND s.estado <> 'finalizada')));
    CREATE VIEW questoes_vistas AS
        SELECT usuario, questao FROM respostas_vistas
        UNION SELECT usuario, questao FROM vistas_guardadas;
    "#,
    // v7 — questão de TREINO de aula fora do rating (D-042). `aulas.criada` = o instante mais
    // antigo em que a aula esteve na pasta (criação do arquivo, data de modificação ou a data
    // `criada` do bloco, a menor). Resposta a uma questão de treino dada depois disso não conta
    // no rating: a aula com o método e a correção já estava ao alcance do atleta.
    r#"
    ALTER TABLE aulas ADD COLUMN criada INTEGER;
    "#,
    // v8 — dificuldade das questões classificada pela IA com protocolo (D-046). Uma linha por
    // (questão, quem classificou): várias IAs podem classificar a mesma questão e o Summa usa a
    // média dos níveis. É CONTEÚDO (vai na semente e chega a todo mundo), não dado do atleta;
    // fica fora de `questoes` para sobreviver à reimportação da questão (que reescreve a linha).
    r#"
    CREATE TABLE dificuldades (
        questao TEXT NOT NULL,
        autor TEXT NOT NULL,
        nivel INTEGER NOT NULL CHECK (nivel BETWEEN 1 AND 5),
        protocolo TEXT NOT NULL,
        porque TEXT,
        t INTEGER NOT NULL,
        PRIMARY KEY (questao, autor)
    );
    "#,
    // v9 — BLOCOS DE FOCO com começo, fim e pausas (D-053). A tabela `foco` guardava só
    // "N minutos de pomodoro" no fim do bloco; agora cada bloco tem o instante em que começou
    // e acabou, cada pausa com o motivo honesto (louça, rua, me chamaram…), as distrações, a
    // disciplina, a intenção e a nota que o atleta deu ao próprio foco. `visto` é o último
    // sinal de vida do app (pulso a cada 30 s): se o app fechar com o bloco aberto, ele é
    // fechado ali, e não no instante em que o app volta. Os registros antigos de `foco` são
    // copiados (começo = registro − minutos); a tabela antiga fica, sem uso.
    r#"
    CREATE TABLE foco_blocos (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        tipo TEXT NOT NULL,
        inicio INTEGER NOT NULL,
        fim INTEGER,
        visto INTEGER NOT NULL,
        planejado_ms INTEGER,
        foco_ms INTEGER NOT NULL DEFAULT 0,
        estado TEXT NOT NULL DEFAULT 'aberto',
        concurso TEXT,
        disciplina TEXT,
        intencao TEXT,
        nota INTEGER,
        distracoes INTEGER NOT NULL DEFAULT 0,
        pausas TEXT,
        extra TEXT
    );
    CREATE INDEX foco_blocos_usuario ON foco_blocos(usuario, inicio);
    INSERT INTO foco_blocos (usuario, tipo, inicio, fim, visto, foco_ms, estado, extra)
        SELECT usuario, tipo, inicio - CAST(ROUND(minutos * 60000) AS INTEGER), inicio, inicio,
               CAST(ROUND(minutos * 60000) AS INTEGER), 'concluido', '{"migrado":true}'
        FROM foco WHERE minutos > 0;
    "#,
];

/// Versão do esquema que este programa conhece.
pub fn versao_conhecida() -> u32 {
    MIGRACOES.len() as u32
}

/// Versão do esquema gravada no banco.
pub fn versao_do_banco(c: &Connection) -> Result<u32> {
    Ok(c.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Um programa mais antigo que o banco leria tabelas e visões que não conhece e mostraria
/// números errados sem avisar (aconteceu: um `summa.exe` velho na pasta do atleta ignorava as
/// partidas descartadas). Por isso ele se recusa a abrir e diz como resolver.
pub fn conferir_versao(c: &Connection) -> Result<()> {
    let v = versao_do_banco(c)?;
    if v > versao_conhecida() {
        anyhow::bail!(
            "este programa é mais antigo que o banco (esquema {v}, ele conhece até {}). Abra o app do Summa (ele atualiza o summa.exe da pasta) ou instale a versão mais nova",
            versao_conhecida()
        );
    }
    Ok(())
}

pub fn migrar(c: &Connection) -> Result<u32> {
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    c.pragma_update(None, "synchronous", "NORMAL")?;
    conferir_versao(c)?;
    let v: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRACOES.iter().enumerate() {
        let alvo = i as u32 + 1;
        if v < alvo {
            c.execute_batch(&format!("BEGIN; {sql}; PRAGMA user_version = {alvo}; COMMIT;"))?;
        }
    }
    Ok(MIGRACOES.len() as u32)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn migracao_v3_acrescenta_aulas_sem_perder_dados() {
        // banco "antigo" (v2) com um reporte gravado
        let c = Connection::open_in_memory().unwrap();
        for (i, sql) in MIGRACOES[..2].iter().enumerate() {
            c.execute_batch(&format!("BEGIN; {sql}; PRAGMA user_version = {}; COMMIT;", i + 1)).unwrap();
        }
        c.execute("INSERT INTO reportes (usuario, questao, motivo, t) VALUES (1, 'q1', 'gabarito', 0)", []).unwrap();
        assert_eq!(migrar(&c).unwrap(), MIGRACOES.len() as u32);
        let v: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert!(v >= 3);
        let n: i64 = c.query_row("SELECT COUNT(*) FROM reportes", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1, "dados antigos intactos");
        c.execute("INSERT INTO aulas (arquivo, mtime, tamanho, indexado) VALUES ('a.html', 1, 2, 3)", []).unwrap();
        // rodar de novo não refaz nada
        assert_eq!(migrar(&c).unwrap(), MIGRACOES.len() as u32);
    }

    #[test]
    fn migracao_v9_copia_o_foco_antigo_para_os_blocos() {
        let c = Connection::open_in_memory().unwrap();
        for (i, sql) in MIGRACOES[..8].iter().enumerate() {
            c.execute_batch(&format!("BEGIN; {sql}; PRAGMA user_version = {}; COMMIT;", i + 1)).unwrap();
        }
        c.execute("INSERT INTO foco (usuario, tipo, inicio, minutos) VALUES (1, 'pomodoro', 1000000000, 25)", []).unwrap();
        c.execute("INSERT INTO foco (usuario, tipo, inicio, minutos) VALUES (1, 'respiracao', 2000000000, 0)", []).unwrap();
        migrar(&c).unwrap();
        let (ini, fim, ms, est): (i64, i64, i64, String) = c
            .query_row("SELECT inicio, fim, foco_ms, estado FROM foco_blocos", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap();
        assert_eq!((ini, fim, ms, est.as_str()), (1000000000 - 1_500_000, 1000000000, 1_500_000, "concluido"));
        let n: i64 = c.query_row("SELECT COUNT(*) FROM foco_blocos", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1, "registro de 0 minuto não vira bloco");
    }

    #[test]
    fn migracao_v6_libera_simulado_descartado_sem_entrega() {
        // banco v5: simulado largado no meio e descartado, com uma questão marcada
        let c = Connection::open_in_memory().unwrap();
        for (i, sql) in MIGRACOES[..5].iter().enumerate() {
            c.execute_batch(&format!("BEGIN; {sql}; PRAGMA user_version = {}; COMMIT;", i + 1)).unwrap();
        }
        c.execute_batch(
            "INSERT INTO sessoes (id, usuario, modo, inicio, estado, descartada) VALUES (1, 1, 'simulado', 0, 'abandonada', 5);
             INSERT INTO sessoes (id, usuario, modo, inicio, estado, descartada) VALUES (2, 1, 'avulsa', 0, 'finalizada', 5);
             INSERT INTO respostas (usuario, sessao, questao, resposta, ms, t, ordem) VALUES (1, 1, 'q1', 'A', 3000, 1, 1);
             INSERT INTO respostas (usuario, sessao, questao, resposta, ms, t, ordem) VALUES (1, 2, 'q2', 'B', 3000, 2, 1);",
        )
        .unwrap();
        let vistas = |c: &Connection| -> i64 { c.query_row("SELECT COUNT(*) FROM respostas_vistas", [], |r| r.get(0)).unwrap() };
        assert_eq!(vistas(&c), 2, "antes: as duas queimavam");
        migrar(&c).unwrap();
        let qs: Vec<String> = {
            let mut st = c.prepare("SELECT questao FROM questoes_vistas").unwrap();
            let v = st.query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap();
            v
        };
        assert_eq!(qs, vec!["q2".to_string()], "o simulado sem entrega não mostrou gabarito; a ranqueada mostrou");
    }

    #[test]
    fn programa_velho_nao_abre_banco_novo() {
        let c = Connection::open_in_memory().unwrap();
        migrar(&c).unwrap();
        c.pragma_update(None, "user_version", versao_conhecida() + 1).unwrap();
        let e = migrar(&c).unwrap_err().to_string();
        assert!(e.contains("mais antigo que o banco"), "{e}");
    }
}
