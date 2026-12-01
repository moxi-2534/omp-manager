use gpui_kit::component::*;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;
use omp_manager_core::actions;
use omp_manager_core::i18n::{self, Key};
use omp_manager_core::models::{self, ModelsFile, Provider};
use omp_manager_core::probe::{self, StageResult, TestReport};
use std::path::PathBuf;

#[derive(Clone)]
struct Status {
    text: String,
    error: bool,
}

#[derive(Clone)]
enum ProbeState {
    Idle,
    Running,
    Ready(Vec<String>),
    Failed(String),
}

#[derive(Clone)]
enum TestState {
    Idle,
    Running,
    Done(TestReport),
}

struct Form {
    /// `Some(id)` when editing an existing provider.
    editing: Option<String>,
    /// The provider as it was loaded, so unmodeled fields (`compat`, `headers`,
    /// `modelOverrides`, …) survive an edit.
    original: Option<Provider>,
    id: Entity<InputState>,
    name: Entity<InputState>,
    base_url: Entity<InputState>,
    api: Entity<InputState>,
    api_key: Entity<InputState>,
    models: Vec<models::ModelConfig>,
    probe: ProbeState,
    test: TestState,
}

#[derive(Clone)]
struct FormView {
    editing: Option<String>,
    id: Entity<InputState>,
    name: Entity<InputState>,
    base_url: Entity<InputState>,
    api: Entity<InputState>,
    api_key: Entity<InputState>,
    models: Vec<String>,
    probe: ProbeState,
    test: TestState,
}

struct App {
    path: PathBuf,
    providers: Vec<Provider>,
    load_error: Option<String>,
    missing: bool,
    form: Option<Form>,
    yaml: Option<Entity<TextareaState>>,
    status: Option<Status>,
    pending_delete: Option<String>,
    busy: bool,
}

fn read_state(path: &PathBuf) -> (Vec<Provider>, Option<String>, bool) {
    match ModelsFile::load(path) {
        Ok(None) => (Vec::new(), None, true),
        Ok(Some(file)) => (file.providers(), None, false),
        Err(e) => (Vec::new(), Some(i18n::load_failed(&e.to_string())), false),
    }
}

impl App {
    fn new(path: PathBuf) -> Self {
        let (providers, load_error, missing) = read_state(&path);
        Self {
            path,
            providers,
            load_error,
            missing,
            form: None,
            yaml: None,
            status: None,
            pending_delete: None,
            busy: false,
        }
    }

    fn reload(&mut self) {
        let (providers, load_error, missing) = read_state(&self.path);
        self.providers = providers;
        self.load_error = load_error;
        self.missing = missing;
    }

    fn set_status(&mut self, text: impl Into<String>, error: bool) {
        self.status = Some(Status { text: text.into(), error });
    }

    fn open_form(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        seed: Option<Provider>,
        editing: Option<String>,
    ) {
        let seed = seed.unwrap_or_default();
        let id_value = seed.id.clone();
        let name_value = seed.name.clone().unwrap_or_default();
        let base_value = seed.base_url.clone().unwrap_or_default();
        let api_value = seed.api.clone().unwrap_or_default();
        let key_value = seed.api_key.clone().unwrap_or_default();

        let id = cx.new(|cx| {
            InputState::new(&mut *window, cx)
                .placeholder("my-gateway")
                .default_value(id_value)
        });
        let name = cx.new(|cx| {
            InputState::new(&mut *window, cx)
                .placeholder("My Gateway")
                .default_value(name_value)
        });
        let base_url = cx.new(|cx| {
            InputState::new(&mut *window, cx)
                .placeholder("https://api.example.com/v1")
                .default_value(base_value)
        });
        let api = cx.new(|cx| {
            InputState::new(&mut *window, cx)
                .placeholder("openai-completions")
                .default_value(api_value)
        });
        let api_key = cx.new(|cx| {
            InputState::new(&mut *window, cx)
                .masked(true)
                .default_value(key_value)
        });

        self.form = Some(Form {
            editing,
            original: Some(seed.clone()),
            id,
            name,
            base_url,
            api,
            api_key,
            models: seed.models.clone(),
            probe: ProbeState::Idle,
            test: TestState::Idle,
        });
        self.yaml = None;
        self.pending_delete = None;
    }

