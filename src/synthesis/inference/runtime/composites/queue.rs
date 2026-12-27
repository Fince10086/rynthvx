use crate::synthesis::{
    inference::Sequence,
    voice::{Result, VoiceError},
};

#[derive(Clone, Default)]
pub(super) struct FrameQueue {
    channels: usize,
    values: Vec<f32>,
    consumed: usize,
}

impl FrameQueue {
    pub(super) fn new(channels: usize) -> Self {
        Self {
            channels,
            ..Self::default()
        }
    }

    pub(super) fn frames(&self) -> usize {
        (self.values.len() - self.consumed)
            .checked_div(self.channels)
            .unwrap_or(0)
    }

    pub(super) fn push(&mut self, sequence: &Sequence) -> Result<()> {
        sequence.validate()?;

        if self.channels == 0 {
            self.channels = sequence.channels;
        }
        if self.channels != sequence.channels {
            return Err(VoiceError::new("Composite queue channel width changed"));
        }
        self.values
            .len()
            .checked_add(sequence.values.len())
            .ok_or_else(|| VoiceError::new("Composite queue size overflows"))?;
        if self.consumed > 0 && self.consumed >= self.values.len() / 2 {
            self.values.drain(..self.consumed);
            self.consumed = 0;
        }
        self.values.extend_from_slice(&sequence.values);
        Ok(())
    }

    pub(super) fn take(&mut self, frames: usize) -> Result<Sequence> {
        if frames > self.frames() {
            return Err(VoiceError::new(
                "Composite queue does not have the requested rows",
            ));
        }
        let end = self.consumed + frames * self.channels;
        let values = if self.consumed == 0 && end == self.values.len() {
            self.consumed = 0;
            std::mem::take(&mut self.values)
        } else {
            let values = self.values[self.consumed..end].to_vec();
            self.consumed = end;
            if end == self.values.len() {
                self.values.clear();
                self.consumed = 0;
            }
            values
        };
        Sequence::new(frames, self.channels, values)
    }

    fn push_owned(&mut self, sequence: Sequence) -> Result<()> {
        sequence.validate()?;
        if self.channels == 0 {
            self.channels = sequence.channels;
        }
        if self.channels != sequence.channels {
            return Err(VoiceError::new("Composite queue channel width changed"));
        }
        if self.frames() == 0 {
            self.values = sequence.values;
            self.consumed = 0;
            return Ok(());
        }
        if self.consumed > 0 && self.consumed >= self.values.len() / 2 {
            self.values.drain(..self.consumed);
            self.consumed = 0;
        }
        self.values.extend_from_slice(&sequence.values);
        Ok(())
    }

    pub(super) fn take_with(&mut self, incoming: Sequence, frames: usize) -> Result<Sequence> {
        incoming.validate()?;
        if self.channels == 0 {
            self.channels = incoming.channels;
        }
        if self.channels != incoming.channels {
            return Err(VoiceError::new("Composite queue channel width changed"));
        }
        let queued = self.frames();
        let total = queued
            .checked_add(incoming.frames)
            .ok_or_else(|| VoiceError::new("Composite queue size overflows"))?;
        if frames > total {
            return Err(VoiceError::new(
                "Composite queue does not have the requested rows",
            ));
        }
        if queued == 0 {
            if frames == incoming.frames {
                return Ok(incoming);
            }
            let split = frames * self.channels;
            let values = incoming.values[..split].to_vec();
            self.values = incoming.values[split..].to_vec();
            return Sequence::new(frames, self.channels, values);
        }
        if frames <= queued {
            let sequence = self.take(frames)?;
            self.push_owned(incoming)?;
            return Ok(sequence);
        }
        let tail = frames - queued;
        let split = tail * self.channels;
        if self.consumed == 0 && tail == incoming.frames {
            let mut values = std::mem::take(&mut self.values);
            values.extend_from_slice(&incoming.values);
            return Sequence::new(frames, self.channels, values);
        }
        let mut values = Vec::with_capacity(frames * self.channels);
        values.extend_from_slice(&self.values[self.consumed..]);
        self.values.clear();
        self.consumed = 0;
        values.extend_from_slice(&incoming.values[..split]);
        self.values.extend_from_slice(&incoming.values[split..]);
        Sequence::new(frames, self.channels, values)
    }

    pub(super) fn ensure_empty(&self, name: &str) -> Result<()> {
        if self.frames() != 0 {
            return Err(VoiceError::new(format!(
                "Final {name} has {} unpaired rows",
                self.frames()
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
pub(super) struct SumQueue {
    left: FrameQueue,
    right: FrameQueue,
}

impl SumQueue {
    pub(super) fn process(
        &mut self,
        left: Sequence,
        right: Sequence,
        flush: bool,
        name: &str,
    ) -> Result<Sequence> {
        if left.channels != right.channels {
            return Err(VoiceError::new(format!("{name} branch widths differ")));
        }
        let left_queued = self.left.frames();
        let right_queued = self.right.frames();
        if left_queued == 0 && left.frames <= right_queued.saturating_add(right.frames) {
            let right = self.right.take_with(right, left.frames)?;
            let mut output = left;
            for (target, value) in output.values.iter_mut().zip(right.values) {
                *target += value;
            }
            if flush {
                self.left.ensure_empty(name)?;
                self.right.ensure_empty(name)?;
            }
            return Ok(output);
        }
        if right_queued == 0 && right.frames <= left_queued.saturating_add(left.frames) {
            let left = self.left.take_with(left, right.frames)?;
            let mut output = right;
            for (target, value) in output.values.iter_mut().zip(left.values) {
                *target = value + *target;
            }
            if flush {
                self.left.ensure_empty(name)?;
                self.right.ensure_empty(name)?;
            }
            return Ok(output);
        }
        let frames = left_queued
            .saturating_add(left.frames)
            .min(right_queued.saturating_add(right.frames));
        let mut output = self.left.take_with(left, frames)?;
        let right = self.right.take_with(right, frames)?;
        for (target, value) in output.values.iter_mut().zip(right.values) {
            *target += value;
        }
        if flush {
            self.left.ensure_empty(name)?;
            self.right.ensure_empty(name)?;
        }
        Ok(output)
    }
}
