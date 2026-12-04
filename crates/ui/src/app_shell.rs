use crate::{
    Services,
    onboarding::OnboardingControl,
    ui,
    wizard::{SetupWizard, needs_wizard},
};
use dioxus::prelude::*;

#[component]
pub fn App() -> Element {
    let services = consume_context::<Services>();
    let needs_setup = needs_wizard(&services.db.paths);
    let onboarding = use_context_provider(|| OnboardingControl {
        open: Signal::new(needs_setup),
        revision: Signal::new(0),
        first_run_pending_sync: Signal::new(false),
        restored: Signal::new(None),
    });

    rsx! {
        ui::App {}
        if *onboarding.open.read() {
            SetupWizard {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layout, onboarding::save_tokens};
    use prospect_core::{AppPaths, Db, Settings};

    #[test]
    fn first_run_without_credentials_shows_onboarding_modal_over_original_ui() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        let db = Db::open(paths).unwrap();
        let mut dom = VirtualDom::new(App).with_root_context(Services {
            db,
            settings: Settings::default(),
            layout: Layout::Desktop,
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("TU MESA DE TRABAJO"));
        for shown in ["Hoy", "Seguimientos", "Negocios"] {
            assert!(html.contains(shown), "missing nav item {shown}");
        }
        for hidden in ["Dashboard", "Territorios", "Oportunidades"] {
            assert!(!html.contains(hidden), "advanced item {hidden} leaked");
        }
        assert!(html.contains("Paso 1 de 8"));
        assert!(html.contains("Conecta tu token DENUE"));
        assert!(html.contains("<svg"));
        assert!(html.contains("https://www.inegi.org.mx/servicios/api_denue.html"));
        assert!(html.contains("data:image/gif;base64,"));
        assert!(html.contains("Cargar respaldo"));
        assert!(html.contains("Siguiente"));
        assert!(!html.contains("Banxico"));
        assert!(!html.contains("Saltar por ahora"));
    }

    #[test]
    fn launch_with_saved_credentials_skips_onboarding_modal() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        save_tokens(&paths, "tok-denue-test", "", "tok-banxico-test", true).unwrap();
        Settings::default().save(&paths).unwrap();
        let db = Db::open(paths).unwrap();
        let mut dom = VirtualDom::new(App).with_root_context(Services {
            db,
            settings: Settings::default(),
            layout: Layout::Desktop,
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("TU MESA DE TRABAJO"));
        assert!(!html.contains("Paso 1 de 8"));
        assert!(!html.contains("Paso 2 de 8"));
    }

    #[test]
    fn token_without_settings_file_opens_wizard_at_states_step() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        save_tokens(&paths, "tok-denue-test", "", "", true).unwrap();
        let db = Db::open(paths).unwrap();
        let mut dom = VirtualDom::new(App).with_root_context(Services {
            db,
            settings: Settings::default(),
            layout: Layout::Desktop,
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Paso 2 de 8"));
        assert!(html.contains("¿Dónde vendes?"));
        assert!(html.contains("Saltar por ahora"));
    }

    #[test]
    fn ios_first_run_without_credentials_shows_onboarding_modal() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        let db = Db::open(paths).unwrap();
        let mut dom = VirtualDom::new(App).with_root_context(Services {
            db,
            settings: Settings::default(),
            layout: Layout::Ios,
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("onboarding-dialog wizard ios"));
        assert!(html.contains("Paso 1 de 8"));
    }

    #[tokio::test]
    async fn empty_desktop_shows_original_ui_and_import_guidance() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        save_tokens(&paths, "tok-denue-test", "", "", true).unwrap();
        let db = Db::open(paths).unwrap();
        let mut dom = VirtualDom::new(App).with_root_context(Services {
            db,
            settings: Settings::default(),
            layout: Layout::Desktop,
        });
        dom.rebuild_in_place();
        let html = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                dom.render_immediate_to_vec();
                let html = dioxus_ssr::render(&dom);
                if html.contains("Empieza con tu propia base") {
                    return html;
                }
                dom.wait_for_work().await;
            }
        })
        .await
        .expect("desktop should settle empty-base guidance");
        assert!(html.contains("Abrir Ajustes"));
        assert!(html.contains("Descargar negocios"));
        assert!(!html.contains("Actualizaciones"));
    }

    #[test]
    fn settings_screen_renders_full_width_renamed_tabs() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        save_tokens(&paths, "tok-denue-test", "", "", true).unwrap();
        let db = Db::open(paths).unwrap();
        let mut dom = VirtualDom::new(crate::ui::App).with_root_context(Services {
            db,
            settings: Settings::default(),
            layout: Layout::Desktop,
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Ajustes"));
        assert!(!html.contains("Actualizaciones"));
        assert!(!html.contains("Conversaciones"));
    }

    #[test]
    fn advanced_mode_shows_advanced_screens() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        save_tokens(&paths, "tok-denue-test", "", "", true).unwrap();
        let db = Db::open(paths).unwrap();
        let settings = Settings {
            advanced_mode: true,
            ..Settings::default()
        };
        let mut dom = VirtualDom::new(crate::ui::App).with_root_context(Services {
            db,
            settings,
            layout: Layout::Desktop,
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for shown in [
            "Dashboard",
            "Territorios",
            "Oportunidades",
            "Conversaciones",
        ] {
            assert!(html.contains(shown), "missing advanced item {shown}");
        }
    }

    #[test]
    fn onboarding_save_tokens_requires_denue_and_persists_privately() {
        let temp = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(temp.path()).unwrap();
        assert!(save_tokens(&paths, "   ", "", "", true).is_err());
        save_tokens(&paths, "  denue-123  ", "", "  banxico-456 ", true).unwrap();
        let secrets = paths.secrets().unwrap();
        assert_eq!(secrets.denue, "denue-123");
        assert_eq!(secrets.inegi, "denue-123");
        assert_eq!(secrets.banxico, "banxico-456");
    }
}
