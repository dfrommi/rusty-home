use crate::manual_observation::{InvalidObservation, ManualObservation, ManualObservationClient};
use actix_web::{FromRequest, HttpRequest, HttpResponse, web};
use std::future::{Ready, ready};

#[derive(Clone, Debug, serde::Deserialize)]
pub struct ObservationUser {
    email: String,
    name: String,
}

#[derive(serde::Serialize)]
struct Resident {
    name: String,
}

impl Resident {
    fn resolve(request: &HttpRequest) -> Option<Self> {
        let users = request.app_data::<Vec<ObservationUser>>()?;
        let mut emails = request.headers().get_all("cf-access-authenticated-user-email");
        let email = emails.next()?.to_str().ok()?.trim();
        if emails.next().is_some() || email.is_empty() || email.contains(',') {
            return None;
        }
        let mut matches = users
            .iter()
            .filter(|user| user.email.trim().eq_ignore_ascii_case(email));
        let name = matches.next()?.name.trim();
        (!name.is_empty() && matches.next().is_none()).then(|| Self { name: name.to_owned() })
    }
}

impl FromRequest for Resident {
    type Error = actix_web::Error;
    type Future = Ready<Result<Self, Self::Error>>;

    fn from_request(request: &HttpRequest, _: &mut actix_web::dev::Payload) -> Self::Future {
        ready(Self::resolve(request).ok_or_else(|| actix_web::error::ErrorForbidden("Unknown observation user")))
    }
}

#[allow(clippy::unused_async)]
async fn user(resident: Resident) -> HttpResponse {
    HttpResponse::Ok()
        .insert_header(("Cache-Control", "private, no-store"))
        .json(resident)
}

pub fn scope(client: ManualObservationClient, users: Vec<ObservationUser>) -> actix_web::Scope {
    web::scope("/api/observations")
        .app_data(web::Data::new(client))
        .app_data(users)
        .route("/user", web::get().to(user))
        .route("", web::post().to(record))
        .route("/heating", web::get().to(heating_status))
}

fn failure(error: anyhow::Error) -> HttpResponse {
    if let Some(reason) = error.downcast_ref::<InvalidObservation>() {
        return HttpResponse::BadRequest().body(reason.to_string());
    }
    tracing::error!(?error, "Manual observation failed");
    HttpResponse::InternalServerError().finish()
}

#[allow(clippy::unused_async)]
async fn record(
    client: web::Data<ManualObservationClient>,
    resident: Resident,
    web::Json(mut observation): web::Json<ManualObservation>,
) -> HttpResponse {
    observation.sender = resident.name;
    match client.record(observation) {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(error) => failure(error),
    }
}

#[allow(clippy::unused_async)]
async fn heating_status(_: Resident, client: web::Data<ManualObservationClient>) -> HttpResponse {
    match client.heating_status() {
        Ok(status) => HttpResponse::Ok()
            .insert_header(("Cache-Control", "no-store"))
            .json(status),
        Err(error) => failure(error),
    }
}

#[cfg(test)]
mod tests {
    use crate::{core::time::DateTime, manual_observation::ManualObservationModule, test_support::test_database};
    use actix_web::{App, http::StatusCode, test};
    use anyhow::Context;
    use infrastructure::event_channel;
    use serde_json::{Value, json};

    fn users() -> Vec<super::ObservationUser> {
        ["Alex", "Sabine", "Dennis"]
            .map(|name| super::ObservationUser {
                email: format!("{name}@example.org"),
                name: name.to_owned(),
            })
            .into()
    }

    fn authenticated(request: test::TestRequest) -> test::TestRequest {
        request.insert_header(("cf-access-authenticated-user-email", "alex@example.org"))
    }

    fn post(body: Value) -> test::TestRequest {
        authenticated(test::TestRequest::post())
            .uri("/api/observations")
            .set_json(body)
    }

