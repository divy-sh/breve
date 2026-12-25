use crate::core::models::{controller as models_ctrl, models::Model, service::DownloadResult};
use dioxus::prelude::*;
use std::collections::{HashMap, HashSet};
use tokio::sync::watch;

#[derive(Clone, Debug)]
pub enum DownloadCommand {
    Start { model_name: String, resume: bool },
}

#[derive(Clone, Copy, PartialEq)]
pub struct UseModel {
    pub available: Signal<Vec<(String, Model)>>,
    pub downloaded: Signal<Vec<String>>,
    pub default_model: Signal<String>,
    pub downloading: Signal<HashMap<String, f64>>,
    pub paused: Signal<HashSet<String>>,
    pub pause_requested: Signal<HashSet<String>>,
    pub download_controls: Signal<HashMap<String, watch::Sender<bool>>>,
    pub selecting: Signal<Option<String>>,
    pub deleting: Signal<Option<String>>,
    pub error: Signal<Option<String>>,
}

impl UseModel {
    pub fn available(&self) -> Vec<(String, Model)> {
        (self.available)()
    }

    pub fn is_downloaded(&self, name: &str) -> bool {
        (self.downloaded)().contains(&name.to_string())
    }

    pub fn is_default(&self, name: &str) -> bool {
        (self.default_model)() == name
    }

    pub fn progress(&self, name: &str) -> Option<f64> {
        (self.downloading)().get(name).copied()
    }

    pub fn is_paused(&self, name: &str) -> bool {
        (self.paused)().contains(name)
    }

    pub fn is_pausing(&self, name: &str) -> bool {
        (self.pause_requested)().contains(name)
    }

    pub fn is_selecting(&self, name: &str) -> bool {
        (self.selecting)().as_deref() == Some(name)
    }

    pub fn is_deleting(&self, name: &str) -> bool {
        (self.deleting)().as_deref() == Some(name)
    }

    pub fn select_model(&self, name: String, on_success: Option<EventHandler<()>>) {
        let mut selecting = self.selecting;
        let mut default_model = self.default_model;

        spawn(async move {
            selecting.set(Some(name.clone()));
            let result =
                tokio::task::spawn_blocking(move || models_ctrl::set_default_model(name)).await;
            selecting.set(None);

            if matches!(result, Ok(Ok(()))) {
                default_model.set(models_ctrl::get_default_model());
                if let Some(handler) = on_success {
                    handler.call(());
                }
            }
        });
    }

    pub fn pause_download(&self, name: &str) {
        if let Some(control) = (self.download_controls)().get(name).cloned() {
            let mut pause_requested = self.pause_requested;
            pause_requested.write().insert(name.to_string());
            if control.send(true).is_err() {
                pause_requested.write().remove(name);
                let mut error = self.error;
                error.set(Some(format!("Could not pause download for {name}.")));
            }
        }
    }

    pub async fn run_download(&self, name: String, resume: bool) {
        let mut downloading = self.downloading;
        let mut paused = self.paused;
        let mut pause_requested = self.pause_requested;
        let mut download_controls = self.download_controls;
        let mut downloaded = self.downloaded;
        let mut error = self.error;

        if !resume {
            downloading.write().insert(name.clone(), 0.0);
        }
        paused.write().remove(&name);
        pause_requested.write().remove(&name);
        error.set(None);

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<f64>();
        let (control, pause_receiver) = watch::channel(false);
        download_controls
            .write()
            .insert(name.clone(), control.clone());

        let handle = models_ctrl::download_model(name.clone(), pause_receiver, move |pct| {
            let _ = tx.send(pct);
        });
        tokio::pin!(handle);
        let result = loop {
            tokio::select! {
                result = &mut handle => break result,
                Some(pct) = rx.recv() => {
                    downloading.write().insert(name.clone(), pct);
                }
            }
        };

        download_controls.write().remove(&name);

        match result {
            Ok(DownloadResult::Complete) => {
                downloading.write().remove(&name);
                paused.write().remove(&name);
                pause_requested.write().remove(&name);
                downloaded.set(models_ctrl::list_downloaded_models());
            }
            Ok(DownloadResult::Paused) => {
                pause_requested.write().remove(&name);
                paused.write().insert(name);
            }
            Err(message) => {
                downloading.write().remove(&name);
                paused.write().remove(&name);
                pause_requested.write().remove(&name);
                error.set(Some(message));
            }
        }
    }

    pub fn delete_model(&self, name: String, on_deleted: EventHandler<()>) {
        let mut deleting = self.deleting;
        let mut downloaded = self.downloaded;
        let mut default_model = self.default_model;
        let mut error = self.error;
        let was_default = self.is_default(&name);

        spawn(async move {
            deleting.set(Some(name.clone()));
            error.set(None);

            let result = tokio::task::spawn_blocking(move || models_ctrl::delete_model(name)).await;
            deleting.set(None);

            match result {
                Ok(Ok(())) => {
                    downloaded.set(models_ctrl::list_downloaded_models());
                    default_model.set(models_ctrl::get_default_model());
                    if was_default {
                        on_deleted.call(());
                    }
                }
                Ok(Err(message)) => error.set(Some(message)),
                Err(join_error) => error.set(Some(format!("Failed to delete model: {join_error}"))),
            }
        });
    }
}

pub fn use_model_state() -> UseModel {
    let available = use_signal(|| {
        let mut models: Vec<(String, Model)> = models_ctrl::get_available_models()
            .iter()
            .map(|(name, model)| (name.clone(), model.clone()))
            .collect();
        models.sort_by(|a, b| a.1.size.partial_cmp(&b.1.size).unwrap());
        models
    });

    let downloaded = use_signal(models_ctrl::list_downloaded_models);
    let default_model = use_signal(models_ctrl::get_default_model);
    let downloading = use_signal(HashMap::new);
    let paused = use_signal(HashSet::new);
    let pause_requested = use_signal(HashSet::new);
    let download_controls = use_signal(HashMap::new);
    let selecting = use_signal(|| None);
    let deleting = use_signal(|| None);
    let error = use_signal(|| None);

    UseModel {
        available,
        downloaded,
        default_model,
        downloading,
        paused,
        pause_requested,
        download_controls,
        selecting,
        deleting,
        error,
    }
}

pub fn use_model() -> UseModel {
    use_context::<UseModel>()
}