    fn open_duplicate(&mut self, source: Provider, window: &mut Window, cx: &mut Context<Self>) {
        let mut candidate = format!("{}-copy", source.id);
        let mut n = 2;
        while self.providers.iter().any(|p| p.id == candidate) {
            candidate = format!("{}-copy{n}", source.id);
            n += 1;
        }
        let mut seed = source;
        seed.id = candidate;
        self.open_form(window, cx, Some(seed), None);
    }

    fn form_provider(&self, cx: &Context<Self>) -> Provider {
        let f = self.form.as_ref().expect("form open");
        let text = |input: &Entity<InputState>| {
            input.read(cx).value().to_string().trim().to_string()
        };
        let mut provider = f.original.clone().unwrap_or_default();
        provider.id = text(&f.id);
        let name = text(&f.name);
        provider.name = (!name.is_empty()).then_some(name);
        let base = text(&f.base_url);
        provider.base_url = (!base.is_empty()).then_some(base);
        let api = text(&f.api);
        provider.api = (!api.is_empty()).then_some(api);
        let key = text(&f.api_key);
        provider.api_key = (!key.is_empty()).then_some(key);
        provider.models = f.models.clone();
        provider
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let provider = self.form_provider(cx);
        if provider.id.is_empty() {
            self.set_status("ID 不能为空", true);
            cx.notify();
            return;
        }
        let editing = self.form.as_ref().and_then(|f| f.editing.clone());
        let collides = editing.as_deref() != Some(provider.id.as_str())
            && self.providers.iter().any(|p| p.id == provider.id);
        if collides {
            self.set_status(format!("ID `{}` 已存在", provider.id), true);
            cx.notify();
            return;
        }

        self.busy = true;
        let path = self.path.clone();
        let target = provider.clone();
        run_bg(
            cx,
            move || actions::save_provider(&path, &target),
            |app, result| {
                app.busy = false;
                match result {
                    Ok(()) => {
                        app.reload();
                        app.form = None;
                        app.set_status(i18n::t(Key::Saved), false);
                    }
                    Err(e) => app.set_status(e, true),
                }
            },
        );
    }

    fn probe_models(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_ref() else { return };
        let base = form.base_url.read(cx).value().to_string().trim().to_string();
        let key = form.api_key.read(cx).value().to_string();
        if base.is_empty() {
            self.set_status("先填写接口地址", true);
            cx.notify();
            return;
        }
        if let Some(form) = self.form.as_mut() {
            form.probe = ProbeState::Running;
        }
        cx.notify();
        run_bg(
            cx,
            move || probe::fetch_models(&base, &key),
            |app, result| {
                if let Some(form) = app.form.as_mut() {
                    form.probe = match result {
                        Ok(ids) => ProbeState::Ready(ids),
                        Err(e) => ProbeState::Failed(e.to_string()),
                    };
                }
            },
        );
    }

    fn test_connection(&mut self, cx: &mut Context<Self>) {
        let Some(model) = self
            .form
            .as_ref()
            .and_then(|f| f.models.first().map(|m| m.id.clone()))
        else {
            self.set_status(i18n::t(Key::TestNeedsModel), true);
            cx.notify();
            return;
        };
        let provider = self.form_provider(cx);
        if let Some(form) = self.form.as_mut() {
            form.test = TestState::Running;
        }
        cx.notify();
        run_bg(
            cx,
            move || probe::test_provider(&provider, &model),
            |app, report| {
                if let Some(form) = app.form.as_mut() {
                    form.test = TestState::Done(report);
                }
            },
        );
    }

    fn remove_model(&mut self, id: &str) {
        if let Some(form) = self.form.as_mut() {
            form.models.retain(|m| m.id != id);
        }
    }

    fn add_model(&mut self, id: &str) {
        if let Some(form) = self.form.as_mut() {
            if !form.models.iter().any(|m| m.id == id) {
                form.models.push(models::ModelConfig {
                    id: id.to_string(),
                    context_window: Some(128_000),
                    max_tokens: Some(8_192),
                    input: Some(vec!["text".into()]),
                    ..models::ModelConfig::default()
                });
            }
        }
    }

    fn delete(&mut self, id: String, cx: &mut Context<Self>) {
        self.busy = true;
        self.pending_delete = None;
        let path = self.path.clone();
        run_bg(
            cx,
            move || actions::delete_provider(&path, &id),
            |app, result| {
                app.busy = false;
                match result {
                    Ok(()) => {
                        app.reload();
                        app.set_status(i18n::t(Key::Deleted), false);
                    }
                    Err(e) => app.set_status(e, true),
                }
            },
        );
    }

