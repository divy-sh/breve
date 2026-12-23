use dioxus::prelude::*;

use crate::core::models::controller as models_ctrl;
use crate::ui::components::dialog::{DialogBody, DialogHeader, DialogTitle};
use crate::ui::composables::use_conversation::use_conversation;
use crate::ui::panels::{home::Home, model_picker::ModelPicker};

#[component]
pub fn App(theme: Signal<bool>) -> Element {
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