    #[actix_web::test]
    async fn only_mapped_cloudflare_emails_can_read_or_write() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let (tx, rx) = event_channel(8, "test");
        let module = ManualObservationModule::new(db, tx)?;
        let app = test::init_service(App::new().service(module.new_web_service(users()))).await;
        let email = "cf-access-authenticated-user-email";
        for request in [
            test::TestRequest::get().uri("/api/observations/user"),
            test::TestRequest::get().uri("/api/observations/heating"),
            test::TestRequest::post()
                .uri("/api/observations")
                .set_json(json!({"type":"note","value":"test"})),
            post(json!({"type":"note","value":"test"})).insert_header((email, "unknown@example.org")),
            post(json!({"type":"note","value":"test"})).append_header((email, "sabine@example.org")),
            post(json!({"type":"note","value":"test"})).insert_header((email, "alex@example.org,sabine@example.org")),
        ] {
            assert_eq!(
                test::call_service(&app, request.to_request()).await.status(),
                StatusCode::FORBIDDEN
            );
        }
        assert!(rx.is_empty());
        let request = authenticated(test::TestRequest::get()).uri("/api/observations/user");
        let user: Value = test::call_and_read_body_json(&app, request.to_request()).await;
        assert_eq!(user, json!({"name":"Alex"}));
        Ok(())
    }

    #[actix_web::test]
    #[ignore = "requires companion dependencies, pnpm and Chrome"]
    async fn companion_browser() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let (tx, _rx) = event_channel(16, "test");
        let module = ManualObservationModule::new(db.clone(), tx)?;
        let previous = DateTime::end_of_year(DateTime::now().year() - 1).context("previous year")?;
        db.for_writing()?.execute(
            "INSERT INTO energy_reading(type,name,value,timestamp_us,year_end) VALUES ('heating','bedroom',100,?1,0)",
            [previous.unix_micros()],
        )?;
        let server = actix_web::HttpServer::new(move || App::new().service(module.new_web_service(users())))
            .workers(1)
            .bind(("127.0.0.1", 0))?;
        let port = server.addrs()[0].port();
        let server = server.run();
        let handle = server.handle();
        actix_web::rt::spawn(server);
        let result = actix_web::web::block(move || {
            std::process::Command::new("pnpm")
                .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../companion"))
                .args(["api-test", &port.to_string()])
                .status()
        })
        .await;
        handle.stop(false).await;
        assert!(result??.success());
        let connection = db.for_reading()?;
        let mut query =
            connection.prepare("SELECT name, sender, json_extract(value,'$') FROM manual_observation ORDER BY id")?;
        let rows = query
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, f64>(2)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(
            rows,
            vec![
                ("kitchen".into(), "Dennis".into(), 24.5),
                ("bedroom".into(), "Sabine".into(), 110.0),
                ("bedroom".into(), "Dennis".into(), 0.0)
            ]
        );
        assert_eq!(
            connection.query_row("SELECT count(*) FROM energy_reading", [], |row| row.get::<_, i64>(0))?,
            4
        );
        Ok(())
    }

    #[actix_web::test]
    async fn arbitrary_observation_preserves_json_and_observation_time() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let (tx, mut rx) = event_channel(8, "test");
        let module = ManualObservationModule::new(db.clone(), tx)?;
        let app = test::init_service(App::new().service(module.new_web_service(users()))).await;
        let body = json!({
            "type": "surface_temperature", "name": "bedroom.wall", "value": 17.4, "unit": "°C",
            "context": {"window":"open"}, "timestamp": "2025-02-01T10:00:00Z"
        });
        let response = test::call_service(&app, post(body).to_request()).await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        let event = rx.try_recv().context("missing observation")?;
        assert!(event.heating_total.is_none());
        assert_eq!(event.observation.timestamp, DateTime::from_static_iso("2025-02-01T10:00:00Z"));
        let count: i64 = db.for_reading()?.query_row(
            "SELECT count(*) FROM manual_observation
             WHERE type='surface_temperature' AND name='bedroom.wall' AND value='17.4' AND unit='°C'
             AND json_extract(context,'$.window')='open' AND sender='Alex' AND timestamp_us=?1",
            [event.observation.timestamp.unix_micros()],
            |row| row.get(0),
        )?;
        assert_eq!(count, 1);
        let note = post(json!({"type":"note","value":" Felt cold "}));
        assert_eq!(
            test::call_service(&app, note.to_request()).await.status(),
            StatusCode::NO_CONTENT
        );
        let note = rx.try_recv().context("missing note")?;
        assert_eq!(note.observation.value, " Felt cold ");
        assert!(note.observation.name.is_none());
        Ok(())
    }

    #[actix_web::test]
    async fn first_regular_reading_needs_no_context_and_survives_restart_without_replay() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let now = DateTime::from_static_iso("2026-03-10T12:00:00Z");
        {
            let (tx, mut rx) = event_channel(8, "test");
            let module = ManualObservationModule::new(db.clone(), tx)?;
            let app = test::init_service(App::new().service(module.new_web_service(users()))).await;
            let request = post(json!({"type":"heating", "name":"kitchen", "value":0}));
            let response = now
                .eval_timeshifted(test::call_service(&app, request.to_request()))
                .await;
            assert_eq!(response.status(), StatusCode::NO_CONTENT);
            let total = rx.try_recv()?.heating_total.context("missing total")?;
            assert_eq!(total.value, 0.0);
            assert_eq!(total.timestamp, now);
        }
        let (tx, rx) = event_channel(8, "test");
        let module = ManualObservationModule::new(db, tx)?;
        let status = now.eval_timeshifted(async { module.client().heating_status() }).await?;
        let kitchen = status
            .iter()
            .find(|row| row.name == crate::core::domain::Radiator::Kitchen)
            .context("missing kitchen")?;
        assert_eq!(kitchen.last_value, Some(0.0));
        assert_eq!(kitchen.last_timestamp, Some(now));
        assert!(!kitchen.year_end_required);
        assert!(rx.is_empty());
        Ok(())
    }

    #[actix_web::test]
    async fn legacy_history_requires_explicit_closure_before_reset_and_is_not_replayed() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let (tx, mut rx) = event_channel(8, "test");
        let previous = DateTime::from_static_iso("2025-12-20T12:00:00Z");
        db.for_writing()?.execute_batch(
            "CREATE TABLE energy_reading (id INTEGER PRIMARY KEY, type TEXT, name TEXT, value REAL,
              timestamp_us INTEGER, year_end INTEGER) STRICT;",
        )?;
        db.for_writing()?.execute(
            "INSERT INTO energy_reading(type,name,value,timestamp_us,year_end) VALUES ('heating','bedroom',100,?1,0)",
            [previous.unix_micros()],
        )?;
        let module = ManualObservationModule::new(db.clone(), tx)?;
        let app = test::init_service(App::new().service(module.new_web_service(users()))).await;
        let now = DateTime::from_static_iso("2026-01-03T11:00:00Z");
        let status = authenticated(test::TestRequest::get())
            .uri("/api/observations/heating")
            .to_request();
        let rows: Vec<Value> = now.eval_timeshifted(test::call_and_read_body_json(&app, status)).await;
        assert_eq!(rows.len(), 6);
        for name in [
            "bedroom",
            "bathroom",
            "kitchen",
            "living_room_big",
            "living_room_small",
            "room_of_requirements",
        ] {
            let row = rows.iter().find(|r| r["name"] == name).context("missing radiator")?;
            assert_eq!(row["year_end_required"], name == "bedroom");
            if name == "bedroom" {
                assert_eq!(row["year_end_year"], 2025);
                assert_eq!(row["last_value"], 100.0);
            }
        }
        for (value, year_end, expected) in [
            (110, false, 400),
            (99, true, 400),
            (110, true, 204),
            (110, true, 400),
            (4, false, 204),
            (3, false, 400),
        ] {
            let request = post(json!({
                "type":"heating", "name":"bedroom",  "value":value,
                "context":{"year_end":year_end}
            }))
            .to_request();
            let res = now.eval_timeshifted(test::call_service(&app, request)).await;
            assert_eq!(res.status().as_u16(), expected);
        }
        let end = DateTime::end_of_year(2025).context("year end")?;
        for (raw, total, timestamp) in [(110, 110.0, end), (4, 114.0, now)] {
            let event = rx.try_recv().context("missing reading")?;
            assert_eq!(event.observation.timestamp, now);
            assert_eq!(event.observation.value, raw);
            let heating = event.heating_total.context("missing total")?;
            assert_eq!(heating.timestamp, timestamp);
            assert_eq!(heating.value, total);
        }
        let counts: (i64, i64, i64) = db.for_reading()?.query_row(
            "SELECT (SELECT count(*) FROM manual_observation), count(*),
                    max(timestamp_us) FILTER (WHERE year_end) FROM energy_reading",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        assert_eq!(counts, (2, 3, end.unix_micros()));
        Ok(())
    }

    #[actix_web::test]
    async fn invalid_input_and_failed_energy_write_leave_no_observations_or_events() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let (tx, rx) = event_channel(8, "test");
        let module = ManualObservationModule::new(db.clone(), tx)?;
        let app = test::init_service(App::new().service(module.new_web_service(users()))).await;
        let reading = json!({"type":"heating","name":"kitchen","value":0});
        for (key, value) in [
            ("name", json!("Küche")),
            ("value", json!(-1)),
            ("value", json!("0")),
            ("value", Value::Null),
            ("sender", json!("Sabine")),
            ("context", json!({"year_end":"false"})),
            ("context", json!({"year_end":true})),
        ] {
            let mut invalid = reading.clone();
            invalid[key] = value;
            assert_eq!(
                test::call_service(&app, post(invalid).to_request()).await.status(),
                StatusCode::BAD_REQUEST
            );
        }
        db.for_writing()?.execute_batch(
            "CREATE TRIGGER reject_reading BEFORE INSERT ON energy_reading BEGIN SELECT RAISE(ABORT,'test'); END;",
        )?;
        assert_eq!(
            test::call_service(&app, post(reading).to_request()).await.status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        let count: i64 = db
            .for_reading()?
            .query_row("SELECT count(*) FROM manual_observation", [], |r| r.get(0))?;
        assert_eq!(count, 0);
        assert!(rx.is_empty());
        Ok(())
    }
}
