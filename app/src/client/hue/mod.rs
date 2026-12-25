use crate::settings::HueSettings;
use anyhow::{Context, ensure};
use eventsource_stream::Eventsource;
use futures::{StreamExt, stream::BoxStream};
use reqwest::{
    Client,
    header::{HeaderMap, HeaderValue},
};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct HueClient {
    http: Client,
    url: String,
}

impl HueClient {
    pub fn new(settings: &HueSettings) -> anyhow::Result<Self> {
        let builder = Client::builder()
            .https_only(true)
            // The local bridge certificate identifies the bridge ID, not its LAN address.
            .tls_danger_accept_invalid_certs(true);
        Self::build(settings, builder)
    }

    fn build(settings: &HueSettings, builder: reqwest::ClientBuilder) -> anyhow::Result<Self> {
        let mut key = HeaderValue::from_str(&settings.key)?;
        key.set_sensitive(true);
        let mut headers = HeaderMap::new();
        headers.insert("hue-application-key", key);
        let http = builder
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(TIMEOUT)
            .tcp_keepalive(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            http,
            url: settings.url.trim_end_matches('/').to_owned(),
        })
    }

    pub async fn set_light_power(&self, id: &str, on: bool) -> anyhow::Result<()> {
        let response = self
            .http
            .put(format!("{}/clip/v2/resource/light/{id}", self.url))
            .timeout(TIMEOUT)
            .json(&json!({"on":{"on":on}}))
            .send()
            .await?;
        let _: Vec<serde_json::Value> = data(response).await?;
        Ok(())
    }

    pub fn subscribe(&self) -> HueEvents {
        HueEvents {
            client: self.clone(),
            stream: None,
        }
    }

    async fn connect(&self) -> anyhow::Result<(EventStream, Vec<Resource>)> {
        // Subscribe first so changes during the snapshot are buffered by the connection.
        let request = self
            .http
            .get(format!("{}/eventstream/clip/v2", self.url))
            .header("accept", "text/event-stream");
        let response = tokio::time::timeout(TIMEOUT, request.send())
            .await??
            .error_for_status()?;
        ensure!(
            response
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with("text/event-stream")),
            "Expected Hue event stream"
        );
        let stream = response
            .bytes_stream()
            .eventsource()
            .map(|event| Ok(event?.data))
            .boxed();
        let response = self
            .http
            .get(format!("{}/clip/v2/resource/light", self.url))
            .timeout(TIMEOUT)
            .send()
            .await?;
        Ok((stream, data(response).await?))
    }
}

async fn data<T: serde::de::DeserializeOwned>(response: reqwest::Response) -> anyhow::Result<Vec<T>> {
    #[derive(Deserialize)]
    struct Response<T> {
        errors: Vec<serde_json::Value>,
        data: Vec<T>,
    }
    let body = response.error_for_status()?.json::<Response<T>>().await?;
    ensure!(body.errors.is_empty(), "Hue bridge errors: {:?}", body.errors);
    Ok(body.data)
}

type EventStream = BoxStream<'static, anyhow::Result<String>>;

pub struct HueEvents {
    client: HueClient,
    stream: Option<EventStream>,
}

