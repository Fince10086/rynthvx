use super::{ModelRuntime, queue::FrameQueue};
use crate::synthesis::{
    inference::{
        Sequence,
        ops::gated::{self, GatedConfig},
    },
    voice::{Result, VoiceError},
};

#[derive(Clone)]
pub(super) struct GatedState {
    config: GatedConfig,
    main: FrameQueue,
    condition: Option<FrameQueue>,
}

impl GatedState {
    pub(super) fn new(config: GatedConfig, conditioned: bool) -> Result<Self> {
        let width = config
            .output_channels
            .checked_mul(2)
            .ok_or_else(|| VoiceError::new("Gated projection width overflows"))?;
        Ok(Self {
            config,
            main: FrameQueue::new(width),
            condition: conditioned.then(|| FrameQueue::new(width)),
        })
    }

    pub(super) fn process(
        &mut self,
        runtime: &mut ModelRuntime<'_>,
        children: &[usize],
        input: &Sequence,
        condition: Option<&Sequence>,
        flush: bool,
    ) -> Result<Sequence> {
        #[cfg(feature = "synth-profile")]
        let _profile = crate::synthesis::profiling::span("op.gated");
        let expected = if self.config.condition_channels == 0 {
            1
        } else {
            2
        };
        if children.len() != expected {
            return Err(VoiceError::new("Gated block has an invalid child count"));
        }
        let main_projection = runtime.execute(children[0], input, flush)?;
        let condition_projection = match (&self.condition, condition) {
            (Some(_), Some(condition)) => Some(runtime.execute(children[1], condition, flush)?),
            _ => None,
        };
        let direct = self.main.frames() == 0
            && self
                .condition
                .as_ref()
                .is_none_or(|queue| queue.frames() == 0)
            && (self.condition.is_none()
                || condition_projection
                    .as_ref()
                    .is_some_and(|sequence| sequence.frames == main_projection.frames));
        let main_queued = self.main.frames();
        let condition_queued = self
            .condition
            .as_ref()
            .map_or(0, |queue| queue.frames());
        let (main, condition) = if direct {
            (main_projection, condition_projection)
        } else if self.condition.is_some()
            && condition_queued == 0
            && condition_projection
                .as_ref()
                .is_some_and(|projection| projection.frames <= main_queued + main_projection.frames)
        {
            let projection = condition_projection.expect("checked condition projection");
            let frames = projection.frames;
            let main = self.main.take_with(main_projection, frames)?;
            (main, Some(projection))
        } else if self.condition.is_some()
            && main_queued == 0
            && condition_projection.as_ref().is_some_and(|projection| {
                main_projection.frames <= condition_queued + projection.frames
            })
        {
            let projection = condition_projection.expect("checked condition projection");
            let frames = main_projection.frames;
            let condition = self
                .condition
                .as_mut()
                .expect("checked condition queue")
                .take_with(projection, frames)?;
            (main_projection, Some(condition))
        } else {
            let main_total = main_queued.saturating_add(main_projection.frames);
            let frames = match (&self.condition, &condition_projection) {
                (Some(_), Some(projection)) => {
                    main_total.min(condition_queued.saturating_add(projection.frames))
                }
                (Some(_), None) => main_total.min(condition_queued),
                (None, _) => main_total,
            };
            let main = self.main.take_with(main_projection, frames)?;
            let condition = match (&mut self.condition, condition_projection) {
                (Some(queue), Some(projection)) => Some(queue.take_with(projection, frames)?),
                (Some(queue), None) => Some(queue.take(frames)?),
                (None, _) => None,
            };
            (main, condition)
        };
        let frames = main.frames;
        let mut output = Sequence::zeros(frames, self.config.output_channels)?;
        let activate=if runtime.tree.legacy_numeric(){gated::activate_projected_legacy}else{gated::activate_projected};
        activate(
            &main.values,
            condition
                .as_ref()
                .map(|sequence| sequence.values.as_slice()),
            &mut output.values,
            self.config.output_channels,
        )
        .map_err(|error| VoiceError::new(error.to_string()))?;
        if flush {
            self.main.ensure_empty("gated main projection")?;
            if let Some(queue) = &self.condition {
                queue.ensure_empty("gated condition projection")?;
            }
        }
        Ok(output)
    }
}