    fn open_yaml(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = std::fs::read_to_string(&self.path).unwrap_or_default();
        let state = cx.new(|cx| TextareaState::new(&mut *window, cx).rows(24));
        state.update(cx, |s, cx| s.set_value(text, &mut *window, cx));
        self.yaml = Some(state);
        self.form = None;
    }

    fn save_yaml(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.yaml.clone() else { return };
        let yaml = state.read(cx).value().to_string();
        self.busy = true;
        cx.notify();
        let path = self.path.clone();
        run_bg(cx, move || actions::save_raw(&path, &yaml), |app, result| {
            app.busy = false;
            match result {
                Ok(()) => {
                    app.reload();
                    app.yaml = None;
                    app.set_status(i18n::t(Key::Saved), false);
                }
                Err(e) => app.set_status(e, true),
            }
        });
    }
}

fn run_bg<T, F, D>(cx: &mut Context<App>, work: F, done: D)
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    D: FnOnce(&mut App, T) + 'static,
{
    cx.spawn(async move |this, cx| {
        let value = cx.background_executor().spawn(async move { work() }).await;
        let _ = this.update(cx, |app, cx| {
            done(app, value);
            cx.notify();
        });
    })
    .detach();
}

fn field(label: Key, input: Entity<InputState>) -> impl IntoElement {
    v_flex()
        .gap_1()
        .w_full()
        .child(div().text_xs().child(i18n::t(label)))
        .child(Input::new(&input))
}

impl Render for App {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme_background = cx.theme().background;
        let theme_foreground = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let border = cx.theme().border;

        let form_view = self.form.as_ref().map(|f| FormView {
            editing: f.editing.clone(),
            id: f.id.clone(),
            name: f.name.clone(),
            base_url: f.base_url.clone(),
            api: f.api.clone(),
            api_key: f.api_key.clone(),
            models: f.models.iter().map(|m| m.id.clone()).collect(),
            probe: f.probe.clone(),
            test: f.test.clone(),
        });
        let providers = self.providers.clone();
        let load_error = self.load_error.clone();
        let missing = self.missing;
        let pending_delete = self.pending_delete.clone();
        let status = self.status.clone();
        let busy = self.busy;
        let yaml = self.yaml.clone();
        let path_text = format!("{}: {}", i18n::t(Key::FilePath), self.path.display());

        let content: AnyElement = if let Some(v) = form_view {
            render_form(v, busy, cx)
        } else if let Some(state) = yaml {
            render_yaml(state, busy, cx)
        } else {
            render_list(providers, load_error, missing, pending_delete, busy, border, cx)
        };

        v_flex()
            .size_full()
            .min_w(px(1180.0))
            .min_h(px(720.0))
            .p_6()
            .gap_4()
            .bg(theme_background)
            .text_color(theme_foreground)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().text_2xl().child(i18n::t(Key::AppTitle)))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(Button::new("reload").label(i18n::t(Key::Reload)).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.reload();
                                    this.set_status("", false);
                                    cx.notify();
                                }),
                            ))
                            .child(
                                Button::new("yaml")
                                    .label(i18n::t(Key::AdvancedYaml))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_yaml(window, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("add")
                                    .primary()
                                    .label(i18n::t(Key::Add))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_form(window, cx, None, None);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .children(status.map(|s| {
                div()
                    .text_sm()
                    .text_color(if s.error { danger } else { muted })
                    .child(s.text)
                    .into_any_element()
            }))
            .child(div().flex_1().min_h(px(0.0)).child(content))
            .child(div().text_xs().text_color(muted).child(path_text))
    }
}

