use anyhow::{Context, Result};
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, RANGE};
use reqwest::{Client, Response, StatusCode};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use tokio::sync::watch;

pub const SET: &str = "SET";
pub const UNSET: &str = "UNSET";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadResult {
    Complete,
    Paused,
}

fn partial_path(dest_path: &Path) -> PathBuf {
    let mut path = dest_path.as_os_str().to_owned();
    path.push(".part");
    PathBuf::from(path)
}

fn content_range(response: &Response) -> Option<(u64, Option<u64>)> {
    let value = response.headers().get(CONTENT_RANGE)?.to_str().ok()?;
    let (range, total) = value.strip_prefix("bytes ")?.split_once('/')?;
    let (start, _) = range.split_once('-')?;
    Some((start.parse().ok()?, total.parse().ok()))
}

/// Downloads `model_name` from `model_url`'s Hugging Face repo to
/// `model_path`, calling `on_progress` with a 0..=100 percentage as the
/// download proceeds.
///
/// A set `pause_requested` flag stops the transfer while retaining a partial
/// file that a later call can resume.
pub async fn fetch_model(
    model_url: &str,
    model_name: &str,
    model_path: &str,
    pause_requested: watch::Receiver<bool>,
    on_progress: impl FnMut(f64),
) -> Result<DownloadResult> {
    let raw_url = format!(
        "https://huggingface.co/{}/resolve/main/{}",
        model_url, model_name
    );
    fetch_url(&raw_url, model_path, pause_requested, on_progress).await
}

async fn fetch_url(
    raw_url: &str,
    model_path: &str,
    mut pause_requested: watch::Receiver<bool>,
    mut on_progress: impl FnMut(f64),
) -> Result<DownloadResult> {
    let dest_path = Path::new(&model_path);
    if dest_path.exists() {
        return Ok(DownloadResult::Complete);
    }
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).context("failed to create model_path directory")?;
    }

    let client = Client::builder()
        .user_agent("breve-model-fetcher/0.1")
        .build()
        .context("failed to build HTTP client")?;

    let partial = partial_path(dest_path);
    let mut offset = match fs::metadata(&partial) {
        Ok(metadata) => metadata.len(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
        Err(error) => return Err(error).context("failed to inspect partial model file"),
    };
    let mut request = client.get(raw_url);
    if offset > 0 {
        request = request.header(RANGE, format!("bytes={offset}-"));
    }
    let mut resp = tokio::select! {
        result = request.send() => {
            result.context("failed to send download request")?
        }
        _ = pause_requested.changed() => return Ok(DownloadResult::Paused),
    };

    if !resp.status().is_success() {
        anyhow::bail!("download request failed with status {}", resp.status());
    }

    let range_info = if resp.status() == StatusCode::PARTIAL_CONTENT {
        let (start, total) = content_range(&resp)
            .context("download response has an invalid Content-Range header")?;
        if start != offset {
            anyhow::bail!("download resumed at byte {start}, expected byte {offset}");
        }
        Some(total)
    } else {
        if offset > 0 {
            offset = 0;
        }
        None
    };
    let total_size = range_info.flatten().or_else(|| {
        resp.headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
            .map(|length| length + offset)
    });

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(offset > 0)
        .truncate(offset == 0)
        .open(&partial)
        .context("failed to open partial model file")?;
    let mut downloaded = offset;

    loop {
        if total_size == Some(downloaded) {
            break;
        }
        if *pause_requested.borrow() {
            file.sync_data()
                .context("failed to save partial model file")?;
            return Ok(DownloadResult::Paused);
        }
        let chunk = tokio::select! {
            result = resp.chunk() => {
                result.context("failed to read from response stream")?
            }
            changed = pause_requested.changed() => {
                if changed.is_err() || *pause_requested.borrow() {
                    file.sync_data()
                        .context("failed to save partial model file")?;
                    return Ok(DownloadResult::Paused);
                }
                continue;
            }
        };
        let Some(chunk) = chunk else {
            break;
        };
        file.write_all(&chunk)
            .context("failed to write to partial model file")?;
        downloaded += chunk.len() as u64;

        // Report progress if total_size known, else emit bytes downloaded as fallback (as percentage 0..100 scaled)
        if let Some(total) = total_size {
            let pct = (downloaded as f64 / total as f64) * 100.0;
            on_progress(pct);
        } else {
            // Without total, emit increasing values capped to 100 by using a heuristic
            let pct = (downloaded as f64 / (1024.0 * 1024.0 * 1024.0)) * 100.0; // assume up to 1GB
            on_progress(pct.min(99.9));
        }
    }

    file.sync_all()
        .context("failed to finish writing the model file")?;
    drop(file);

    fs::rename(&partial, dest_path).context("failed to move downloaded model to model_path")?;

    // Final progress report
    on_progress(100.0);
    Ok(DownloadResult::Complete)
}

