//! Master output peak limiter shared by real-time preview and offline export.

const CEILING_DB: f32 = -0.3;
const LOOKAHEAD_SECONDS: f32 = 0.005;
const RELEASE_SECONDS: f32 = 0.1;

pub struct OutputLimiter {
    ceiling: f32,
    attack: f32,
    release: f32,
    delay: Vec<[f32; 2]>,
    pos: usize,
    gain: f32,
    target: f32,
    hold: usize,
}

impl OutputLimiter {
    pub fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        let lookahead = ((rate * LOOKAHEAD_SECONDS).round() as usize).max(1);
        Self {
            ceiling: 10f32.powf(CEILING_DB / 20.0),
            attack: 1.0 - 0.001f32.powf(1.0 / lookahead as f32),
            release: 1.0 - (-1.0 / (RELEASE_SECONDS * rate)).exp(),
            delay: vec![[0.0; 2]; lookahead],
            pos: 0,
            gain: 1.0,
            target: 1.0,
            hold: 0,
        }
    }

    pub fn reset(&mut self) {
        self.delay.fill([0.0; 2]);
        self.pos = 0;
        self.gain = 1.0;
        self.target = 1.0;
        self.hold = 0;
    }

    pub fn process(&mut self, [left, right]: [f32; 2]) -> [f32; 2] {
        let peak = left.abs().max(right.abs());
        let need = if peak > self.ceiling {
            self.ceiling / peak
        } else {
            1.0
        };
        if need <= self.target {
            self.target = need;
            self.hold = self.delay.len();
        } else if self.hold > 0 {
            self.hold -= 1;
        } else {
            self.target = need;
        }
        let coefficient = if self.target < self.gain {
            self.attack
        } else {
            self.release
        };
        self.gain += (self.target - self.gain) * coefficient;

        let delayed = self.delay[self.pos];
        self.delay[self.pos] = [left, right];
        self.pos += 1;
        if self.pos == self.delay.len() {
            self.pos = 0;
        }
        [
            (delayed[0] * self.gain).clamp(-self.ceiling, self.ceiling),
            (delayed[1] * self.gain).clamp(-self.ceiling, self.ceiling),
        ]
    }
}

/// Limits an interleaved mono or stereo buffer in place, preserving its length and framing.
pub fn limit_in_place(samples: &mut [f32], channels: usize, sample_rate: f32) {
    let frames = samples.len() / channels.max(1);
    if frames == 0 {
        return;
    }
    let mut limiter = OutputLimiter::new(sample_rate);
    let lookahead = limiter.delay.len();
    for frame in 0..frames + lookahead {
        let input = if frame < frames {
            if channels == 1 {
                let value = samples[frame];
                [value, value]
            } else {
                let index = frame * channels;
                [samples[index], samples[index + 1]]
            }
        } else {
            [0.0; 2]
        };
        let output = limiter.process(input);
        if let Some(index) = frame.checked_sub(lookahead)
            && index < frames
        {
            if channels == 1 {
                samples[index] = output[0];
            } else {
                let index = index * channels;
                samples[index] = output[0];
                samples[index + 1] = output[1];
            }
        }
    }
}