fn render_list(
    providers: Vec<Provider>,
    load_error: Option<String>,
    missing: bool,
    pending_delete: Option<String>,
    busy: bool,
    border: gpui::Hsla,
    cx: &mut Context<App>,
) -> AnyElement {
    if let Some(err) = load_error {
        return v_flex()
            .gap_2()
            .child(div().text_lg().child(i18n::t(Key::ParseError)))
            .child(div().text_sm().child(err))
            .into_any_element();
    }
    if providers.is_empty() {
        return div()
            .child(i18n::t(if missing { Key::EmptyNoFile } else { Key::EmptyNoProviders }))
            .into_any_element();
    }

    let total_models: usize = providers.iter().map(|p| p.models.len()).sum();
    let header_row = h_flex()
        .gap_3()
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(border)
        .child(header_cell(150.0, i18n::t(Key::ColumnId)))
        .child(header_cell(150.0, i18n::t(Key::ColumnName)))
        .child(header_cell(300.0, i18n::t(Key::ColumnBaseUrl)))
        .child(header_cell(170.0, i18n::t(Key::ColumnApi)))
        .child(header_cell(60.0, i18n::t(Key::ColumnModels)))
        .child(header_cell(200.0, i18n::t(Key::ColumnActions)));

    let mut rows = v_flex();

    for p in &providers {
        let is_pending = pending_delete.as_deref() == Some(p.id.as_str());
        let id = p.id.clone();
        let actions: AnyElement = if is_pending {
            h_flex()
                .gap_1()
                .child(
                    Button::new(format!("confirm-{id}"))
                        .danger()
                        .xsmall()
                        .label(i18n::t(Key::Confirm))
                        .on_click(cx.listener({
                            let id = id.clone();
                            move |this, _, _, cx| this.delete(id.clone(), cx)
                        })),
                )
                .child(
                    Button::new(format!("cancel-{id}"))
                        .xsmall()
                        .label(i18n::t(Key::Cancel))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.pending_delete = None;
                            cx.notify();
                        })),
                )
                .into_any_element()
        } else {
            h_flex()
                .gap_1()
                .child(
                    Button::new(format!("edit-{id}"))
                        .xsmall()
                        .disabled(busy || p.parse_error.is_some())
                        .label(i18n::t(Key::Edit))
                        .on_click(cx.listener({
                            let id = id.clone();
                            move |this, _, window, cx| {
                                if let Some(p) = this.providers.iter().find(|p| p.id == id).cloned() {
                                    this.open_form(window, cx, Some(p.clone()), Some(p.id.clone()));
                                    cx.notify();
                                }
                            }
                        })),
                )
                .child(
                    Button::new(format!("copy-{id}"))
                        .xsmall()
                        .disabled(busy || p.parse_error.is_some())
                        .label(i18n::t(Key::Copy))
                        .on_click(cx.listener({
                            let id = id.clone();
                            move |this, _, window, cx| {
                                if let Some(p) = this.providers.iter().find(|p| p.id == id).cloned() {
                                    this.open_duplicate(p, window, cx);
                                    cx.notify();
                                }
                            }
                        })),
                )
                .child(
                    Button::new(format!("delete-{id}"))
                        .xsmall()
                        .disabled(busy)
                        .label(i18n::t(Key::Delete))
                        .on_click(cx.listener({
                            let id = id.clone();
                            move |this, _, _, cx| {
                                this.pending_delete = Some(id.clone());
                                cx.notify();
                            }
                        })),
                )
                .into_any_element()
        };
        rows = rows.child(
            h_flex()
                .gap_3()
                .px_4()
                .py_2()
                .border_b_1()
                .border_color(border)
                .child(cell(150.0, p.id.clone()))
                .child(cell(
                    150.0,
                    p.name.clone().unwrap_or_else(|| {
                        if p.parse_error.is_some() { "（无法解析，只能删除）".into() } else { "—".into() }
                    }),
                ))
                .child(cell(300.0, p.base_url.clone().unwrap_or_else(|| "—".into())))
                .child(cell(170.0, p.api.clone().unwrap_or_else(|| "—".into())))
                .child(cell(60.0, p.models.len().to_string()))
                .child(div().w(px(200.0)).child(actions)),
        );
    }

    v_flex()
        .size_full()
        .gap_3()
        .child(div().text_sm().child(i18n::summary(providers.len(), total_models)))
        .child(
            v_flex()
                .border_1()
                .border_color(border)
                .flex_1()
                .min_h(px(0.0))
                .child(header_row)
                .child(
                    div()
                        .id("rows")
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .child(rows),
                ),
        )
        .into_any_element()
}

