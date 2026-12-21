//! Agent requests that reply at once: help, the state, sounds, controls, the
//! library folders, Album Reviews, and a playback capture.
use super::*;

impl MixJamApp {
    /// Answer a request that needs no input steps, or start a library scan.
    pub(super) fn agent_query(
        &mut self,
        ctx: &egui::Context,
        request: Request,
    ) -> Result<Start, String> {
        if let Some(res) = self.agent_read_query(ctx, &request) {
            return res;
        }
        self.agent_side_effect_query(ctx, request)
    }

    fn agent_read_query(
        &self,
        ctx: &egui::Context,
        request: &Request,
    ) -> Option<Result<Start, String>> {
        Some(match request {
            Request::Help => Ok(Start::Reply(Body::Help { help: wire::HELP })),
            Request::State => Ok(Start::Reply(Body::State(Box::new(self.agent_state(ctx))))),
            Request::Samples {
                search,
                group,
                library,
                offset,
                limit,
            } => self.agent_samples(search, group.as_deref(), library.clone(), *offset, *limit),
            Request::Ui {
                all,
                window,
                contains,
            } => Ok(self.agent_ui(ctx, *all, window.as_deref(), contains.clone())),
            Request::Libraries => Ok(self.agent_libraries_query()),
            Request::Analyzer => Ok(self.agent_analyzer()),
            _ => return None,
        })
    }

    fn agent_side_effect_query(
        &mut self,
        ctx: &egui::Context,
        request: Request,
    ) -> Result<Start, String> {
        match request {
            Request::SetLibraries {
                folders,
                fallback_bpm,
            } => self.agent_set_libraries(ctx, folders, fallback_bpm),
            // The reviews do not depend on the window, its modal, or the song.
            request @ (Request::Reviews { .. }
            | Request::Review { .. }
            | Request::ReviewTracks { .. }
            | Request::AddReview { .. }
            | Request::UpdateReview { .. }) => self.agent_album_query(&request),
            Request::Capture { reason } => {
                let reason = reason.unwrap_or_else(|| "Saved by an agent".to_owned());
                let (folder, state) = self.session.save_playback_capture(&reason)?;
                Ok(Start::Reply(Body::Capture { folder, state }))
            }
            _ => Err("That is not a query request.".into()),
        }
    }

    fn agent_libraries_query(&self) -> Start {
        Start::Reply(Body::Libraries {
            folders: self.session.saved_library_folders().to_vec(),
            unloaded: wire::unloaded_views(&self.session),
            max_folders: MAX_LIBRARY_FOLDERS,
            fallback_bpm: self.libraries.fallback_bpm,
            scan: wire::busy(&self.session).scan,
        })
    }

    fn agent_set_libraries(
        &mut self,
        ctx: &egui::Context,
        folders: Vec<PathBuf>,
        fallback_bpm: Option<f64>,
    ) -> Result<Start, String> {
        if let Some(modal) = self.blocking_modal(ctx) {
            return Err(format!(
                "The library folders cannot change while the {modal} modal is open."
            ));
        }
        if fallback_bpm
            .is_some_and(|bpm| !bpm.is_finite() || !libraries::FALLBACK_BPM.contains(&bpm))
        {
            return Err("The fallback BPM is 1 to 999.".into());
        }
        self.try_scan_library_folders(
            folders,
            fallback_bpm.unwrap_or(self.libraries.fallback_bpm),
        )?;
        Ok(Start::run(vec![Step::Idle]))
    }

    fn agent_album_query(&mut self, request: &Request) -> Result<Start, String> {
        match wire::album_reply(self.album_review.state.shelf(), request) {
            Some(reply) => Ok(Start::Reply(reply?)),
            None => Err("That is not an Album Review request.".into()),
        }
    }

    fn agent_analyzer(&self) -> Start {
        let snap = self.session.visualizer_snapshot();
        Start::Reply(Body::Analyzer {
            run: snap.run,
            frames_analyzed: snap.frames_analyzed,
            sample_rate: snap.sample_rate,
            frozen: snap.frozen,
            bands: snap.bands_sixth_oct.clone(),
            max_hold_db: snap.max_hold_sixth_oct_db.clone(),
            fitted_slope_db_per_oct: snap.fitted_slope_db_per_oct,
            hints: snap.hints.clone(),
        })
    }

    /// The library sounds whose name contains `search`, by group and library.
    fn agent_samples(
        &self,
        search: &str,
        group: Option<&str>,
        library: Option<String>,
        offset: usize,
        limit: Option<usize>,
    ) -> Result<Start, String> {
        let library = library
            .map(|library| Product::parse(&library))
            .transpose()?
            .map(Product::label);
        let search = search.to_lowercase();
        let found: Vec<_> = self
            .session
            .library()
            .samples
            .iter()
            .filter(|sample| {
                sample.name.to_lowercase().contains(&search)
                    && group.is_none_or(|group| sample.group_name.eq_ignore_ascii_case(group))
            })
            .map(|sample| wire::sample_view(&self.session, sample))
            .filter(|sample| library.is_none() || sample.library == library)
            .collect();
        Ok(Start::Reply(Body::Samples {
            total: found.len(),
            samples: found
                .into_iter()
                .skip(offset)
                .take(limit.unwrap_or(50))
                .collect(),
        }))
    }

    /// The window's controls, in one window and with a text when given.
    fn agent_ui(
        &self,
        ctx: &egui::Context,
        all: bool,
        window: Option<&str>,
        contains: Option<String>,
    ) -> Start {
        let contains = contains.map(|text| text.to_lowercase());
        Start::Reply(Body::Ui {
            modal: self.blocking_modal(ctx),
            focus: self.agent_focus(ctx),
            nodes: self
                .agent_nodes(ctx)
                .into_iter()
                .filter(|node| {
                    // Without `all`: what a person can operate now.
                    let usable = node.enabled
                        && !matches!(node.role, "label" | "image")
                        && (!node.label.is_empty() || node.text.is_some())
                        && (node.clickable
                            || matches!(
                                node.role,
                                "slider" | "number" | "text_input" | "combo_box" | "window"
                            ));
                    (all || usable)
                        && match window {
                            Some(title) if node.role == "window" => {
                                node.label.eq_ignore_ascii_case(title)
                            }
                            window => in_window(node, window),
                        }
                        && contains.as_ref().is_none_or(|text| {
                            node.label.to_lowercase().contains(text)
                                || node
                                    .text
                                    .as_ref()
                                    .is_some_and(|value| value.to_lowercase().contains(text))
                        })
                })
                .collect(),
        })
    }
}
