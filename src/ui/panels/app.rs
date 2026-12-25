use dioxus::prelude::*;
use futures_util::StreamExt;

use crate::core::models::controller as models_ctrl;
use crate::ui::components::dialog::{DialogBody, DialogHeader, DialogTitle};
use crate::ui::composables::use_conversation::use_conversation;
use crate::ui::composables::use_model::{use_model_state, DownloadCommand};
use crate::ui::panels::{home::Home, model_picker::ModelPicker};

#[component]
pub fn App(theme: Signal<bool>) -> Element {
    let model_state = use_model_state();
    let _download_runner = use_coroutine({
        let model_state = model_state;
        move |mut commands: UnboundedReceiver<DownloadCommand>| async move {
            while let Some(command) = commands.next().await {
                match command {
                    DownloadCommand::Start { model_name, resume } => {
                        let model_state = model_state;
                        spawn(async move {
                            model_state.run_download(model_name, resume).await;
                        });
                    }
                }
            }
        }
    });
    use_context_provider(|| model_state);
    let mut model_ready = use_signal(|| models_ctrl::get_model_status() == "SET");
    let conversation_composable = use_conversation();

    rsx! {
        main { class: "h-screen w-screen overflow-hidden flex flex-col",
            if model_ready() {
                Home {
                    conversation_composable,
                    theme,
                    on_model_deleted: move |_| model_ready.set(false),
                }
            } else {
                div { class: "flex flex-1 min-h-0 flex-col p-4",
                    DialogHeader {
                        DialogTitle { "Select a Model" }
                    }
                    DialogBody { class: "flex-1 min-h-0 overflow-hidden",
                        ModelPicker {
                            on_model_selected: move |_| model_ready.set(true),
                            on_model_deleted: move |_| {},
                        }
                    }
                }
            }
        }
    }
}
