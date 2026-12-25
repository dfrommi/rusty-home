use super::metrics::{CommandTargetSystem, record_command_execution};
use crate::{
    command::{DisplayContent, DisplayNotification},
    core::time::Duration,
    settings::EpaperSettings,
};
use anyhow::{Context, ensure};
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use reqwest::multipart::{Form, Part};
use reqwest_middleware::ClientWithMiddleware;
use resvg::{tiny_skia, usvg};

pub struct EpaperCommandExecutor {
    client: ClientWithMiddleware,
    upload_url: String,
}

impl EpaperCommandExecutor {
    pub fn new(settings: &EpaperSettings) -> anyhow::Result<Self> {
        Ok(Self {
            client: infrastructure::HttpClientConfig::new(None).new_tracing_client()?,
            upload_url: format!("{}/imgupload", settings.url.trim_end_matches('/')),
        })
    }

    pub async fn show(&self, mac: &'static str, command: &DisplayNotification) -> anyhow::Result<()> {
        let ttl = upload_ttl(command.checkin_interval.as_ref())?;
        let image = render(command.content)?;
        let file = Part::bytes(image).file_name("display.jpg").mime_str("image/jpeg")?;
        let form = Form::new()
            .text("mac", mac)
            .text("dither", "0")
            .text("ttl", ttl.to_string())
            .part("file", file);
        let response = self
            .client
            .post(&self.upload_url)
            .multipart(form)
            .send()
            .await?
            .error_for_status()?;
        ensure!(
            response.text().await?.trim() == "Ok, saved",
            "OpenEPaperLink did not acknowledge the upload"
        );
        record_command_execution(CommandTargetSystem::OpenEpaperLink, mac);
        Ok(())
    }
}

fn upload_ttl(interval: Option<&Duration>) -> anyhow::Result<u16> {
    let Some(interval) = interval else { return Ok(0) };
    let seconds = interval.as_secs();
    ensure!(
        (1..=0x7fff).contains(&seconds) && interval.as_millis() == seconds * 1000,
        "OpenEPaperLink requires 1..=32767 whole seconds"
    );
    // High bit selects seconds after delivery, rather than minutes counted down in the queue.
    Ok(0x8000 | seconds as u16)
}

const WIDTH: u16 = 296;
const HEIGHT: u16 = 152;

fn render(content: DisplayContent) -> anyhow::Result<Vec<u8>> {
    let mut canvas = tiny_skia::Pixmap::new(WIDTH.into(), HEIGHT.into()).context("Invalid display dimensions")?;
    canvas.fill(tiny_skia::Color::WHITE);
    match content {
        DisplayContent::Blank => (),
        DisplayContent::VacationCountdown { days } => {
            let (value, unit, size, baseline) = match days {
                0 => ("Heute".to_owned(), "", 46, 99),
                1 => ("1".to_owned(), "Tag", 88, 108),
                2..=99 => (days.to_string(), "Tage", 88, 108),
                _ => {
                    let value = days.to_string();
                    let size = 240 / value.len();
                    (value, "Tage", size, 76 + size * 3 / 8)
                }
            };
            let svg = include_str!("vacation-296x152.svg")
                .replace("{{value}}", &value)
                .replace("{{unit}}", unit)
                .replace("{{size}}", &size.to_string())
                .replace("{{baseline}}", &baseline.to_string());
            let font = usvg::FontdbResolver::new(|| {
                let mut db = usvg::fontdb::Database::new();
                db.load_font_data(ttf_noto_sans::BOLD.to_vec());
                db
            });
            let resolvers = usvg::Resolvers {
                font: &font,
                ..Default::default()
            };
            let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers)?;
            resvg::render(&tree, tiny_skia::Transform::identity(), &mut canvas.as_mut());
        }
    }
    let rgb: Vec<u8> = canvas
        .pixels()
        .iter()
        .flat_map(|p| {
            if p.green() >= 128 {
                [255, 255, 255]
            } else if p.red() >= 128 {
                [255, 0, 0]
            } else {
                [0, 0, 0]
            }
        })
        .collect();
    let mut jpeg = Vec::new();
    let mut encoder = Encoder::new(&mut jpeg, 100);
    encoder.set_sampling_factor(SamplingFactor::F_1_1);
    encoder.encode(&rgb, WIDTH, HEIGHT, ColorType::Rgb)?;
    Ok(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{command::Display, t};

    #[test]
    fn seconds_mode_does_not_wrap_or_round() -> anyhow::Result<()> {
        assert_eq!(upload_ttl(None)?, 0);
        assert_eq!(upload_ttl(Some(&t!(30 seconds)))?, 32798);
        assert_eq!(upload_ttl(Some(&Duration::seconds(32767)))?, 65535);
        for invalid in [Duration::zero(), Duration::millis(1500), Duration::seconds(32768)] {
            assert!(upload_ttl(Some(&invalid)).is_err());
        }
        Ok(())
    }

    #[test]
    fn countdown_renders_distinct_text_in_a_native_size_baseline_jpeg() -> anyhow::Result<()> {
        let mut images = std::collections::HashSet::new();
        images.insert(render(DisplayContent::Blank)?);
        for days in [0, 1, 7, 8, 123, 1234] {
            let jpeg = render(DisplayContent::VacationCountdown { days })?;
            // Baseline frame, 8 bits per channel, 152 high by 296 wide.
            assert!(
                jpeg.windows(9)
                    .any(|bytes| bytes == [0xff, 0xc0, 0, 17, 8, 0, 152, 1, 40])
            );
            assert!(images.insert(jpeg));
        }
        Ok(())
    }

    #[tokio::test]
    async fn only_acknowledged_multipart_uploads_succeed() -> anyhow::Result<()> {
        let mut server = mockito::Server::new_async().await;
        let settings = EpaperSettings { url: server.url() };
        let executor = EpaperCommandExecutor::new(&settings)?;
        let command = DisplayNotification {
            display: Display::Vacation,
            content: DisplayContent::VacationCountdown { days: 7 },
            checkin_interval: Some(t!(30 seconds)),
        };
        for (status, reply, success) in [
            (200, "Ok, saved", true),
            (200, "unknown tag", false),
            (503, "Ok, saved", false),
        ] {
            let mock = server
                .mock("POST", "/imgupload")
                .match_request(|request| {
                    let Ok(bytes) = request.body() else {
                        return false;
                    };
                    let body = String::from_utf8_lossy(bytes);
                    body.contains("name=\"mac\"\r\n\r\n00000272B8D43E11")
                        && body.contains("name=\"ttl\"\r\n\r\n32798")
                        && body.contains("name=\"dither\"\r\n\r\n0")
                        && body.contains("name=\"file\"")
                        && bytes.windows(3).any(|p| p == [0xff, 0xd8, 0xff])
                })
                .with_status(status)
                .with_body(reply)
                .create_async()
                .await;
            assert_eq!(executor.show("00000272B8D43E11", &command).await.is_ok(), success);
            mock.assert_async().await;
            mock.remove_async().await;
        }
        Ok(())
    }
}