impl HueEvents {
    pub async fn recv(&mut self) -> Vec<Resource> {
        loop {
            match self.next_batch().await {
                Ok(batch) => return batch,
                Err(error) => {
                    tracing::warn!(?error, "Hue stream disconnected; reconnecting in 5 seconds");
                    self.stream = None;
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            }
        }
    }

    async fn next_batch(&mut self) -> anyhow::Result<Vec<Resource>> {
        let Some(stream) = &mut self.stream else {
            let (stream, lights) = self.client.connect().await?;
            self.stream = Some(stream);
            return Ok(lights);
        };
        let payload = stream.next().await.context("Hue stream ended")??;
        #[derive(Deserialize)]
        struct Event {
            r#type: String,
            data: Vec<Resource>,
        }
        let events: Vec<Event> = serde_json::from_str(&payload)?;
        Ok(events
            .into_iter()
            .filter(|e| e.r#type == "update")
            .flat_map(|e| e.data)
            .collect())
    }
}

#[derive(Deserialize, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Resource {
    Light {
        id: String,
        on: Option<Power>,
    },
    Button {
        id: String,
        button: Option<Button>,
    },
    #[serde(other)]
    Other,
}
#[derive(Deserialize, Debug)]
pub struct Power {
    pub on: bool,
}
#[derive(Deserialize, Debug)]
pub struct Button {
    pub button_report: Option<ButtonReport>,
    pub last_event: Option<String>,
}
#[derive(Deserialize, Debug)]
pub struct ButtonReport {
    pub event: String,
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn client(server: &mockito::Server) -> HueClient {
        HueClient::build(
            &HueSettings {
                url: server.url(),
                key: "test-key".into(),
            },
            Client::builder(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn sends_light_power_and_checks_bridge_errors_even_on_http_success() {
        let mut server = mockito::Server::new_async().await;
        let hue = client(&server);
        for (on, errors) in [
            (true, json!([])),
            (false, json!([])),
            (true, json!([{"description":"unavailable"}])),
        ] {
            let request = server
                .mock("PUT", "/clip/v2/resource/light/go")
                .match_header("hue-application-key", "test-key")
                .match_body(mockito::Matcher::Json(json!({"on":{"on":on}})))
                .with_body(json!({"data":[],"errors":errors}).to_string())
                .create_async()
                .await;
            assert_eq!(hue.set_light_power("go", on).await.is_ok(), errors == json!([]));
            request.assert_async().await;
            request.remove_async().await;
        }
    }

    #[tokio::test]
    async fn snapshots_only_lights_once_per_connection_and_reads_batched_updates() {
        let mut server = mockito::Server::new_async().await;
        let updates = json!([
            {"type":"update","data":[
                {"type":"light","id":"go","on":{"on":true}},
                {"type":"button","id":"off","button":{"last_event":"repeat"}}
            ]},
            {"type":"delete","data":[{"type":"light","id":"old"}]}
        ]);
        let sse = server
            .mock("GET", "/eventstream/clip/v2")
            .match_header("accept", "text/event-stream")
            .match_header("hue-application-key", "test-key")
            .with_header("content-type", "text/event-stream; charset=utf-8")
            .with_body(format!(": hi\n\nid: 1\ndata: {updates}\n\n"))
            .expect(2)
            .create_async()
            .await;
        let snapshot = server
            .mock("GET", "/clip/v2/resource/light")
            .match_header("hue-application-key", "test-key")
            .with_body(r#"{"errors":[],"data":[{"type":"light","id":"go","on":{"on":false}}]}"#)
            .expect(2)
            .create_async()
            .await;
        let mut events = client(&server).subscribe();
        for _ in 0..2 {
            assert!(matches!(
                events.next_batch().await.unwrap().as_slice(),
                [Resource::Light {
                    on: Some(Power { on: false }),
                    ..
                }]
            ));
            assert!(matches!(
                events.next_batch().await.unwrap().as_slice(),
                [
                    Resource::Light {
                        on: Some(Power { on: true }),
                        ..
                    },
                    Resource::Button { .. }
                ]
            ));
            assert!(events.next_batch().await.is_err());
            events.stream = None;
        }
        sse.assert_async().await;
        snapshot.assert_async().await;
    }

    #[tokio::test]
    #[ignore = "requires paired local Hue bridge"]
    async fn live_hue_snapshot() -> anyhow::Result<()> {
        let config = config::Config::builder()
            .add_source(config::File::with_name("../config.toml"))
            .build()?;
        let hue = HueClient::new(&config.get("hue")?)?;
        let (_stream, lights) = hue.connect().await?;
        assert!(
            lights
                .iter()
                .any(|r| matches!(r,Resource::Light{id,on:Some(_)} if id=="6ea78f0d-1ecf-4b15-aba6-e595e1611861"))
        );
        Ok(())
    }
}