fn render_form(v: FormView, busy: bool, cx: &mut Context<App>) -> AnyElement {
    let title = if v.editing.is_some() {
        format!("{} — {}", i18n::t(Key::Edit), v.editing.clone().unwrap_or_default())
    } else {
        i18n::t(Key::Add).to_string()
    };

    let mut model_rows = v_flex().gap_1();
    if v.models.is_empty() {
        model_rows = model_rows.child(div().text_sm().child(i18n::t(Key::NoModels)));
    }
    for id in &v.models {
        let model_id = id.clone();
        model_rows = model_rows.child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().child(model_id.clone()))
                .child(
                    Button::new(format!("rm-{model_id}"))
                        .xsmall()
                        .label(i18n::t(Key::Remove))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.remove_model(&model_id);
                            cx.notify();
                        })),
                ),
        );
    }

    let probe_view: AnyElement = match &v.probe {
        ProbeState::Idle => div().into_any_element(),
        ProbeState::Running => div()
            .text_sm()
            .child(i18n::t(Key::ProbeRunning))
            .into_any_element(),
        ProbeState::Failed(e) => div().text_sm().child(e.clone()).into_any_element(),
        ProbeState::Ready(ids) => {
            let mut col = v_flex().gap_1();
            for id in ids {
                let model_id = id.clone();
                col = col.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().child(model_id.clone()))
                        .child(
                            Button::new(format!("add-model-{model_id}"))
                                .xsmall()
                                .label(i18n::t(Key::AddModel))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.add_model(&model_id);
                                    cx.notify();
                                })),
                        ),
                );
            }
            col.into_any_element()
        }
    };

    let test_view: AnyElement = match &v.test {
        TestState::Idle => div().into_any_element(),
        TestState::Running => div()
            .text_sm()
            .child(i18n::t(Key::TestRunning))
            .into_any_element(),
        TestState::Done(report) => {
            let mut col = v_flex().gap_1().child(div().text_sm().child(format!(
                "{}: {}",
                i18n::t(Key::TestChat),
                stage_text(&report.chat)
            )));
            if let Some(tools) = &report.tools {
                col = col.child(div().text_sm().child(format!(
                    "{}: {}",
                    i18n::t(Key::TestTools),
                    stage_text(tools)
                )));
            }
            col.into_any_element()
        }
    };

    v_flex()
        .gap_3()
        .max_w(px(760.0))
        .child(div().text_lg().child(title))
        .child(field(Key::FieldId, v.id))
        .child(field(Key::FieldName, v.name))
        .child(field(Key::FieldBaseUrl, v.base_url))
        .child(field(Key::FieldApi, v.api))
        .child(field(Key::FieldApiKey, v.api_key))
        .child(div().text_xs().child(i18n::t(Key::HintApiKey)))
        .child(div().text_sm().child(i18n::t(Key::Models)))
        .child(model_rows)
        .child(
            h_flex()
                .gap_2()
                .child(
                    Button::new("probe")
                        .disabled(busy)
                        .label(i18n::t(Key::Probe))
                        .on_click(cx.listener(|this, _, _, cx| this.probe_models(cx))),
                )
                .child(
                    Button::new("test")
                        .disabled(busy)
                        .label(i18n::t(Key::Test))
                        .on_click(cx.listener(|this, _, _, cx| this.test_connection(cx))),
                ),
        )
        .child(probe_view)
        .child(test_view)
        .child(
            h_flex()
                .gap_2()
                .pt_2()
                .child(
                    Button::new("save")
                        .primary()
                        .disabled(busy)
                        .label(i18n::t(Key::Save))
                        .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                )
                .child(
                    Button::new("back")
                        .label(i18n::t(Key::Back))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.form = None;
                            cx.notify();
                        })),
                ),
        )
        .into_any_element()
}

fn render_yaml(state: Entity<TextareaState>, busy: bool, cx: &mut Context<App>) -> AnyElement {
    v_flex()
        .gap_2()
        .child(div().text_lg().child(i18n::t(Key::AdvancedYaml)))
        .child(Textarea::new(&state).h(px(520.0)))
        .child(
            h_flex()
                .gap_2()
                .child(
                    Button::new("yaml-save")
                        .primary()
                        .disabled(busy)
                        .label(i18n::t(Key::Save))
                        .on_click(cx.listener(|this, _, _, cx| this.save_yaml(cx))),
                )
                .child(
                    Button::new("yaml-back")
                        .label(i18n::t(Key::Back))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.yaml = None;
                            cx.notify();
                        })),
                ),
        )
        .into_any_element()
}

fn header_cell(width: f32, text: &'static str) -> impl IntoElement {
    div()
        .w(px(width))
        .text_sm()
        .child(text)
}

fn cell(width: f32, text: String) -> impl IntoElement {
    div()
        .w(px(width))
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text)
}

fn stage_text(result: &StageResult) -> String {
    result.to_string()
}

fn main() {
    let path = models::models_yml_path();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(80.0), px(60.0)),
                    size(px(1280.0), px(880.0)),
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("omp 管理器".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |_, cx| {
                cx.new(|_| App::new(path.clone()))
            })
            .expect("failed to open window");
        });
}