#[cfg(test)]
mod tests {
    use super::{fetch_url, DownloadResult};
    use std::{
        fs,
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        thread,
    };

    fn read_request(stream: &TcpStream) -> String {
        let mut reader = BufReader::new(stream);
        let mut request = String::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" || line.is_empty() {
                break;
            }
            request.push_str(&line);
        }
        request
    }

    fn write_response(stream: &mut TcpStream, headers: &str, body: &[u8]) {
        stream
            .write_all(format!("{headers}\r\n").as_bytes())
            .unwrap();
        stream.write_all(body).unwrap();
    }

    #[tokio::test]
    async fn paused_download_resumes_while_waiting_for_network_data() {
        let bytes: Vec<u8> = (0..16 * 1024).map(|index| (index % 251) as u8).collect();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server_bytes = bytes.clone();
        let server = thread::spawn(move || {
            let (mut first, _) = listener.accept().unwrap();
            read_request(&first);
            write_response(
                &mut first,
                &format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: keep-alive\r\n",
                    server_bytes.len()
                ),
                &server_bytes[..server_bytes.len() / 2],
            );
            let mut buffer = [0u8; 1];
            let _ = first.read(&mut buffer);

            let (mut resumed, _) = listener.accept().unwrap();
            let request = read_request(&resumed);
            let offset = request
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(": ")?;
                    name.eq_ignore_ascii_case("range").then(|| {
                        value
                            .strip_prefix("bytes=")?
                            .split_once('-')?
                            .0
                            .parse::<usize>()
                            .ok()
                    })?
                })
                .unwrap();
            assert!(offset < server_bytes.len());
            write_response(
                &mut resumed,
                &format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n",
                    server_bytes.len() - offset,
                    offset,
                    server_bytes.len() - 1,
                    server_bytes.len()
                ),
                &server_bytes[offset..],
            );
        });

        let temp_dir =
            std::env::temp_dir().join(format!("breve-download-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).unwrap();
        let destination = temp_dir.join("model.gguf");
        let destination = destination.to_string_lossy().to_string();
        let (pause_sender, pause_receiver) = tokio::sync::watch::channel(false);
        let (progress_sender, progress_receiver) = tokio::sync::oneshot::channel();
        let pause_task = tokio::spawn(async move {
            let _ = progress_receiver.await;
            pause_sender.send(true).unwrap();
        });
        let mut progress_sender = Some(progress_sender);
        let first_result = fetch_url(
            &format!("http://{address}/model"),
            &destination,
            pause_receiver,
            move |_| {
                if let Some(sender) = progress_sender.take() {
                    let _ = sender.send(());
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(first_result, DownloadResult::Paused);
        pause_task.await.unwrap();
        let partial_size = fs::metadata(format!("{destination}.part")).unwrap().len();
        assert!(partial_size > 0 && partial_size < bytes.len() as u64);

        let (_pause_sender, pause_receiver) = tokio::sync::watch::channel(false);
        let resumed_result = fetch_url(
            &format!("http://{address}/model"),
            &destination,
            pause_receiver,
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(resumed_result, DownloadResult::Complete);
        assert_eq!(fs::read(&destination).unwrap(), bytes);
        server.join().unwrap();
        fs::remove_dir_all(temp_dir).unwrap();
    }
}
