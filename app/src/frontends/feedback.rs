use actix_web::{HttpResponse, web};
use infrastructure::SQLiteDatabase;
use serde::Deserialize;

use crate::{core::time::DateTime, t};

#[derive(Clone)]
pub struct Feedback {
    db: SQLiteDatabase,
}

#[derive(Deserialize)]
struct Observation {
    sender: String,
    text: String,
}

impl Feedback {
    pub fn new(db: SQLiteDatabase) -> anyhow::Result<Self> {
        db.for_writing()?.execute_batch(
            "CREATE TABLE IF NOT EXISTS feedback (
                id INTEGER PRIMARY KEY,
                recorded_at_us INTEGER NOT NULL,
                sender TEXT NOT NULL,
                text TEXT NOT NULL
            ) STRICT;",
        )?;
        Ok(Self { db })
    }

    pub fn new_web_service(&self) -> actix_web::Scope {
        web::scope("/api/feedback")
            .route("", web::post().to(record))
            .app_data(web::Data::new(self.clone()))
    }

    fn append(&self, observation: Observation, recorded_at: DateTime) -> anyhow::Result<()> {
        self.db.for_writing()?.execute(
            "INSERT INTO feedback (recorded_at_us, sender, text) VALUES (?1, ?2, ?3)",
            rusqlite::params![recorded_at.unix_micros(), observation.sender.trim(), observation.text],
        )?;
        Ok(())
    }
}

async fn record(feedback: web::Data<Feedback>, web::Json(observation): web::Json<Observation>) -> HttpResponse {
    if observation.sender.trim().is_empty() || observation.text.trim().is_empty() {
        return HttpResponse::BadRequest().finish();
    }
    let recorded_at = t!(now);
    match web::block(move || feedback.append(observation, recorded_at)).await {
        Ok(Ok(())) => HttpResponse::NoContent().finish(),
        error => {
            tracing::error!(?error, "Failed to store feedback");
            HttpResponse::InternalServerError().finish()
        }
    }
}

#[cfg(test)]
mod tests {
    use actix_web::{App, http::StatusCode, test};
    use serde_json::json;

    use super::*;
    use crate::frontends::tests::test_database;

    #[actix_web::test]
    async fn records_sender_and_original_text_at_submission_time() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let app = test::init_service(App::new().service(Feedback::new(db.clone())?.new_web_service())).await;
        let now = DateTime::from_static_iso("2026-12-21T18:00:00.123456Z");
        let text = "  I felt cold 10 minutes ago.\n";
        let request = test::TestRequest::post()
            .uri("/api/feedback")
            .set_json(json!({"sender": " Alex ", "text": text}))
            .to_request();
        let response = now.eval_timeshifted(test::call_service(&app, request)).await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        let row: (i64, String, String) =
            db.for_reading()?
                .query_row("SELECT recorded_at_us, sender, text FROM feedback", [], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })?;
        assert_eq!(row, (now.unix_micros(), "Alex".to_owned(), text.to_owned()));
        Ok(())
    }

    #[actix_web::test]
    async fn rejects_invalid_observations_without_writing() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let app = test::init_service(App::new().service(Feedback::new(db.clone())?.new_web_service())).await;
        for body in [
            json!({"sender":"Alex"}),
            json!({"text":"Warm"}),
            json!({"sender":"  ","text":"Warm"}),
            json!({"sender":"Alex","text":" \n"}),
        ] {
            let request = test::TestRequest::post()
                .uri("/api/feedback")
                .set_json(body)
                .to_request();
            assert_eq!(test::call_service(&app, request).await.status(), StatusCode::BAD_REQUEST);
        }
        let count: i64 = db
            .for_reading()?
            .query_row("SELECT count(*) FROM feedback", [], |row| row.get(0))?;
        assert_eq!(count, 0);
        Ok(())
    }
}
