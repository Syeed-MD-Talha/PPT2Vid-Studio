//! Local-only provider fixture. It decodes real PNG pixels, never uses real credentials.
use crate::ai_settings::AiSettings;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};
pub struct MockVision {
    pub config: AiSettings,
    pub requests: Arc<Mutex<Vec<Value>>>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}
impl MockVision {
    pub fn start(read_images: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let config = AiSettings {
            provider: "custom".into(),
            base_url: format!(
                "http://127.0.0.1:{}/v1",
                listener.local_addr().unwrap().port()
            ),
            model: "mock-vision-model".into(),
            upload_consent: true,
            ..Default::default()
        };
        keyring::Entry::new("PPT2Vid Studio", &config.key_slot())
            .unwrap()
            .set_password("temporary-mock-vision-key")
            .unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let thread = thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                let (mut stream, _) = match listener.accept() {
                    Ok(s) => s,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    Err(e) => panic!("mock listener: {e}"),
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                let mut data = Vec::new();
                let mut chunk = [0; 8192];
                let (header_end, length) = loop {
                    let count = stream.read(&mut chunk).unwrap();
                    assert!(count > 0);
                    data.extend_from_slice(&chunk[..count]);
                    if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let header = String::from_utf8_lossy(&data[..end]).to_ascii_lowercase();
                        assert!(header.starts_with("post /v1/chat/completions "));
                        assert!(header.contains("authorization: bearer temporary-mock-vision-key"));
                        let len = header
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length:"))
                            .unwrap()
                            .trim()
                            .parse::<usize>()
                            .unwrap();
                        break (end + 4, len);
                    }
                    assert!(data.len() < 20000);
                };
                assert!(length < 20_000_000);
                while data.len() < header_end + length {
                    let count = stream.read(&mut chunk).unwrap();
                    assert!(count > 0);
                    data.extend_from_slice(&chunk[..count]);
                }
                let body: Value =
                    serde_json::from_slice(&data[header_end..header_end + length]).unwrap();
                let parts = body["messages"][1]["content"].as_array().unwrap();
                let image = parts.iter().find(|p| p["type"] == "image_url").map(|part| {
                    let png = STANDARD
                        .decode(
                            part["image_url"]["url"]
                                .as_str()
                                .unwrap()
                                .strip_prefix("data:image/png;base64,")
                                .unwrap(),
                        )
                        .unwrap();
                    image::load_from_memory(&png).unwrap().to_rgb8()
                });
                let prompt = parts.iter().find(|p| p["type"] == "text").unwrap()["text"]
                    .as_str()
                    .unwrap();
                let content = if prompt.starts_with("Read the six digits") {
                    if read_images {
                        let image = image.as_ref().expect("Vision probe needs an actual image");
                        let digits = [
                            "111101101101111",
                            "010110010010111",
                            "111001111100111",
                            "111001111001111",
                            "101101111001001",
                            "111100111001111",
                            "111100111101111",
                            "111001010010010",
                            "111101111101111",
                            "111101111001111",
                        ];
                        (0..6)
                            .map(|i| {
                                let mut pixels = String::new();
                                for y in 0..5 {
                                    for x in 0..3 {
                                        pixels.push(
                                            if image.get_pixel(
                                                20 + i * 72 + x * 18 + 9,
                                                20 + y * 18 + 9,
                                            )[0] < 128
                                            {
                                                '1'
                                            } else {
                                                '0'
                                            },
                                        );
                                    }
                                }
                                char::from(
                                    b'0' + digits.iter().position(|d| *d == pixels).unwrap() as u8,
                                )
                            })
                            .collect::<String>()
                    } else {
                        "I cannot see images.".into()
                    }
                } else {
                    assert!(prompt.contains("OUTPUT_JSON_SCHEMA"));
                    json!({"segments":[{"text":"This slide presents a visual workflow.","needs_review":false}],"review_warnings":[]}).to_string()
                };
                log.lock().unwrap().push(body);
                let response =
                    json!({"choices":[{"finish_reason":"stop","message":{"content":content}}]})
                        .to_string();
                write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",response.len(),response).unwrap();
            }
        });
        Self {
            config,
            requests,
            stop,
            thread: Some(thread),
        }
    }
}
impl Drop for MockVision {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = keyring::Entry::new("PPT2Vid Studio", &self.config.key_slot())
            .unwrap()
            .delete_credential();
        if let Some(t) = self.thread.take() {
            let result = t.join();
            if !thread::panicking() {
                assert!(result.is_ok(), "Mock server thread failed");
            }
        }
    }
}
#[test]
#[ignore = "uses a localhost provider and a temporary Windows credential"]
fn vision_gate_accepts_image_reader_and_rejects_text_only_provider() {
    for reads_images in [true, false] {
        let mock = MockVision::start(reads_images);
        let root = std::env::temp_dir().join(format!("ppt2vid-gate-{}", uuid::Uuid::new_v4()));
        crate::ai_settings::save(&root, mock.config.clone(), "").unwrap();
        assert!(crate::ai_settings::ready(&root).is_err());
        let tested = crate::ai_settings::verify(&root);
        if reads_images {
            assert!(tested.unwrap().vision_verified);
            assert!(crate::ai_settings::ready(&root).is_ok());
            let mut changed = mock.config.clone();
            changed.model = "changed-model".into();
            assert!(
                !crate::ai_settings::save(&root, changed, "")
                    .unwrap()
                    .vision_verified
            );
            assert!(crate::ai_settings::ready(&root).is_err());
        } else {
            assert!(tested.unwrap_err().to_string().contains("VISION_REQUIRED"));
        }
        assert_eq!(mock.requests.lock().unwrap().len(), 1);
    }
}
