//! The worker thread that prepares the mix of a project revision off the calling thread.
use super::Project;
use crate::{audio, library::Library};
use std::sync::{Arc, mpsc};

pub(super) struct RenderRequest {
    pub(super) revision: u64,
    pub(super) quality: crate::playback_quality::PlaybackQuality,
    pub(super) project: Project,
    pub(super) library: Arc<Library>,
}

pub(super) struct RenderResult {
    pub(super) revision: u64,
    pub(super) mix: Result<Arc<audio::Mix>, String>,
}

pub(super) struct RenderWorker {
    /// None releases the decoded source cache without scheduling a render.
    pub(super) sender: mpsc::Sender<Option<RenderRequest>>,
    pub(super) receiver: mpsc::Receiver<RenderResult>,
    pub(super) deferred_error: Option<RenderResult>,
    pub(super) current_revision: Option<u64>,
    pub(super) pending: Option<RenderRequest>,
}

type Channels = (
    mpsc::Sender<Option<RenderRequest>>,
    mpsc::Receiver<RenderResult>,
);

impl RenderWorker {
    pub(super) fn new() -> Result<Self, String> {
        let (sender, receiver) = Self::spawn()?;
        Ok(Self {
            sender,
            receiver,
            deferred_error: None,
            current_revision: None,
            pending: None,
        })
    }

    fn spawn() -> Result<Channels, String> {
        let (sender, requests) = mpsc::channel::<Option<RenderRequest>>();
        let (results, receiver) = mpsc::channel();
        std::thread::Builder::new()
            .name("mixjam-techno-render".into())
            .spawn(move || {
                // An edit rarely changes which sounds a mix uses. Keep their
                // decoded audio for the next render of the same library.
                let mut decoded = std::collections::HashMap::new();
                let mut decoded_from = std::sync::Weak::new();
                while let Ok(request) = requests.recv() {
                    let Some(request) = request else {
                        decoded.clear();
                        continue;
                    };
                    let library = Arc::downgrade(&request.library);
                    if !decoded_from.ptr_eq(&library) {
                        decoded.clear();
                        decoded_from = library;
                    }
                    let mix = audio::prepare_project_reusing_with_quality(
                        &request.project,
                        &request.library,
                        &mut decoded,
                        request.quality,
                    )
                    .map(Arc::new);
                    if results
                        .send(RenderResult {
                            revision: request.revision,
                            mix,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|error| format!("Cannot create the audio render worker: {error}"))?;
        Ok((sender, receiver))
    }

    fn start_render(&mut self, request: RenderRequest) -> Result<(), String> {
        let revision = request.revision;
        if let Err(mpsc::SendError(request)) = self.sender.send(Some(request)) {
            (self.sender, self.receiver) = Self::spawn()?;
            self.sender
                .send(request)
                .map_err(|_| "The audio render worker stopped.".to_string())?;
        }
        self.current_revision = Some(revision);
        Ok(())
    }

    pub(super) fn request(&mut self, request: RenderRequest) -> Result<(), String> {
        if self.current_revision == Some(request.revision) {
            return Ok(());
        }
        if self.current_revision.is_some() {
            self.pending = Some(request);
            return Ok(());
        }
        self.start_render(request)
    }

    pub(super) fn poll(&mut self) -> Option<RenderResult> {
        let result = if let Some(error) = self.deferred_error.take() {
            error
        } else {
            match self.receiver.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => RenderResult {
                    revision: self.current_revision?,
                    mix: Err("The audio render worker stopped.".into()),
                },
            }
        };
        self.current_revision = None;
        if let Some(request) = self.pending.take() {
            let revision = request.revision;
            if let Err(error) = self.start_render(request) {
                self.current_revision = Some(revision);
                self.deferred_error = Some(RenderResult {
                    revision,
                    mix: Err(error),
                });
            }
        }
        Some(result)
    }

    pub(super) fn cancel_pending(&mut self) {
        self.pending = None;
    }

    pub(super) fn release_decoded(&self) {
        // The device's playback source owns its own decoded data.
        let _ = self.sender.send(None);
    }
}
